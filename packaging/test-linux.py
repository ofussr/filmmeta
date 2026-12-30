"""Test actual DEB installation, upgrade/reinstall and removal in an isolated dpkg root.
No host package database or user settings are touched. Optional --previous tests real upgrade.
"""
import argparse, subprocess, tempfile, os, pathlib, json, shutil
P=pathlib.Path
root=P(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('package',type=P);p.add_argument('--previous',type=P);a=p.parse_args()
pkg=a.package.resolve()
def run(*args,**kw):return subprocess.run([str(x) for x in args],check=True,**kw)
with tempfile.TemporaryDirectory(prefix='filmmeta-package-test-') as temp:
 t=P(temp); target=t/'root'; adm=target/'var/lib/dpkg';adm.mkdir(parents=True)
 (adm/'status').write_text('')
 data=t/'user-data';data.mkdir()
 sentinel=data/'settings.json';sentinel.write_text('{"language":"ru","version":1}')
 saved=sentinel.read_bytes()
 env=dict(os.environ,FILMMETA_DATA_DIR=str(data))
 # Deliberately isolated root has no dependency packages; actual external deps checked by running binaries.
 dpkg=['dpkg','--root='+str(target),'--admindir='+str(adm),'--force-not-root','--force-depends','--no-triggers','--path-include=/usr/share/doc/filmmeta/*','--log='+str(t/'dpkg.log')]
 run(*dpkg,'--install',a.previous.resolve() if a.previous else pkg)
 run(*dpkg,'--install',pkg)
 expected=run('dpkg-deb','-f',pkg,'Version',capture_output=True,text=True).stdout.strip()
 assert 'Version: '+expected in (adm/'status').read_text()
 binary=target/'usr/bin/filmmeta-rune'
 cli=target/'usr/bin/filmmeta-cli'
 assert binary.is_file() and cli.is_file()
 desktop=target/'usr/share/applications/org.ofussr.FilmMeta.desktop'
 assert 'Icon=org.ofussr.FilmMeta' in desktop.read_text() and 'Exec=filmmeta-rune %F' in desktop.read_text()
 assert (target/'usr/share/icons/hicolor/256x256/apps/org.ofussr.FilmMeta.png').is_file()
 if shutil.which('desktop-file-validate'):run('desktop-file-validate',desktop)
 assert (target/'usr/share/doc/filmmeta/licenses/Rune/Unicode-3.0-generated-tables.txt').is_file()
 inv=json.loads((target/'usr/share/doc/filmmeta/licenses/inventory.json').read_text());assert not inv['problems']
 run(cli,'fields',env=env,stdout=subprocess.DEVNULL)
 run(binary,'--preview-check',root/'rust-tauri/demo-data/own-jpeg.jpg',root/'rust-tauri/demo-data/standard-tiff.tif',env=env)
 run(*dpkg,'--remove','filmmeta')
 assert not binary.exists() and not desktop.exists() and sentinel.read_bytes()==saved
 print('Linux DEB installation, '+('upgrade from previous package' if a.previous else 'same-version reinstall')+', icon/desktop entry, CLI, preview, removal and user-data preservation passed.')
