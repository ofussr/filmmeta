"""Headless beta.1 preview, keyboard and localization with isolated settings."""
import json, os, subprocess, sys, tempfile
from pathlib import Path
binary=Path(sys.argv[1]).resolve()
root=Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as td:
    temp=Path(td)
    env=dict(os.environ,FILMMETA_DATA_DIR=td,FILMMETA_DEMO_FILES=os.pathsep.join(map(str,[root/'demo-data/own-jpeg.jpg',root/'demo-data/invalid.tif'])))
    def test(lang,events):
        (temp/'settings.json').write_text(json.dumps({'version':1,'language':lang,'open':False}))
        (temp/'events.json').write_text(json.dumps(events))
        subprocess.run([binary,'--script',temp/'events.json','--tree',temp/'tree.json','--size','1200x760','--frames','150','--realtime'],env=env,check=True)
        return (temp/'tree.json').read_text()
    fr=test('fr',[{'t':.3,'type':'tap','key':'preview-toggle-button'},{'t':1.1,'type':'tap','key':'file-1'}])
    assert 'Aperçu' in fr and 'preview-panel' in fr and ('Détails' in fr or 'En-tête' in fr or 'n’est ni JPEG' in fr),fr[:1200]
    de=test('de',[{'t':.3,'type':'tap','key':'file-0'},{'t':.8,'type':'key','name':'F3'}])
    assert 'Vorschau' in de and 'preview-panel' in de and 'JPEG' in de,de[:1200]
    assert json.loads((temp/'settings.json').read_text())['open'] is True
    print('FR preview diagnostic, DE F3 and persisted preview tested')
