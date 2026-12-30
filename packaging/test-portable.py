"""Extract and smoke-test the actual portable ZIP. No install or user-data changes."""
import json, os, pathlib, plistlib, struct, subprocess, sys, tempfile, tomllib, zipfile
P = pathlib.Path
root = P(__file__).resolve().parents[1]
archive = P(sys.argv[1]).resolve()
def run(*args, **kw):
    return subprocess.run([str(a) for a in args], check=True, timeout=90, **kw)
def subsystem(path):
    with path.open('rb') as f:
        assert f.read(2) == b'MZ'
        f.seek(0x3c)
        pe = struct.unpack('<I', f.read(4))[0]
        f.seek(pe)
        assert f.read(4) == b'PE\0\0'
        f.seek(pe+24+68)
        return struct.unpack('<H',f.read(2))[0]
with tempfile.TemporaryDirectory(prefix='filmmeta-portable-') as td:
    temp = P(td)
    destination = temp/'unpacked'; destination.mkdir()
    if sys.platform=='darwin':
        run('ditto','-x','-k',archive,destination)
        app=destination/'FilmMeta.app'
        binarydir=app/'Contents/MacOS'
        notices=app/'Contents/Resources'
        run('codesign','--verify','--deep','--strict',app)
        run('plutil','-lint',app/'Contents/Info.plist')
        with (app/'Contents/Info.plist').open('rb') as f:
            assert plistlib.load(f)['CFBundleExecutable']=='filmmeta'
    else:
        with zipfile.ZipFile(archive) as z:
            for item in z.infolist():
                path=destination/item.filename
                assert path.resolve().is_relative_to(destination.resolve())
                z.extract(item,destination)
                if os.name!='nt':
                    path.chmod((item.external_attr >>16)&0o777)
        binarydir=notices=destination
    ext='.exe' if os.name=='nt' else ''
    binary=binarydir/('FilmMeta.exe' if os.name=='nt' else 'filmmeta'); cli=binarydir/('filmmeta-cli'+ext)
    assert binary.is_file() and cli.is_file()
    assert not (binarydir/('filmmeta-rune'+ext)).exists()
    assert not json.loads((notices/'licenses/inventory.json').read_text(encoding='utf-8'))['problems']
    data=temp/'data'; data.mkdir()
    sentinel=data/'sentinel.txt'; sentinel.write_text('must survive')
    env=dict(os.environ,FILMMETA_DATA_DIR=str(data))
    if os.name=='nt':
        assert (binarydir/'open-with.ps1').is_file()
        assert subsystem(binary)==2, 'Desktop must be Windows GUI subsystem'
        assert subsystem(cli)==3, 'CLI must keep console subsystem'
        icon_check=('pwsh','-NoProfile','-File',root/'packaging/check-windows-icon.ps1','-Exe',binary)
        run(*icon_check,env=env)
        run(*icon_check,env=dict(env,RUNE_CPU_FIRST='only'))
    expected=tomllib.loads((root/'rust/Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    assert run(cli,'--version',env=env,capture_output=True,text=True).stdout.strip()==expected
    run(cli,'fields',env=env,stdout=subprocess.DEVNULL)
    run(binary,'--preview-check',root/'rust/demo-data/own-jpeg.jpg',root/'rust/demo-data/standard-tiff.tif',env=env)
    assert sentinel.read_text()=='must survive'
    print('Portable ZIP: correct executable names, license evidence, CLI and preview checks passed.')
