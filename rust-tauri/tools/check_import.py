"""Isolated GUI import, duplicate, windowing and backup regression."""
import json,os,sys,tempfile,subprocess,shutil
from pathlib import Path
binary=Path(sys.argv[1]).resolve()
root=Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as folder:
    base=Path(folder)
    photos=base/'Плёнка 125'
    nested=photos/'nested'
    nested.mkdir(parents=True)
    demo=root/'demo-data'
    originals=[]
    for name in ('empty-jpeg.jpg','standard-tiff.tif','dng-camera.dng'):
        originals.append(Path(shutil.copy(demo/name,photos)))
    for n in range(2000):
        shutil.copy(demo/'empty-jpeg.jpg',nested/f'frame{n:04}.jpg')
    prefs=base/'settings.json'
    prefs.write_text('{"version":1,"recursive":true}')
    env=dict(os.environ,FILMMETA_DATA_DIR=folder)
    env.pop('FILMMETA_DEMO_FILES',None)
    def run(events,frames):
        script=base/'events.json'
        script.write_text(json.dumps(events))
        tree=base/'tree.json'
        subprocess.run([binary,'--script',script,'--tree',tree,'--size','1040x760','--frames',str(frames),'--realtime'],check=True,env=env)
        return tree.read_text(encoding='utf-8')
    tree=run([dict(t=.1,drop_files=dict(paths=[str(photos),str(originals[0])],at=[120,125]))],360)
    assert '2003' in tree and 'frame1999.jpg' not in tree and 'frame0000.jpg' in tree,tree[:450]
    print('2003 files imported, duplicate skipped, offscreen row absent')
    env['FILMMETA_DEMO_FILES']=os.pathsep.join(map(str,originals))
    actions=json.loads((root/'tools/ui-tests/batch.json').read_text())
    actions[-1]['t']=2.6
    actions.insert(-1,dict(t=2.0,type='tap',key='backup'))
    run(actions,240)
    assert json.loads(prefs.read_text())['backup_originals'] is False
    assert not list(photos.glob('*.bak'))
    cli=binary.with_name('filmmeta-cli'+binary.suffix)
    files=json.loads(subprocess.check_output([cli,'read',*originals]))['files']
    assert len(files)==3 and all(f['values']['film.name']=='Gold 200' for f in files)
    print('No-backup GUI write verified on three files')
