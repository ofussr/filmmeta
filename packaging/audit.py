"""Fail closed on unreviewed declared licenses; collect verbatim notices per target.
Includes build/dev resolution, pinned Rune asset notices, and Rust library notices.
This inventories licensing evidence, not a legal opinion or source-line audit.
"""
import argparse, json, re, shutil, subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[1]
source=root/'rust-tauri'
rune=root/'.local-rune/rune'
ALLOWED={'MIT','Apache-2.0','Apache-2.0 WITH LLVM-exception','BSD-2-Clause','BSD-3-Clause','ISC','Zlib','Unicode-3.0','Unicode-DFS-2016','BSL-1.0','0BSD','CC0-1.0','Unlicense','CDLA-Permissive-2.0'}
TARGETS={'x86_64-pc-windows-msvc','x86_64-unknown-linux-gnu','x86_64-apple-darwin','aarch64-apple-darwin'}
NOTICE=re.compile(r'(?i)^(licen[cs]e|copying|copyright|notice|ofl|unlicense|third.party|font.notice)')
def run(*args,**kw):
    return subprocess.run([str(x) for x in args],check=True,**kw)
def copy(src,dst):
    dst.parent.mkdir(parents=True,exist_ok=True); shutil.copy2(src,dst)
def terms(expr):
    if not expr:return set()
    return {s.strip() for s in re.split(r'\b(?:AND|OR)\b|[()]|/',expr) if s.strip()}
def collect(target,toolchain,out,offline=False):
    if target not in TARGETS:raise ValueError('unreviewed target '+target)
    out=Path(out); out.mkdir(parents=True,exist_ok=True)
    cargo=['cargo','+'+toolchain]; flags=['--offline'] if offline else []
    rev=run('git','-C',rune,'rev-parse','HEAD',capture_output=True,text=True).stdout.strip()
    assert rev=='bb99a1ea253fa0add45eab271824c274a85e4ca9',rev
    graph=run(*cargo,'tree','--locked',*flags,'--workspace','--target',target,'--edges','normal,build','--prefix','none','--format','{p} | {l}',cwd=source,capture_output=True,text=True).stdout
    # Remove machine-specific absolute paths. Preserve build graph structure/versions/expressions.
    graph=re.sub(r' \([^\n]*?[/\\][^\n]*?\)(?= \|)', '',graph)
    (out/'dependency-graph.txt').write_text(graph,encoding='utf-8')
    meta=json.loads(run(*cargo,'metadata','--locked',*flags,'--format-version','1','--filter-platform',target,cwd=source,capture_output=True,text=True).stdout)
    resolved={n['id'] for n in meta['resolve']['nodes']}
    report=[]; problems=[]
    for p in sorted(meta['packages'],key=lambda p:(p['name'],p['version'])):
        if p['id'] not in resolved:continue
        folder=Path(p['manifest_path']).parent
        dest=out/'crates'/(p['name']+'-'+p['version'])
        files={f for f in folder.iterdir() if f.is_file() and NOTICE.match(f.name)}
        if p.get('license_file'):
            f=folder/p['license_file']
            if f.is_file():files.add(f)
            else:problems.append(f'{p["name"]}: declared license_file does not exist')
        in_rune=folder.resolve().is_relative_to(rune.resolve())
        in_ours=folder.resolve().is_relative_to(source.resolve())
        if in_rune:files.add(rune/'LICENSE')
        elif in_ours:files.add(root/'LICENSE')
        names=[]
        for f in sorted(files):
            name=f.name if f.parent==folder else ('workspace-'+f.name)
            copy(f,dest/name); names.append(name)
        expr=p['license']; ids=terms(expr)
        allow=ALLOWED | ({'OFL-1.1'} if p['name']=='rune-text-fonts' and p['version']=='0.0.1' else set())
        if not ids or ids-allow:problems.append(f'{p["name"]} {p["version"]}: {expr}')
        if not names:problems.append(f'{p["name"]} {p["version"]}: no notice file')
        report.append({'name':p['name'],'version':p['version'],'license':expr,'notices':names,'source':'Rune' if in_rune else 'FilmMeta' if in_ours else p.get('source')})
    # Asset/source notices are not always represented by Cargo's SPDX metadata.
    for f in [rune/'LICENSE',rune/'THIRD_PARTY_NOTICES.md']:
        copy(f,out/'Rune'/f.name)
    for f in (rune/'crates').rglob('*'):
        if f.is_file() and (NOTICE.match(f.name) or "-LICENSE" in f.name.upper()):
            copy(f,out/'Rune'/f.relative_to(rune))
    unicode_src=(rune/'crates/rune-unicode/src/tables/comp.rs').read_text(encoding='utf-8')
    lines=[]
    for line in unicode_src.splitlines():
        if not line.startswith('//'):break
        lines.append(line[2:].lstrip(' '))
    notice='\n'.join(lines)
    assert 'UNICODE LICENSE V3' in notice and 'without prior written authorization' in notice
    (out/'Rune'/'Unicode-3.0-generated-tables.txt').write_text(notice+'\n',encoding='utf-8')
    assert (out/'Rune/crates/rune-a11y/THIRD_PARTY_NOTICES.md').is_file()
    assert (out/'Rune/crates/rune-text-fonts/assets/Inter-LICENSE.txt').is_file()
    # Rust standard library is linked, and has a separate installed copyright inventory.
    sysroot=Path(run('rustc','+'+toolchain,'--print','sysroot',capture_output=True,text=True).stdout.strip())
    rustdocs=sysroot/'share/doc/rust'
    if not (rustdocs/'COPYRIGHT-library.html').is_file():problems.append('Rust standard-library copyright inventory not found')
    else:copy(rustdocs/'COPYRIGHT-library.html',out/'Rust-stdlib/COPYRIGHT-library.html')
    if (rustdocs/'licenses').is_dir():
        shutil.copytree(rustdocs/'licenses',out/'Rust-stdlib/licenses',dirs_exist_ok=True)
    else:problems.append('Rust standard-library license directory not found')
    # Actual target Cargo resolution (includes dev/build; deliberately conservative).
    result={'target':target,'rune_revision':rev,'package_count':len(report),'packages':report,'problems':problems,
            'asset_notices':['Rune/THIRD_PARTY_NOTICES.md','Rune/crates/rune-a11y/THIRD_PARTY_NOTICES.md','Rune/Unicode-3.0-generated-tables.txt','Rune/crates/rune-text-fonts/assets/Inter-LICENSE.txt','Rust-stdlib/COPYRIGHT-library.html'],
            'scope':'Declared Cargo licenses and verbatim source/asset notices. Not a legal or complete source-line review; system libraries not bundled.'}
    (out/'inventory.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    print(f'{target}: {len(report)} resolved packages; {len(problems)} policy/notice gaps')
    if problems:raise SystemExit('\n'.join(problems))
    return meta
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--target',required=True);p.add_argument('--toolchain',required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--offline',action='store_true')
    a=p.parse_args();collect(a.target,a.toolchain,a.output,a.offline)
