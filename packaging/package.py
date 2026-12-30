"""Native release packaging. Never publishes automatically. Preserve license evidence."""
import argparse, json, os, pathlib, plistlib, re, shutil, subprocess, tomllib, zipfile
P=pathlib.Path
root=P(__file__).resolve().parents[1]
source=root/'rust'
dist=root/'dist'
def run(*args, **kw):
    return subprocess.run([str(x) for x in args],check=True,**kw)
def copy(src,dst):
    dst.parent.mkdir(parents=True,exist_ok=True); shutil.copy2(src,dst)
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--target',required=True);parser.add_argument('--toolchain',required=True)
    parser.add_argument('--profile',default='release',choices=['release','debug'])
    parser.add_argument('--evidence-only',action='store_true')
    parser.add_argument('--installers',action='store_true',help='Also build native installers (portable ZIP is always produced)')
    parser.add_argument('--offline',action='store_true')
    a=parser.parse_args()
    stage=dist/'stage'; licenses=stage/'licenses'
    if dist.exists(): shutil.rmtree(dist)
    licenses.mkdir(parents=True)
    from audit import collect
    meta=collect(a.target,a.toolchain,licenses,a.offline)
    ver=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    copy(licenses/'dependency-graph.txt',dist/'dependency-graph.txt')
    copy(licenses/'inventory.json',dist/'license-inventory.json')
    for f in ['README.md','THIRD_PARTY_NOTICES.md','CHANGELOG.md']:copy(source/f,stage/f)
    copy(root/'LICENSE',stage/'LICENSE')
    (stage/'BUILD_NOTICES.txt').write_text(f'FilmMeta {ver}. Target license inventory and notices included; not a legal opinion. No trusted code signing or notarization.\n',encoding='utf-8')
    if a.evidence_only:return
    binarydir=P(meta['target_directory'])/a.profile
    is_win='windows' in a.target
    for name in ['filmmeta','filmmeta-cli']:
        fname=name+('.exe' if is_win else '')
        copy(binarydir/fname,stage/("FilmMeta.exe" if is_win and name=="filmmeta" else fname))
    if is_win:copy(root/'open-with.ps1',stage/'open-with.ps1')
    archive=dist/f'FilmMeta-{ver}-{a.target}'
    if is_win or 'linux' in a.target:
        # Rust toolchain notices may have reproducible Unix-epoch timestamps. ZIP
        # cannot represent pre-1980 times; clamp them without altering source files.
        with zipfile.ZipFile(str(archive)+'.zip','w',compression=zipfile.ZIP_DEFLATED,strict_timestamps=False) as z:
            for path in sorted(stage.rglob('*')):
                if path.is_file():z.write(path,path.relative_to(stage))
    if is_win and a.installers:
        iscc=shutil.which('ISCC.exe') or str(P(os.environ['ProgramFiles(x86)'])/'Inno Setup 6'/'ISCC.exe')
        run(iscc,root/'packaging/filmmeta.iss')
    elif 'linux' in a.target and a.installers:
        pkg=dist/'deb-root'; control=pkg/'DEBIAN'
        control.mkdir(parents=True)
        versions=[]
        for name in ['filmmeta','filmmeta-cli']:
            out=run('objdump','-T',stage/name,capture_output=True,text=True).stdout
            versions.extend(tuple(map(int,m.split('.'))) for m in re.findall(r'GLIBC_(\d+\.\d+(?:\.\d+)?)',out))
        glibc='.'.join(map(str,max(versions))) if versions else '2.34'
        (control/'control').write_text(f'Package: filmmeta\nVersion: {ver}\nArchitecture: amd64\nMaintainer: Mikhail Dmitrievich Miruschenko\nDepends: libc6 (>= '+glibc+'), libgcc-s1\nRecommends: xdg-desktop-portal, xdg-desktop-portal-gtk\nDescription: Film photography metadata editor\n',encoding='utf-8')
        for name in ['filmmeta','filmmeta-cli']:copy(stage/name,pkg/'usr/bin'/name)
        desktop=pkg/'usr/share/applications/org.ofussr.FilmMeta.desktop';desktop.parent.mkdir(parents=True)
        copy(source/'desktop/rune/assets/filmmeta.png',pkg/'usr/share/icons/hicolor/256x256/apps/org.ofussr.FilmMeta.png')
        copy(source/'desktop/rune/assets/filmmeta.svg',pkg/'usr/share/icons/hicolor/scalable/apps/org.ofussr.FilmMeta.svg')
        desktop.write_text('[Desktop Entry]\nType=Application\nName=FilmMeta\nExec=filmmeta %F\nIcon=org.ofussr.FilmMeta\nStartupWMClass=org.ofussr.FilmMeta\nTerminal=false\nCategories=Graphics;Photography;\nMimeType=image/jpeg;image/tiff;image/x-adobe-dng;\n',encoding='utf-8')
        docs=pkg/'usr/share/doc/filmmeta';shutil.copytree(licenses,docs/'licenses')
        for name in ['LICENSE','THIRD_PARTY_NOTICES.md','README.md','CHANGELOG.md','BUILD_NOTICES.txt']:copy(stage/name,docs/name)
        copy(root/'LICENSE',docs/'copyright')
        run('dpkg-deb','-Zgzip','-z1','--root-owner-group','--build',pkg,dist/f'FilmMeta-{ver}-amd64.deb')
        shutil.rmtree(pkg)
    elif 'apple' in a.target:
        image=dist/'dmg-root'; contents=image/'FilmMeta.app/Contents'
        for name in ['filmmeta','filmmeta-cli']:copy(stage/name,contents/'MacOS'/name)
        shutil.copytree(licenses,contents/'Resources/licenses')
        for name in ['LICENSE','README.md','THIRD_PARTY_NOTICES.md','CHANGELOG.md','BUILD_NOTICES.txt']:copy(stage/name,contents/'Resources'/name)
        copy(source/'desktop/rune/assets/filmmeta.icns',contents/'Resources/FilmMeta.icns')
        info={'CFBundleIconFile':'FilmMeta.icns','CFBundleName':'FilmMeta','CFBundleDisplayName':'FilmMeta','CFBundleIdentifier':'org.ofussr.FilmMeta','CFBundleExecutable':'filmmeta','CFBundlePackageType':'APPL','CFBundleShortVersionString':ver,'CFBundleVersion':ver,'CFBundleDocumentTypes':[{'CFBundleTypeName':'Photograph','CFBundleTypeRole':'Editor','LSHandlerRank':'Alternate','LSItemContentTypes':['public.jpeg','public.tiff','com.adobe.raw-image']}],'NSHighResolutionCapable':True}
        (contents/'Info.plist').write_bytes(plistlib.dumps(info))
        # ditto's ZIP path also needs DOS-representable timestamps. Normalize only
        # staged copies, before signing; license contents and source files stay unchanged.
        for path in image.rglob('*'):
            if path.is_file() and path.stat().st_mtime < 315619200:
                os.utime(path,(315619200,315619200))
        run('codesign','--force','--sign','-',contents/'MacOS/filmmeta-cli')
        run('codesign','--force','--sign','-',image/'FilmMeta.app')
        run('ditto','-c','-k','--sequesterRsrc','--keepParent',image/'FilmMeta.app',str(archive)+'.zip')
        if a.installers:
            (image/'Applications').symlink_to('/Applications')
            run('hdiutil','create','-volname','FilmMeta','-srcfolder',image,'-format','UDZO',dist/f'FilmMeta-{ver}-{a.target}.dmg')
        shutil.rmtree(image)
    elif not (is_win or 'linux' in a.target):raise ValueError('Unsupported target '+a.target)
    shutil.rmtree(stage)
if __name__=='__main__':main()
