# Validation — FilmMeta

## Reproduction
```sh
cargo +stable test --locked -p filmmeta-core -p filmmeta-cli
cargo +stable build --locked -p filmmeta-rune
```
The original 28 Python-oracle fixtures are synthetic and included. Tests check values, provenance, backup bytes, optional mirrors, mode changes, unsafe input refusal, JPEG limits and XML byte preservation. No private photographs are included.

## Local private-file scan tests, 2026-12-29
First integrated CLI run on three provided originals **copied into a temporary validation folder** and four synthetic JPEG/TIFF files: 7/7 successful. Both DNGs suppressed standard EXIF mirroring. The TIFF used the explicitly enabled standard EXIF mirror (only planned fields may change).
- Lightroom DNG, 34,711,986 bytes: 329 image payload ranges verified.
- SilverFast TIFF, 114,159,920 bytes: 5,946 strips verified, RGB 8 bit/channel and thumbnail.
- SilverFast DNG, 177,750,696 bytes: 8,836 strips verified, RGB 16 bit/channel, previews and separate full-resolution 16-bit grayscale layer consistent with IR; its 42,009,000 bytes are included. Original 147,677-byte SilverFast XMP is patched without reserializing its vendor property content.
- Synthetic own/empty/AnalogExif JPEG and standard TIFF all passed.

All transactions used SHA-256 verification before replacing copies; source images were never modified. Save the user files locally, copy into a temporary directory, use `filmmeta-cli write --patch patch.json --analog-exif --standard-exif <copies>` as documented; result JSON contains backup names and verified range counts.

Earlier standalone experiment: addition/change/removal on both SilverFast inputs, all original non-pointer tags and all image data blocks stayed byte-identical; original XMP packet was recovered byte-identically on removal. That standalone experiment is not a substitute for testing the integrated GUI.

## Limitations
The results apply to these files and tests, not every TIFF/DNG layout. No native Windows/macOS validation, Steam packaging or independent real scanner decoding beyond byte-level preservation. The desktop headless tests do not prove native OS dialog behavior.
- A second integrated CLI run applied Unicode/XMP edits to every one of the 28 synthetic Python-oracle fixtures: 28/28 successful, with unique original backups.

## Regression run
- Rust tests: 15 passed (5 XML unit tests, 4 compatibility integration tests, 6 writer integration tests); the latter cover all 28 fixtures again, mirrors, mode change, backups, malformed/extended/oversized XMP and link refusal.
- Independent Python inventory of real files checks all image payloads and byte-exact original backup; original XML descriptions/padding are also checked as raw prefix/suffix where no existing property is edited.

For a repeatable, independent private scan check (Python 3.11+ standard library only):
```sh
python tools/validate_scans.py target/debug/filmmeta-cli /path/to/scan.tif /path/to/scan.dng
```
The test copies each input to a temporary folder, changes the metadata twice, switches digitization mode and verifies the backups, all non-pointer tags, all image blocks and unchanged original SHA-256. The test does not bundle the private inputs.

### Repeat writes on private scans
The independent validation script completed two writes on each of the three private files (6/6), with all 15,111 image payload ranges preserved on each pass. Non-pointer tags verified: 135 (Lightroom DNG), 70 (SilverFast DNG), 37 (SilverFast TIFF). Original inputs and backups remained byte-exact.

### Rune headless GUI
Built and tested on Linux with Rust 1.101.0. Rune fell back to CPU rendering because no GPU adapter was available. The GUI script selected an empty synthetic JPEG, changed the digitization method to scan, entered Gold 200, enabled AnalogExif and saved. CLI readback confirmed Gold 200 and scan; the backup matched the original byte-for-byte. The screenshot and accessibility tree showed the saved value and backup notice. Rune emitted debug warnings about dynamic unkeyed siblings; the tested flow still completed. Native windowing, file-picker and GPU behavior remain unverified.

Reproduce from the Rust workspace:
```sh
work="$(mktemp -d)"
cp demo-data/empty-jpeg.jpg "$work/edit.jpg"
FILMMETA_DEMO_FILES="$work/edit.jpg" target/debug/filmmeta-rune --script tools/ui-tests/save.json --tree "$work/tree.json" --snap "$work/saved.png" --size 1040x760 --frames 120
target/debug/filmmeta-cli read "$work/edit.jpg"
cmp demo-data/empty-jpeg.jpg "$work/edit.jpg.filmmeta.bak"
```

For constrained Linux build environments, use CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0 and CARGO_INCREMENTAL=0 to reduce build artifact size.

## Alpha.2.1 preview validation — 2026-12-29

18 Rust tests passed (15 previous plus 3 preview). Synthetic 16-bit TIFF with an ICC v4 profile, source-byte preservation, diagnostic bypass, orientation, cancellation, sRGB identity and malformed profile rejection. Adobe RGB, Display P3 and ProPhoto RGB ICC v4 synthetic profiles were compared to independent Little CMS 2 with 16-bit RGB source/destination and relative colorimetric intent: maximum difference respectively within 0–1 of 255 across the two RGB samples per profile. This is a limited sample test, not a monitor calibration or comprehensive CMS benchmark.

Independent run (Linux, optional installed Little CMS 2):
```sh
work="$(mktemp -d)"
FILMMETA_ICC_TEST_EXPORT="$work" cargo test --locked -p filmmeta-rune sixteen_bit_profiles_and_raw
python tools/compare_preview_lcms.py "$work"
```

Private inputs (read-only, SHA-256 unchanged):
- Lightroom DNG: rendered embedded JPEG 679 × 1024, sRGB declared.
- SilverFast DNG: rendered 16-bit RGB 256 × 177, SFprofT (OpticFilm 8300i) ICC v2 converted to sRGB. Larger untagged preview was intentionally not used; IR/RAW are excluded.
- SilverFast TIFF: 7390 × 4944, 8-bit RGB, Adobe RGB (1998) ICC v2 converted to sRGB; output 2048 × 1370.
- Synthetic JPEG: ICC v4.

GUI headless CPU screenshot verified decoded photo, expanded/collapsed panel and switching selected file. No native monitor ICC v4, HDR or multi-display verification yet. No private photos or screenshots are included in the source archive. Wheel zoom/pan and drag resizing not yet implemented.

## Alpha.2.2 — 2026-12-29

- Linux Rust 1.101.0: locked dev build passed; 20 tests passed (5 XML, 4 compatibility, 6 writer, 3 CMS/preview, 2 desktop timeout/ASCII).
- GUI regression on a synthetic copy: edited Gold 200, selected scan, enabled AnalogExif, saved; independent CLI readback confirmed FilmMeta and AnalogExif values; original-file backup byte-identical.
- Headless CPU GUI exercised Edit > Preview, JPEG/TIFF switching, expand/restore and selection; all three completed with the correct selected image and under 100 ms end-to-end for tiny synthetic fixtures. Menu screenshot verified File/Edit/About and disabled Save/Discard when no edit is active.
- The owner's progressive Display P3 ICC v4.3 JPEG (1920 x 2560, 776886 bytes) was checked on Linux without modifying the source. The old isolated unoptimized pipeline took 8.47 s (owner's Windows CLI alpha.2.1: 10.014 s). The alpha.2.2 integrated debug CLI took 704, 586 and 1239 ms (three runs; median 704 ms). Output 1536 x 2048, still ICC -> sRGB. Different build hosts and dependency resolution in the isolated harness preclude a strict same-machine A/B speedup claim. No private photograph is distributed.
- JPEG metadata preservation: comparison of the owner's original backup vs edited test file identified only the added 387-byte XMP APP1 segment; after removing that segment, bytes matched exactly, including ICC and JPEG scan data. This earlier alpha.2.1 transaction is distinct from the new synthetic write regression.
- Dependency scan of active Linux normal/build graph: no GPL, LGPL or MPL license expressions; this is a declared-license check, not a complete binary release audit.
- The 30-second timer requests cooperative cancellation and reports failure; it cannot forcibly interrupt a decoder stuck inside a library. In this case saving remains protected until the worker exits. Actual native Windows/macOS menu and preview latency still require tests. No real display or monitor ICC calibration claim is made. Existing Rune debugging warnings about dynamic unkeyed siblings remain.
- Windows bootstrap script is provided but has not been executed on Windows in this environment.
- Real-time headless CPU GUI on that same private JPEG: queue 0 ms, decode to RGB16 131 ms, ICC 39 ms, orientation/resize 637 ms, RGBA 21 ms, total worker and UI handoff 834 ms; final accessibility tree showed the correct JPEG dimensions and Display P3 ICC v4 -> sRGB status. A non-real-time simulation ran its virtual frames ahead of the worker, so the real-time run is the relevant GUI check.

## Alpha.3 — 2026-12-29

- Linux locked Rust debug build: FilmMeta CLI and Rune desktop compiled. All 26 Rust tests passed (5 XML, 4 compatibility, 7 writer, 10 desktop). The new tests cover mixed values, untouched values, explicit deletion, per-file digitization compatibility, cancellation between writes, and matching localization dictionary keys.
- Headless Rune CPU GUI: selected three synthetic JPEG/TIFF/DNG files; assigned Gold 200 and enabled AnalogExif; confirmed the individual write plan. CLI readback verified all three, preserved their original digitization methods and standard EXIF, and byte-identical backups. A second multi-file GUI test explicitly removed the film name from three copies; CLI readback confirmed removal, preservation of other resolved values and EXIF, and byte-identical backups of each pre-removal input.
- Single-image regression: GUI saved Gold 200 and scanner digitization to a synthetic JPEG; independent CLI readback and comparison of backup against the original passed.
- Headless screenshots verified Russian menu, mixed-value editor and per-file confirmation screen. Both dictionaries have 252 matching keys; external diagnostic text may remain untranslated. No native Windows/macOS tests, real monitor calibration, or large-batch performance measurements were performed for this version. Rune's debug warnings about unkeyed dynamic siblings persist. Batch writes are independently transactional, not all-or-nothing; cancellation occurs between files.
- No private scans are bundled and no changes were pushed to GitHub.

## Alpha.4 — 2026-12-29

Linux locked debug CLI and Rune build succeeded. cargo test --locked --workspace: 31 passed (5 XML, 4 compatibility, 7 writer, 15 desktop). Five new tests cover one-time migration and backup, validated import and deduplication, draft application, no-clobber export and external edit protection, and reproduction mapping.

Run python tools/check_library.py target/debug/filmmeta-rune from the workspace. The headless GUI test uses isolated temporary application data, migrates Python-format lists and combines legacy settings with alpha.3 preferences, applies to three demo formats, creates a named preset, restarts and verifies the confirmation tree and source bytes. Passed. A separate CPU GUI run loaded JSON written by the original Python PresetStore and Settings classes. Source JSON hashes were unchanged. Screenshots inspected at 1040 x 760 logical pixels.

Native Windows/macOS dialogs, real roaming profiles, GPU rendering and parallel application instances have not been tested. Rune debug warnings about unkeyed siblings persist.
Two separate confirmation-and-write runs on synthetic copies passed. CLI readback confirmed all four film fields on JPEG, TIFF and DNG in each run. All six backups matched their originals byte for byte.

## Alpha.5 — 2026-12-30

- Locked Linux workspace tests passed (35 total, 5 XML, 4 compatibility, 8 writer, 18 desktop). The no-backup test exercises all 28 synthetic fixtures, verifies readback and preservation of pre-existing backups. Additional coverage includes queued relative Unicode paths, Ctrl/Shift selection logic, a 3,000-file subtree, repeated paths, cancellation and a symlink loop on Unix.
- Cross-target cargo check --locked --workspace --target x86_64-pc-windows-msvc passed on Linux. This checks Rust types and target-specific compilation without producing or running a Windows EXE. No native MSVC linker, Explorer, PowerShell registry changes, physical drag or Windows process handoff tested here. Verify on Windows with two launches, including a relative path containing spaces, a queued import while editing, opt-in registration and removal. Warnings from Rune and an unused mutable binding in the Windows migration branch remain.
- Locked Linux debug build passed. Run python tools/check_import.py target/debug/filmmeta-rune and python tools/check_library.py target/debug/filmmeta-rune from the Rust workspace. Both passed. Rune's headless drop simulation loaded 2,003 synthetic photos with a duplicate input and recursive mode enabled. An offscreen filename was absent from the rendered tree. The GUI turned off backups at confirmation, persisted the preference and wrote three photos (JPEG, TIFF, DNG). CLI readback verified all three. No .bak appeared. Prior migration, library and preset regressions passed.
- Headless input on three fixtures produced two selected files for Ctrl-click, three for Shift-click and three for Ctrl+A. Russian confirmation screenshot reviewed. These tests do not measure real large-scan throughput.

## Beta.1 — 2026-12-30

- Linux x86_64, Rust 1.101.0: locked debug workspace build passed; 36 Rust tests passed (5 XML, 4 compatibility, 8 writer, 19 desktop). No new dependencies. Four dictionaries contain 303 identical keys and matching interpolation placeholders. Known diagnostic localization retains third-party details.
- Headless GUI (actual Rune renderer): the persistent preview button opened, closed and reopened the pane; JPEG and TIFF selection both decoded; selected TIFF and preview agree in the saved screenshot. French diagnostic and German F3 keyboard toggle/persistence verified by tools/check_beta_ui.py. This is not native screen-reader testing.
- tools/check_import.py passed for 2,003 synthetic photographs, recursive drop/deduplication, virtual list and no-backup write with independent CLI readback of JPEG/TIFF/DNG. tools/check_library.py passed for settings migration and precedence, draft/preset creation, confirmation and unchanged source contents.
- Local Debian candidate built using the debug executable; dpkg-deb inspected and extracted, and extracted CLI executed successfully. A complete target dependency graph and a resolved inventory were collected separately; package generation is a candidate test, not a public distribution clearance. All declared licenses in the Linux normal/build graph are permissive or OFL (embedded fonts); no GPL/LGPL/MPL expressions. Rune root licenses and available crate/font notices collected. Inventory includes 116 resolved packages; 50 did not declare a license file present in the immediate crate folder (mostly Rune workspace crates, FilmMeta and procwatch); review the shared repository notices and any gaps before public distribution.
- GitHub Actions matrix and Windows Inno Setup, Linux DEB and macOS DMG generators prepared. Native Windows/macOS jobs not executed. No claim of code signing, notarization, successful native installer installation, monitor ICC correctness, or native accessibility validation. Existing upstream warnings and dynamic unkeyed-sibling diagnostics persist.
- No private photos embedded. GitHub unchanged. Added tests, source distribution and six maintained documentation files.

## RC.1 — 2026-12-30

- Linux x86_64, Rust 1.101.0: locked debug build and workspace tests passed, 37 tests (5 XML, 4 compatibility, 8 writer, 20 desktop). The added icon-resource test validates the original multi-resolution ICO and the generated Windows resource structure. Four localization dictionaries retain 303 keys. Headless Rune GUI verified the About logo, preview control and keyboard/localization behavior; import (2,003 synthetic photographs, three-format no-backup metadata writes) and library migration/preset regressions also passed.
- Original ICO and SVG preserved byte-for-byte. PNG and ICNS derived from these assets. Windows resource compiled into a test PE DLL with LLVM's MSVC-style linker; the resource table contains seven RT_ICON images and the RT_GROUP_ICON entry (ID 101). This does not establish native Windows Explorer, window or taskbar display.
- All four target dependency graphs were resolved and audited: Linux x86_64 116 packages; Windows x86_64, macOS x86_64 and macOS aarch64 109 each. Zero declared-license policy or collected-notice gaps. The audit includes Rune workspace/font/asset notices, Unicode table attribution and Rust standard-library notices. This is not a source-by-source legal audit or a determination of every system or linked-library obligation.
- Actual beta.1 DEB installed, upgraded to RC.1, and removed using a separate dpkg root/database inside a user namespace. Verified launcher, icon, notices, CLI and JPEG/TIFF preview from the installed candidate. Removal preserved the user-data sentinel. Dependency checks were bypassed in the isolated database; the executable used the host runtime libraries. This local DEB uses a debug build, not a production release build.
- GitHub Actions native build/installer smoke tests are configured, but not run here. Windows and both macOS native installation, window/taskbar/Dock icons, physical file handoff and previous-version upgrade still require appropriate machines. No trusted signing/notarization or real ICC monitor/screen-reader validation. Existing upstream Rune compiler/runtime warnings remain. No private files included; no changes pushed.

## RC.2 — 2026-12-30

- Owner reported RC.1 runs on Windows, but its title bar and taskbar still show generic icons. Window title also included the framework name. No claim that RC.1's runtime icon passed on Windows.
- RC.2 exposes only FilmMeta as the visible application name; the framework remains identified in technical documentation and dependency notices. Linux locked debug workspace build and all 37 tests passed (5 XML, 4 compatibility, 8 writer, 20 desktop). Locked Windows MSVC cross-target cargo check passed; this is compilation/type checking, not native execution.
- Compared all seven original ICO frames pixel-by-pixel with the derived Windows-compatible ICO using Pillow: exact RGBA match at each size. Six DIB frames from 16 to 128 pixels, plus original 256 px PNG. Rust validates the DIB headers and sizes, resource IDs and payloads. LLVM MSVC-style linker linked the generated resource into a test PE DLL; objdump showed seven RT_ICON entries and group 101.
- The four target license inventories were regenerated, no policy/notice gaps (116 Linux, 109 each other target). No dependency changes.
- Native Windows test now opens the real application, verifies title FilmMeta and compares both WM_GETICON icon slots to the EXE resource at 32 and 128 px. It uses isolated demo data and closes only the launched test process. The test script is connected to CI; neither the script nor the Windows GUI has run natively here. Explorer/taskbar visual confirmation, Windows installer and macOS tests remain pending. No GitHub push; no trusted signing.

## 1.0.0 — 2026-12-30

- **Native Windows x64 (project owner):** RC.2 compiled successfully and ran correctly after the application-title and icon correction; the owner confirmed operation on 2026-12-30. Earlier Windows alpha builds also demonstrated metadata writing, saving and library persistence. This is an owner-reported native check, not a claim that every Windows CI/installer test has been run. No separate native execution of the final 1.0.0 version has been performed yet.
- Release 1.0.0 retains every Rust source file, original/derived artwork and all external Cargo.lock entries byte-for-byte from RC.2. Only workspace version, release packaging/workflow, dependency evidence and documentation changed.
- Four 1.0.0 target license inventories regenerated: 116 resolved packages Linux x64, 109 each Windows x64, macOS Intel and macOS Apple Silicon; zero declared-license policy/collected-notice gaps. No change in third-party dependency versions. The check is not a complete legal review.
- Release metadata set to 1.0.0 for all formats; Debian version compares newer than 1.0.0~rc.2. Python packaging scripts compile, macOS shell script syntax checked, and the workflow parsed with four targets and workflow_dispatch only.
- Native release CI, platform installer execution, actual installed-version upgrades (other than the prior isolated beta.1-to-RC.1 DEB test), macOS visual behavior and native ICC/screen-reader validation remain pending. No signing certificate or notarization is supplied. GitHub has not been modified; the owner will upload and run Actions manually.
- Linux x64 with Rust 1.101.0: final 1.0.0 locked debug workspace build and all 37 tests passed (5 XML, 4 compatibility, 8 writer, 20 desktop). CLI version reports FilmMeta 1.0.0 and JPEG/TIFF preview smoke passed. Four language dictionaries, 303 keys per language, matching interpolation placeholders. Existing upstream Rune warnings remain. Production release-profile binaries/installers are reserved for native CI.

## 1.0.0 native CI — 2026-12-30

- Manual GitHub Actions run [52727377965](https://github.com/ofussr/filmmeta/actions/runs/52727377965): all four native Rust workspace test and optimized build steps completed successfully (Windows x64, Linux x64, macOS Intel and Apple Silicon). Both macOS targets also passed packaging and installer smoke checks and uploaded artifacts.
- Windows stopped after compilation because the locale checker opened UTF-8 JSON using the default Windows code page (cp1252). The checker now specifies UTF-8 explicitly; CI enables Python UTF-8 mode and checks localization before Rust compilation.
- Linux stopped at the headless GUI regressions: Rune script/tree options require development tooling, which is disabled in the production release executable. The CI job now builds debug desktop and CLI binaries for the headless regressions; installer generation and installed-binary smoke checks retain the optimized release profile. No regression checks are removed.
- The corrected workflow remains manual-only. Windows and Linux packaging and installed-binary smoke results are pending a new manual run; prior macOS results do not verify those targets.

## 1.0.1 — 2026-12-30
- Source baseline: published FilmMeta 1.0.0 commit 19a62a8b66b1e64e5c0be006fcec2f196cd27346. Reconstructed all tracked source paths from the saved 1.0.0 archive and the GitHub revision, verified Git blob hashes. Metadata core, CLI, preview decoder, library, import and batch source remain byte-identical.
- Linux x64 with Rust 1.101.0: locked debug workspace build, 38 Rust tests passed (5 XML, 4 compatibility, 8 writer, 21 desktop). The additional unit test checks renderer diagnostics across CPU, hardware GPU and software GPU identities. Four locale dictionaries have 308 matching keys and interpolation placeholders.
- Linux headless GUI: French diagnostic, German keyboard preview toggle, 2,003-file import and duplicate handling, no-backup three-format writes with CLI verification, library migration/preset/confirmation tests passed. About screenshot and accessibility tree show FilmMeta 1.0.1, the logo and actual CPU renderer fallback; no graphics adapter was available in the test environment. This does not test native hardware GPU handoff, native color management or GPU performance.
- Locked cross-target cargo check passed on Linux for Windows x86_64 MSVC (DX12), macOS aarch64 and macOS x86_64 (Metal). These are type/build-script checks, not native links or executions. Cargo feature trees checked for all four targets: DX12 on Windows, Metal on both Mac targets, Vulkan available on Linux, CPU boot retained. No external crate version changes.
- Four new target license inventories collected: 118 Linux, 111 each Windows/macOS Intel/macOS Apple Silicon; no declared-license or collected-notice gaps. Two additional optional Rune packages appear in conservative Cargo resolution. Not a complete legal audit.
- Actual Linux debug portable ZIP generated with license evidence; extracted archive passed executable name, executable mode, CLI version/fields, JPEG/TIFF preview and isolated user-data preservation checks. An initial ZIP creation encountered Unix-epoch license file timestamps; fixed by clamping ZIP timestamps without rewriting original notices. This is not an optimized release binary test. Python packaging syntax, macOS shell syntax and four-target manual-only workflow structure checked; installers default off. Native Windows GUI subsystem/console absence and icon (including forced CPU), Mac bundle signature/name, portable release artifacts and optional installers are checked by the manual native CI, not yet run for 1.0.1.
- No private files included. GitHub remains unchanged; owner uploads and dispatches the workflow manually. Native Windows/macOS execution, GPU performance, release builds and clean-machine runtime compatibility remain unverified.
