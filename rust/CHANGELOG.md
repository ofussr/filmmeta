# Changelog

## 1.0.1 — 2026-12-30 (release candidate sources)

- Enable DirectX 12 on Windows and Metal on macOS; retain Linux Vulkan and CPU fallback. Prefer GPU with CPU-first startup on Windows/Linux; native macOS follows Rune Metal-first/fallback policy.
- About reports the attached adapter and graphics API, software GPU, or CPU rendering, in four languages.
- Desktop executable is filmmeta (filmmeta.exe on Windows); release Windows GUI no longer opens a console. The CLI and package identity remain separate.
- Portable ZIPs are the default release output. Native installers are optional on manual dispatch. Updated packaging tests verify the extracted archive and Windows PE subsystem.
- No metadata, scanner decode, personal library or data-location changes.

## 1.0.0 — 2026-12-30 (release sources prepared)

First stable Rust edition of FilmMeta.

- Read and edit 29 FilmMeta metadata fields for film, capture equipment, digitization and development; optional compatible AnalogExif and standard EXIF mirrors.
- Verified JPEG, TIFF and DNG writing without image re-encoding; optional original-file backups, protected confirmations, multi-file edits and progress reporting.
- Personal film/equipment/development library with presets, import/export and migration from the Python edition.
- Read-only colour-managed preview, source ICC v2/v4 handling, background decoding and diagnostic mode.
- File/folder import, drop, startup-file handoff, optional Windows Open with registration; native/fallback menus, keyboard shortcuts, Russian, English, French and German interfaces.
- Original application icon, corrected Windows window title and icon. Owner confirmed successful native Windows compilation and operation of the preceding RC.2.
- Release packaging and manual GitHub Actions workflow for Windows x64, Linux x64, macOS Intel and Apple Silicon, with dependency inventories and installer checks.
- No application-code or dependency changes relative to RC.2; version, release packaging, workflow and documentation only. Native release installers are pending CI.

## 1.0.0-rc.2 — 2026-12-30 (local)

- Remove framework names from the window title, status bar and About version heading. The public app name is FilmMeta.
- Switch Windows runtime icon loading to the embedded Win32 resource group 101. Generate a compatible ICO with six 32-bit DIB frames and the original 256 px PNG, preserving every original RGBA pixel. Use it for EXE and installer.
- Check the installed native window title and both WM_GETICON slots against the embedded resource; avoid generic Explorer icon fallback in the CI test. No dependency, metadata, settings, library or preview changes.

## 1.0.0-rc.1 — 2026-12-30 (local)

- Restore original multi-resolution icon in the Windows EXE, runtime window, installer, desktop files and macOS bundle; show icon in About.
- Match archive to Git repository root, supersede the previous Tauri workflow, retain pinned Rune revision and locked dependencies.
- Collect and enforce target-resolved license policy and notices on all four architectures, including source-embedded Unicode, Rune assets, Rust standard library.
- Add native candidate installer lifecycle checks; no public release or trusted signing.
- No additional editing, preview, metadata or library features.

## 1.0.0-beta.1 — 2026-12-30 (local)

- Restore direct access to the existing preview pane with a persistent button and F3. Add open/save shortcuts and descriptive labels for preview controls.
- Add French and German dictionaries; localize known diagnostic prefixes while retaining external error detail.
- Add four native CI targets and candidate installation/packaging scripts with dependency license evidence. No release publication.
- No changes to the photo writer, storage formats or ICC pipeline.

## 1.0.0-alpha.5 — 2026-12-30 (local)

- Added persistent backup and recursive-import preferences, protected no-backup confirmation, virtual photo rows, modifier selection, background directory traversal, duplicate filtering, drop handling, launch handoff and optional per-user Windows registration.
- WriteReport.backup is now optional. Existing write_photo callers still create backups. No CLI opt-out.

## 1.0.0-alpha.4 — 2026-12-29 (local)

- Added searchable film, camera, lens, scanner, development and named composite preset lists. Added apply-to-draft, add from editor, edit, confirmed deletion and JSON transfer.
- Migrated version-1 Python lists and preferences and alpha.3 preview settings. Added atomic JSON replacement, previous-version backups and external-change detection for list edits.
- Added Russian and English library controls. Photo writer and pinned Rune revision unchanged.

## 1.0.0-alpha.3 — 2026-12-29 (unpublished, local)

- Multi-file selection independent from the single-image preview; select all loaded entries or mark individually.
- Batch draft shows common values and mixed placeholders. Unmarked fields remain untouched; check a field to assign it, or click its × control to explicitly remove custom metadata.
- Preserve digitization method per file by default, or explicitly switch selected files. Inapplicable fields are skipped and counted.
- Before batch/clearing/mode changes, show per-file patch preview and confirmation. Sequential verified writes with independent original backups, per-file results, current progress, and cancellation between files.
- Explicit field clearing removes FilmMeta and matching AnalogExif, never original standard EXIF/XMP; fallback values may remain visible. Empty patch strings now mean custom removal in core/CLI.
- Centralize app wording in Russian and English JSON dictionaries, use Rune label hooks for top-level native/in-window menus, regenerate language selector from registry, and migrate the older boolean language preference.
- Batch editing temporarily hides the preview pane without changing its saved visibility. No new external dependencies.


## 1.0.0-alpha.2.2 — 2026-12-29 (unpublished, local)

- Optimize JPEG/TIFF decode, ICC and resizing in the dev build with dependency-specific optimization; FilmMeta remains debuggable.
- Dedicated preview worker, panic recovery, 30-second cooperative timeout, phase and UI handoff timings; one-worker/write barrier remains.
- ASCII console preview diagnostics.
- Native File, Edit and About menus (Rune Kit fallback): files/folder (non-recursive), clear, exit, edit/save/discard, preview, language, theme, version/licenses and GitHub. Persist language and theme.
- Windows launcher bootstraps pinned Rune and selects MSVC explicitly.
- Native Windows preview latency and menu behavior in this build require verification.


## 1.0.0-alpha.2.1 — 2026-12-29 (unpublished, local)

- Read-only collapsible, adjustable preview pane with fit/fill, expansion and saved visibility/width.
- Background single-worker decoding, cancellation tokens and generation checks prevent stale frames.
- JPEG/TIFF and rendered DNG previews, ICC v2/v4 via moxcms, 16-bit transformation prior to quantization, diagnostic bypass.
- DNG embedded JPEG SubIFD support, no RAW/IR substitution.
- Synthetic ICC regression tests, optional independent Little CMS comparison, private scan smoke tests.
- Native display ICC/HDR, full zoom/pan, unsupported grayscale/multiband/CMYK and broader DNG RAW layouts remain open.

## 1.0.0-alpha.2 — 2026-12-29 (unpublished, local)

### Added
- Shared Rust writer for 29 FilmMeta fields, digitization mode and schema version.
- Optional AnalogExif and standard EXIF mirrors, preservation of previous digitizer EXIF snapshot.
- exifkit 0.3.0 (MIT) for EXIF and TIFF/DNG tag 700; custom JPEG APP1 insertion/replacement.
- Source-span XMP edits using the existing XML parser: untouched vendor XML, encoding, padding, packet wrapper and unmanaged properties remain intact.
- Independent verification of TIFF directories, non-edited tag values and every strip/tile/embedded-JPEG payload by SHA-256; JPEG protected-header and scan hash verification.
- Same-directory temporary output, independent readback, verified unique original backup and atomic replacement.
- CLI write command with per-file output, errors and backup paths; desktop single-file edit/draft/save workflow.
- Regression tests, private-file reproducibility instructions and documentation.

### Changed
- Version advanced from 1.0.0-alpha.1; workspace MSRV increased to 1.100, since exifkit requires Rust >=1.95.
- Reader and 29-field schema are retained; Tauri remains upstream, Rune is the local desktop host.

### Known limits
- Alpha: no batch edit UI, individual-field deletion, preset editor, recursive folder import, release packaging or Steamworks.
- Conservative write refusals for unsupported or suspicious structures. No extended XMP or BigTIFF writing. ASCII-only optional standard EXIF mirroring.
- Linux tested locally; Windows/macOS and OS-native file picker remain unverified.

## 1.0.0-alpha.1 — local Rune reader experiment
- Native reader adapter; 28 legacy/Python fixtures; light/dark and English/Russian interface.
