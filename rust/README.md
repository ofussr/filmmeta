# FilmMeta — Rust / Rune editor

## Quick start

Portable release ZIPs require no installation. Extract the full archive; run FilmMeta.exe on Windows, filmmeta on Linux, or FilmMeta.app on macOS. Settings remain in the normal per-user data directory, not beside the executable. The Windows portable ZIP includes the optional open-with.ps1 registration helper; it prefers the adjacent FilmMeta.exe and never runs automatically. Portable means no installation; Linux still needs compatible glibc and the platform runtime/display libraries. The source archive uses the build instructions below.

Extract into a stable directory. From that directory run the first command once to build and start the desktop app. The second command is optional and registers the resulting executable for Open With for this Windows user. Run it again after moving or replacing the installation. Use -Executable with an absolute path for custom Cargo targets. The registration script prefers a release EXE if present.

```powershell
powershell -ExecutionPolicy Bypass -File .\run-windows.ps1
powershell -ExecutionPolicy Bypass -File .\open-with.ps1
```

Remove this registration with `powershell -ExecutionPolicy Bypass -File .\open-with.ps1 -Action Unregister`. Registration writes the FilmMeta.Rune.Photo ProgID and five OpenWithProgids entries under HKCU only. It leaves UserChoice untouched. The application never registers itself.

Drop files or folders on the window, pass paths as arguments or open supported files through Windows. File > Include subfolders is off initially. Symlinks and Windows reparse points are skipped. Repeated canonical paths are ignored. Selection uses Ctrl-click, Shift-click, Ctrl+Shift-click and Ctrl+A in the list. The Edit menu selects filtered results. The sidebar checkbox still applies to the full list. File arrivals during editing, library use or a running job wait in memory until idle. Closing exits without persisting that queue.

Back up original files is checked by default. It appears in the editor and on the confirmation panel. Changes are remembered in settings.json. With backups disabled, confirmation is required even for a single field. Old copies remain. Without a backup there is no automatic recovery of overwritten metadata. JSON settings and library backups are separate. The CLI retains mandatory backups.

Version **1.0.1** (release sources prepared; native release verification pending). FilmMeta edits metadata of film photographs; it does not retouch or re-encode source images. This implementation preserves the Python application's FilmMeta XMP schema and its 29-field catalogue. See [CHANGELOG](CHANGELOG.md), [architecture](ARCHITECTURE.md), [validation](VALIDATION.md), [roadmap](ROADMAP.md) and [third-party notices](THIRD_PARTY_NOTICES.md).

FilmMeta base: published 1.0.0 source revision `19a62a8b66b1e64e5c0be006fcec2f196cd27346`.
Rune: `bb99a1ea253fa0add45eab271824c274a85e4ca9`. No upstream repository changes.

## Personal library

Run the supplied run-windows.ps1 from the extracted root. Open Edit > Personal library or use the button in the sidebar. The first five categories share library.json. Presets use presets.json. Search matches stored values. Add, edit or delete entries independently of a photograph. Import merges all categories in the selected file type, skipping identical entries. Export to a new JSON filename. Existing export files are protected.

Apply fills the editing draft for the current selection. A camera or lens can also be applied for reproduction. Select scan or camera digitization in the editor first when needed. Batch Keep retains per-file compatibility filtering. Save in the photo editor commits changes through the original writer. Add from an active draft fills the form from nonempty fields (checked fields only for a batch). Review the fields before saving a preset, especially the roll and frame identifiers. Presets never schedule deletions or switch digitization modes.

Windows uses %APPDATA%\FilmMeta, macOS uses ~/Library/Application Support/FilmMeta and Linux uses $XDG_CONFIG_HOME/FilmMeta (default ~/.config/FilmMeta). On first use the program looks for Python data under FilmMeta/FilmMeta and, on Linux, under the XDG data directory. A matching version-1 library is copied when the destination is absent. Existing Rune preview preferences take precedence over legacy settings on migration. The latest previous JSON documents are retained under backups/. When enabled, original photo backups remain beside the photos. No persistent thumbnail cache or log is created. FILMMETA_DATA_DIR overrides the directory for isolated tests. Demo mode alone disables persistence.

## Build locally

Rust stable 1.101.0 was used for testing (the workspace declares MSRV 1.100). Rune is a separate source checkout at the relative path below; no precompiled third-party binaries or private photos are distributed.

From the archive root:
```sh
mkdir -p .local-rune
git init .local-rune/rune
git -C .local-rune/rune remote add origin https://github.com/anomalyco/rune
git -C .local-rune/rune fetch --depth 1 origin bb99a1ea253fa0add45eab271824c274a85e4ca9
git -C .local-rune/rune checkout --detach FETCH_HEAD
cd rust
cargo test --locked -p filmmeta-core -p filmmeta-cli
cargo build --locked -p filmmeta-rune
cargo run --locked -p filmmeta-rune
```
On Linux the native file picker relies on the XDG Desktop Portal FileChooser. Alpha.2.1 was independently run on Windows by the project owner, who confirmed opening, writing and saving. The project owner reported alpha.2.2 working on Windows; the owner confirmed alpha.5 library persistence and ordinary operation. Beta.1 compiled successfully on Windows; RC.1 ran and exposed a generic icon regression. The owner subsequently confirmed successful native RC.2 compilation and operation after the icon and title correction.

### Windows (PowerShell)

From the archive root, execute run-windows.ps1 using PowerShell (powershell -ExecutionPolicy Bypass -File .\run-windows.ps1). The script clones the pinned Rune revision if absent, refuses a different existing checkout, and launches the MSVC Rust 1.101.0 toolchain. Git, rustup and MSVC C++ build tools must already be installed. Initial builds need network access. The native window title is FilmMeta. To check the actual Windows window and taskbar icon handles after building, close the running application and from the repository root run:

```powershell
powershell -ExecutionPolicy Bypass -File .\packaging\check-windows-icon.ps1 -Exe .\rust\target\debug\FilmMeta.exe
```

The script uses an isolated demo window and compares both Win32 icon slots to the actual EXE resource; it does not modify existing user data.

## GUI

File, Edit and About replace the title toolbar. Native system menus are used where supported; Rune Kit provides an in-window fallback. File > Open folder imports supported regular files directly in the folder or recursively if enabled. Edit > Settings contains language and theme. About contains version, the active renderer and adapter name, dependency notices and the upstream GitHub link. Windows uses DirectX 12, Linux Vulkan, macOS Metal, with CPU fallback. Rune starts Windows/Linux opaque windows on the CPU and can hand over to a hardware GPU; macOS normally opens directly on Metal or uses CPU if no device is available. Software GPU adapters are identified separately. Set RUNE_CPU_FIRST=only before launch for CPU diagnostics. Native dynamic GPU handoff and performance still require real GPU testing.

Open JPEG/TIFF/DNG files. For ordinary editing select a photo; for batch editing mark the checkboxes next to loaded files (or Select all, which includes all loaded files even if the filename filter is active). Click Edit. Common values are shown in the draft; mixed values have a placeholder. In a batch, check each intended assignment and enter a nonempty value. Click the × beside a field to request removal instead. All unchecked fields remain unchanged.

Keep digitization preserves each file's own method; Scanner/Camera explicitly switches all marked files, and incompatible role fields are skipped. Standard EXIF mirroring is opt-in and never applied to DNG. Review the per-file patch and counts, then confirm writing. Sequential saves produce independent results and optional backups. Stop writing cancels only jobs not yet started. This is not an all-or-nothing multi-file transaction; already completed files remain saved. A batch temporarily hides the preview without changing its saved setting.

A single-field clear (empty text) or explicitly marked batch removal removes FilmMeta XMP and its corresponding AnalogExif property; the existing standard EXIF and standard XMP remain intact, including fallbacks that may continue to appear in the reader. Switching digitization removes inactive FilmMeta fields and, with AnalogExif compatibility enabled, their associated AnalogExif fields. Any destructive edit requires confirmation.

Russian, English, French and German labels, including menu titles, reside in ui/locales; language identifiers and files are registered in LANGUAGES. Known core and preview diagnostic prefixes are localized; external OS/library details and license texts remain verbatim. The former boolean language setting is read for compatibility.


## CLI
```sh
filmmeta-cli fields
filmmeta-cli read photo.jpg scan.tif frame.dng
filmmeta-cli write --patch patch.json --analog-exif scan.tif frame.dng
filmmeta-cli write --patch patch.json --standard-exif photo.jpg
```
Example `patch.json`:
```json
{"film.manufacturer":"Kodak","film.name":"Gold 200","film.iso":"200","method":"scan","scanner.manufacturer":"Plustek","scanner.model":"OpticFilm 8300i"}
```
Write is an explicit in-place operation with an automatically created, uniquely named `.filmmeta.bak` original. Errors are reported per file; later files still run. Exit code 0 means success, 1 means one or more file errors, 2 means bad arguments. Copy valuable images first when first using this release.

In a patch JSON, omit a key to leave it untouched; an empty string explicitly removes that field from FilmMeta and its matching AnalogExif property. It never deletes standard EXIF/XMP. A patch containing only nonexistent custom fields is refused. **Do not feed older blank-filled form exports as patches.**

Write limits: classic TIFF/DNG and JPEG, regular non-symlink files under 1 GB; no BigTIFF, extended or multiple standard JPEG XMP packets, unsupported TIFF types or malformed structures, read-only XMP, standard EXIF/XMP deletion, or Unicode standard EXIF mirrors. Unicode FilmMeta/AnalogExif XMP is supported. Separate private data must not be placed in the source distribution.

## Read-only preview

Use the persistent Preview button beside Edit, Edit > Preview, or F3 to open/close the right pane. Ctrl+O opens files and Ctrl+S requests saving (Command on macOS); write confirmation and safety gates remain in force. Use −/+ to change its width, the fit/fill button to change framing, and the corner button or double-click to expand. Panel width, visibility, language and theme are saved in per-user FilmMeta/settings.json. Closing or switching the selection invalidates pending work; only one dedicated decoder runs at a time. A 30-second watchdog reports a timeout and requests cancellation. Saving stays protected until the decoder exits. Select the file again to retry after cancellation. Diagnostic No ICC omits the source conversion for comparison. It is not persisted. Normal mode converts embedded ICC to sRGB in 16-bit precision using moxcms, then displays an 8-bit preview through Rune; no monitor ICC is changed or manually applied. Untagged RGB assumes sRGB and reports this. Native per-monitor profile handling, HDR and gamut fidelity must still be tested on Windows/macOS/Linux with real displays. An unsupported/malformed ICC raises an error, rather than silently showing incorrect colors.

JPEG, classic TIFF RGB 8/16-bit, and already-rendered RGB DNG previews are supported. DNG prefers a correctly tagged embedded preview, including bounded standalone JPEG SubIFDs. RAW demosaicing, grayscale/CMYK/multiband TIFF, arbitrary TIFF layouts, full-resolution zoom/pan and wider display gamut output are not implemented. Source decoding is bounded to 60 MP, TIFF decoder default memory limits, output 2048 px longest side; one in-flight preview. Metadata editing remains available when the pane is closed; saving waits for the active preview decode to finish.

For independent read-only smoke checks:
```sh
cargo run --locked -p filmmeta-rune -- --preview-check photo.jpg scan.tif frame.dng
```

Preview diagnostics report header/decode, ICC, orientation/resize, RGBA conversion, worker duration, GUI queue/dispatch and pixel-object creation latency in milliseconds. They do not measure physical screen presentation. ASCII separators and Unicode escapes avoid Windows console code-page corruption. On Windows, the release desktop executable has the GUI subsystem and no console; use the debug command above for text diagnostics. The release preview-check still reports success/failure through its exit code. The separate filmmeta-cli.exe retains its console. Optimized dependencies retain the intended 16-bit color processing.

## Release builds

The archive-root GitHub Actions workflow tests and builds on native Windows x64, Ubuntu x64, macOS Intel and Apple Silicon runners. The repository checkout must preserve this archive's relative directory structure. Run Build desktop packages manually in Actions. It uploads tested release artifacts, not GitHub releases. Extract the Actions artifact wrapper and publish the contained portable ZIP (and optional installers), not the outer wrapper. The packaging script always creates a portable ZIP with dependency notices. The optional installers workflow input (default false) or --installers switch also produces Windows Inno Setup (optional per-user Open with), Linux Debian and macOS DMG packages. The native portable smoke checks extract the real ZIP, test CLI and preview, and validate the Windows GUI subsystem and icons. Windows and macOS package creation is not verified locally; no signing certificate or notarization is supplied. The generated license inventory is evidence for review and is not a completed distribution audit. See VALIDATION.md for actual executed checks. No automatic publishing is configured.

For a local native package, after building the workspace with the named native toolchain, run from archive root:
```sh
python packaging/package.py --target x86_64-unknown-linux-gnu --toolchain 1.101.0-x86_64-unknown-linux-gnu
```

## Icons and package validation

The original FilmMeta ICO (seven native sizes) and SVG are included unchanged. Windows embeds a pixel-identical compatible ICO (small sizes as 32-bit bitmaps, largest as PNG) into the linked EXE through a standard resource built by Rust; the runtime loads the embedded group 101. Linux installs PNG/SVG icons and the matching desktop entry; macOS uses an ICNS derived from the original design. The About view displays the original icon at 64 logical pixels with 256 px source.

Repository release layout now matches the existing Git root; see ../packaging/RELEASE_CHECKLIST.md. Native CI runs tests and builds for the four targets, collects dependency and asset notices, packages them, and exercises portable archives and (when requested) installation/reinstallation/removal on disposable runners. No public release is created automatically. The owner confirmed the RC.2 native Windows build and launch, including corrected title/icon. The published 1.0.0 installers passed native CI; new 1.0.1 native package, GPU and visual checks are pending.
