"""Collect actual resolved crate licenses for a redistributable prototype."""
import argparse
import json
import shutil
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("destination", type=Path)
args = parser.parse_args()
destination = args.destination
licenses = destination / "licenses"
licenses.mkdir(parents=True, exist_ok=True)
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked"], text=True, encoding="utf-8"))
reviewed_mpl = {("cssparser", "0.38.0"), ("cssparser-macros", "0.7.1"),
                ("dtoa-short", "0.3.5"), ("option-ext", "0.2.0"), ("selectors", "0.41.0")}
source_packages = []
summary = []
for package in metadata["packages"]:
    if package["source"] is None:
        continue
    root = Path(package["manifest_path"]).parent
    target = licenses / (package["name"] + "-" + package["version"])
    candidates = [p for p in root.iterdir() if p.is_file()
                  and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"))]
    if package.get("license_file"):
        candidates.append(root / package["license_file"])
    unique = list(dict.fromkeys(candidates))
    target.mkdir(exist_ok=True)
    for source in unique:
        if source.is_file():
            shutil.copyfile(source, target / source.name)
    if not any(p.is_file() for p in unique):
        raise SystemExit("Missing license information: " + package["name"])
    if "MPL-2.0" in (package.get("license") or ""):
        if (package["name"], package["version"]) not in reviewed_mpl:
            raise SystemExit("Unreviewed MPL dependency: " + package["name"])
        source_target = destination / "third-party-source" / target.name
        shutil.copytree(root, source_target, dirs_exist_ok=True)
        source_packages.append(target.name)
    summary.append({
        "name": package["name"], "version": package["version"],
        "license": package.get("license"), "repository": package.get("repository"),
        "authors": package.get("authors", []),
        "licenseFiles": [p.name for p in unique if p.is_file()],
    })
shutil.copyfile(Path("..") / "LICENSE", licenses / "FilmMeta-MIT.txt")
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
for name in ["COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT"]:
    source = sysroot / "share" / "doc" / "rust" / name
    if source.is_file():
        shutil.copyfile(source, licenses / ("Rust-" + name + ".txt"))
(destination / "dependency-licenses.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
notice = """FilmMeta — Rust/Tauri prototype
Copyright (c) 2026 Mikhail Dmitrievich Miruschenko.
FilmMeta source is licensed under MIT.

The licenses directory preserves license texts and attribution notices from
the exact resolved dependency packages. dependency-licenses.json records
their versions, declared licenses and upstream repositories. The listing
also includes build and test dependencies for completeness.

Unmodified MPL-2.0 dependency source packages are included in third-party-source.
Those source files remain under MPL-2.0, with their original notices intact;
the FilmMeta MIT license does not replace or restrict their license terms.
MPL-2.0 text is included with those packages. See their individual licenses.
https://www.mozilla.org/en-US/MPL/2.0/

Linux desktop builds dynamically use system GTK and WebKitGTK. These system
components have separate licenses, including LGPL terms. They are not bundled
in this portable archive; retain distribution-provided notices and replacement
rights when packaging or redistributing those system libraries.

Windows desktop builds require Microsoft's WebView2 Runtime, governed by
Microsoft's own terms. The WebView2 Runtime is not bundled in this archive.

No Python, pyexiv2, Exiv2, Qt or Steamworks SDK runtime is included.
"""
(destination / "THIRD_PARTY_NOTICES.txt").write_text(notice, encoding="utf-8")
print("Collected license metadata for", len(summary), "resolved third-party crates")
print("Included MPL source packages:", ", ".join(sorted(source_packages)))
