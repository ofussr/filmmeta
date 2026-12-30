#!/usr/bin/env python3
"""Private regression runner: use source scans locally; never modify or distribute them."""
import argparse
import hashlib
import json
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

WIDTH = {1:1,2:1,3:2,4:4,5:8,6:1,7:1,8:2,9:4,10:8,11:4,12:8,13:4}
POINTERS = (330,34665,34853,40965)
OFFSETS = (273,324,513)

def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def inventory(path):
    """Independent TIFF parser for known, well-formed private test samples."""
    data = path.read_bytes()
    endian = "<" if data[:2] == b"II" else ">"
    assert struct.unpack_from(endian+"H", data,2)[0] == 42
    short = lambda p: struct.unpack_from(endian+"H",data,p)[0]
    long = lambda p: struct.unpack_from(endian+"I",data,p)[0]
    seen, tags, blocks, packet = set(), {}, {}, None
    def walk(pos, key):
        nonlocal packet
        if not pos: return
        assert pos not in seen
        seen.add(pos)
        count = short(pos)
        entries = {}
        for i in range(count):
            offset = pos+2+i*12
            tag, typ, n, value = struct.unpack_from(endian+"HHII",data,offset)
            length = WIDTH[typ]*n
            value = data[offset+8:offset+8+length] if length <= 4 else data[value:value+length]
            assert len(value) == length and tag not in entries
            entries[tag] = (typ,n,value)
            if tag == 700 and key == "IFD0": packet = value
            elif tag not in POINTERS + OFFSETS: tags[key,tag] = (typ,n,hashlib.sha256(value).digest())
        def numbers(t):
            typ,n,value = entries[t]
            return struct.unpack(endian+{1:"B",3:"H",4:"I",13:"I"}[typ]*n,value)
        for offset_tag, count_tag in ((273,279),(324,325),(513,514)):
            if offset_tag not in entries: continue
            offsets, counts = numbers(offset_tag), numbers(count_tag)
            assert len(offsets) == len(counts)
            for i,(p,n) in enumerate(zip(offsets,counts)):
                assert p+n <= len(data)
                blocks[key,offset_tag,i] = n,hashlib.sha256(memoryview(data)[p:p+n]).digest()
        for t in POINTERS:
            if t in entries:
                for i,p in enumerate(numbers(t)): walk(p,f"{key}/{t}:{i}")
        walk(long(pos+2+12*count),key+"/next")
    walk(long(4),"IFD0")
    return tags,blocks,packet

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli",type=Path)
    parser.add_argument("images",type=Path,nargs="+")
    args=parser.parse_args()
    for original in args.images:
        original=original.resolve()
        original_hash=digest(original)
        tags,blocks,packet=inventory(original)
        with tempfile.TemporaryDirectory(prefix="filmmeta-private-") as tmp:
            target=Path(tmp)/original.name
            shutil.copyfile(original,target)
            patch=Path(tmp)/"patch.json"
            for values in (
                {"film.name":"FilmMeta test: Плёнка","method":"scan","scanner.model":"TEST"},
                {"film.name":"FilmMeta test: Kodak","method":"camera","copy_camera.model":"TEST"}
            ):
                before=digest(target)
                patch.write_text(json.dumps(values,ensure_ascii=False),encoding="utf8")
                result=subprocess.run([str(args.cli.resolve()),"write","--patch",str(patch),"--analog-exif",str(target)],check=True,capture_output=True,text=True)
                report=json.loads(result.stdout)["files"][0]
                assert digest(Path(report["backup"]))==before
                current_tags,current_blocks,current_packet=inventory(target)
                assert current_tags==tags and current_blocks==blocks
                assert report["imageBlocksVerified"]==len(blocks)
                assert current_packet is not None
                assert digest(original)==original_hash
            print(json.dumps({"name":original.name,"blocks":len(blocks),"nonPointerTags":len(tags),"transactions":2,"status":"pass"},ensure_ascii=False))
if __name__=="__main__": main()
