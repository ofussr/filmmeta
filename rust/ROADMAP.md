# Roadmap

## alpha.5 — archive workflow
- [x] Optional photo backups, folder recursion, canonical path deduplication, progress, cancellation, virtual photo list and range selection.
- [x] Drop, startup paths, secondary launch forwarding and opt-in Windows registration.
- [ ] Verify Explorer registration, modifier clicks and shell handoff on native Windows. Profile memory on real scan archives.

## alpha.2.2 — responsiveness and desktop menus
- [x] Dependency-specific dev optimization; preserve color arithmetic.
- [x] Phase diagnostics, panic handling and cooperative timeout with a single worker.
- [x] Native/fallback File, Edit, About, settings and non-recursive folder import.
- [ ] Confirm Windows JPEG preview UI latency and per-monitor display handling.
- [ ] Native menu, folder chooser and real display tests on Windows/macOS.


## alpha.2 — metadata writing
- [x] Select MIT-compatible replacement for pyexiv2; no xmpkit TIFF writer.
- [x] Rust write plan, own/AnalogExif/optional standard mirrors.
- [x] XMP source-span patching, same-directory transactions, backup and verification.
- [x] CLI multi-file write and per-file result.
- [x] Single-image Rune edit UI.
- [ ] Validate independently on Windows and macOS; verify filesystem permissions, ACLs and atomic replacement there.
- [ ] More files: BigTIFF/extended XMP (currently refusal), compression/byte-order/vendor variants, MakerNotes, malformed TIFF, additional scanner RAW and camera RAW DNGs.

## alpha.2.1 — read-only preview
- [x] JPEG and RGB TIFF/DNG rendered previews, adjustable panel, fit/fill and expansion.
- [x] ICC source conversion in 16-bit precision, diagnostic mode, background single worker.
- [x] Private scan checks and independent CMS comparison.
- [ ] Actual monitor ICC v4, HDR/SDR and multi-monitor validation; platform output color management.
- [ ] Wheel zoom, pan, drag resize, gray/CMYK/multiband images and broader DNG decoding.

## alpha.3 — batch editor
- [x] Multi-file selection, mixed/common values and explicit assignment/removal.
- [x] Per-file digitization handling, confirmation and per-file results.
- [x] Sequential write progress and cancellation between files.
- [x] Centralized Russian/English dictionaries and menu titles.
- [ ] Independently validate Windows/macOS native behavior, large batches and cancellation during real disk I/O.

## alpha.4 — personal library
- [x] Editable searchable lists, composite presets, draft application and import/export.
- [x] Migrate Python v1 data and Rune preferences, preserve previous JSON versions.
- [ ] Confirm native Windows/macOS dialogs and paths, multiple application instances and large libraries.

## beta.1 — combined alpha.6 and beta.1
- [x] Virtualize confirmation and result rows.
- [x] Persistent preview control, four interface languages, known diagnostics, keyboard shortcuts and accessible preview labels.
- [ ] Native screen-reader and keyboard validation; additional third-party diagnostics as needed.
- [x] CI matrix and candidate packaging scripts, target dependency evidence collection.
- [ ] Run native CI; verify installers, shell integration, and full distribution compliance before public releases.
- [ ] Steamworks integration and legal/packaging review before publishing or distributing any Steam build.


## rc.1 / rc.2 — stabilize for publication
- [x] Prepare original icon, desktop/installer assets and About badge (rc.1).
- [x] Windows owner confirmed rc.1 starts; reported generic title-bar/taskbar icons.
- [x] rc.2 switches Windows to bitmap icon resources and removes the framework name from visible version/title labels.
- [x] Owner confirmed successful RC.2 native Windows compilation and operation after title/icon correction.
- [x] Align repository-root layout and CI workflow; prepare native installer lifecycle tests.
- [x] Resolve all four target dependency/license inventories; collect notices and fail on missing/unreviewed declarations.
- [ ] Execute Windows and macOS native jobs and visual checks, confirm real installed-version upgrades.
- [ ] Complete publication review of all source-embedded attributions and trusted signing/notarization policy.
- [x] Prepare 1.0.0 release source from validated RC.2 without application-code changes.

## 1.0.0 — release
- [x] Version and packaging metadata synchronized; manual-only release workflow configured.
- [x] Owner uploaded sources to GitHub and ran native release jobs.
- [x] Native 1.0.0 installer smoke checks succeeded across both runs; real upgrade and visual checks remain open.
- [x] Owner published 1.0.0 with all four target artifacts.

## 1.0.1 — release corrections
- [x] Native GPU features, CPU fallback and renderer identification.
- [x] Rename desktop executable; Windows release GUI subsystem; preserve CLI console.
- [x] Portable ZIP default, optional installers, manual-only workflow.
- [ ] Verify real Windows/Linux GPU handover, CPU fallback and performance, Metal on native Macs, Windows console-free launch and extracted release packages in native CI.

GitHub publication remains manual. Do not ship private user images in public fixtures or release archives.
