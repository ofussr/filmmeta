#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
temp="$(mktemp -d)"
mount="$temp/mount"
mkdir "$mount"
trap 'hdiutil detach "$mount" >/dev/null 2>&1 || true; rm -rf "$temp"' EXIT
dmg="$(find "$root/dist" -maxdepth 1 -name '*.dmg' -print -quit)"
test -n "$dmg"
hdiutil attach "$dmg" -readonly -nobrowse -mountpoint "$mount"
mkdir "$temp/install" "$temp/data"
printf 'must survive\n' >"$temp/data/sentinel.txt"
export FILMMETA_DATA_DIR="$temp/data"
# DMG distribution uses drag-copy, simulate into a temp Applications directory.
ditto "$mount/FilmMeta.app" "$temp/install/FilmMeta.app"
app="$temp/install/FilmMeta.app"
test -f "$app/Contents/Resources/FilmMeta.icns"
plutil -lint "$app/Contents/Info.plist"
test "$(plutil -extract CFBundleIconFile raw "$app/Contents/Info.plist")" = FilmMeta.icns
codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/filmmeta-cli" fields >/dev/null
"$app/Contents/MacOS/filmmeta-rune" --preview-check "$root/rust-tauri/demo-data/own-jpeg.jpg" "$root/rust-tauri/demo-data/standard-tiff.tif"
# Replace the app bundle without touching the data directory.
rm -rf "$app"
ditto "$mount/FilmMeta.app" "$app"
test -f "$app/Contents/MacOS/filmmeta-rune"
rm -rf "$app"
test ! -e "$app"
test "$(cat "$temp/data/sentinel.txt")" = 'must survive'
echo 'macOS DMG copy, signature check, icon, CLI, preview, same-version replacement and removal passed.'
