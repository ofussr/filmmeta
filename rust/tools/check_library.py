"""Run headless alpha.4 library regression with isolated app data and synthetic files."""
from pathlib import Path
import json, os, subprocess, sys, tempfile
root = Path(__file__).resolve().parents[1]
binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as temp:
    base = Path(temp)
    legacy = base / "FilmMeta"
    legacy.mkdir()
    film = dict(manufacturer="Kodak", name="Gold 200", iso=200, process="C-41")
    data = dict(version=1, films=[film], cameras=[], lenses=[], scanners=[])
    prefs = dict(language="en", theme="dark", analog_exif=True, standard_exif=False,
                 visible_fields=["film.name"])
    for filename, document in [("library.json", data), ("settings.json", prefs)]:
        (legacy / filename).write_text(json.dumps(document), encoding="utf-8")
    (base / "rune-preview.json").write_text('{"language":"ru","dark":false,"width":380}',encoding="utf-8")
    originals = {p:p.read_bytes() for p in base.rglob("*.json")}
    photos = [root / "demo-data" / n for n in ("empty-jpeg.jpg","standard-tiff.tif","dng-camera.dng")]
    originals.update({p:p.read_bytes() for p in photos})
    env = dict(os.environ, FILMMETA_DATA_DIR=temp, FILMMETA_DEMO_FILES=os.pathsep.join(map(str,photos)))
    for script in ("new-preset","library-apply"):
        tree = base / "tree.json"
        subprocess.run([binary,"--script",root/"tools/ui-tests"/(script+".json"),"--tree",tree,
                        "--frames","210","--size","1040x760"],env=env,check=True)
        if script=="library-apply":
            text=tree.read_text(encoding="utf-8")
            assert text.count("Gold 200")>=3 and "confirm-save" in text
    def load(name):
        return json.loads((base / name).read_text(encoding="utf-8"))
    migrated=load("settings.json")
    assert migrated["analog_exif"] and migrated["language"]=="ru" and migrated["theme"]=="light"
    assert migrated["visible_fields"]==prefs["visible_fields"] and migrated["width"]==380
    assert load("library.json")["films"]==[film]
    assert load("presets.json")["presets"]==[{"title":"Roll 125",**{"film."+k:v for k,v in film.items()}}]
    assert all(p.read_bytes()==raw for p,raw in originals.items())
    print("Migration, precedence, draft, preset, confirmation and source preservation passed.")
