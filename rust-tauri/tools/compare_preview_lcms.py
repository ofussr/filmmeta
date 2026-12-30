"""Compare synthetic 16-bit ICC samples from Rust tests to independent Little CMS 2.
Optional validation only; no Little CMS dependency in the application.
"""
import ctypes as c
import ctypes.util
import pathlib
import sys

lib = c.CDLL(ctypes.util.find_library("lcms2") or "liblcms2.so.2")
for name, args, ret in [
    ("cmsOpenProfileFromMem", [c.c_void_p, c.c_uint32], c.c_void_p),
    ("cmsCreate_sRGBProfile", [], c.c_void_p),
    ("cmsCreateTransform", [c.c_void_p, c.c_uint32, c.c_void_p, c.c_uint32, c.c_uint32, c.c_uint32], c.c_void_p),
    ("cmsDoTransform", [c.c_void_p, c.c_void_p, c.c_void_p, c.c_uint32], None),
    ("cmsDeleteTransform", [c.c_void_p], None),
    ("cmsCloseProfile", [c.c_void_p], c.c_int),
]:
    f = getattr(lib, name)
    f.argtypes, f.restype = args, ret
fmt = (4 << 16) | (3 << 3) | 2  # TYPE_RGB_16
src = (c.c_uint16 * 6)(12000, 38000, 22000, 50000, 15000, 30000)
files = sorted(pathlib.Path(sys.argv[1]).glob("*.icc"))
assert len(files) == 3, "Expected the three generated ICC fixtures"
for p in files:
    icc = p.read_bytes()
    a = lib.cmsOpenProfileFromMem(icc, len(icc))
    b = lib.cmsCreate_sRGBProfile()
    assert a and b
    t = lib.cmsCreateTransform(a, fmt, b, fmt, 1, 0)
    assert t
    dst = (c.c_uint16 * 6)()
    lib.cmsDoTransform(t, src, dst, 2)
    expected = [round(x / 257) for x in dst]
    rgba = list(p.with_suffix(".rgba").read_bytes())
    actual = rgba[:3] + rgba[4:7]
    maximum = max(abs(x - y) for x, y in zip(expected, actual))
    print(p.stem, "max 8-bit channel difference:", maximum)
    lib.cmsDeleteTransform(t)
    lib.cmsCloseProfile(a)
    lib.cmsCloseProfile(b)
    assert maximum <= 2, (expected, actual)
