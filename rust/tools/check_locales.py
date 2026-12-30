"""Every locale must have identical keys and interpolation placeholders."""
import json, re
from pathlib import Path
root=Path(__file__).resolve().parents[1]/'ui/locales'
base=json.loads((root/'en.json').read_text(encoding='utf-8'))
for lang in ('ru','fr','de'):
    d=json.loads((root/(lang+'.json')).read_text(encoding='utf-8'))
    assert set(d)==set(base), (lang,set(d)^set(base))
    for k,v in base.items():
        assert d[k].strip(),(lang,k)
        assert sorted(re.findall(r'\{\w+\}',v))==sorted(re.findall(r'\{\w+\}',d[k])),(lang,k)
print(f'4 locales, {len(base)} keys each; all placeholders match')
