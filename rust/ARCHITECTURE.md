# Architecture

## Alpha.5 import and persistence

The primary Rune instance handles raw launch arguments relative to the caller working directory. The initial launch, shell callbacks, picker and drops enter the same queue. A cancellable worker walks iteratively and reads metadata in order. Canonical path sets prevent repeated imports. Incremental batches feed the UI. Virtual rows bound photo-list layout, while filtering and counters scan the loaded metadata. All snapshots remain in memory. Job confirmation and results also use virtual rows.

The desktop captures backup_originals at commit. Only backup creation is conditional. Both modes verify the temporary output and recheck the original before atomic replacement.

## Alpha.4 personal data

desktop/rune/src/library.rs uses the field catalogue to build forms and map shared camera/lens entries to either role. The library schema retains Python v1 lists plus developments. Named presets use a separate v1 array of title plus fully qualified field IDs. Load and import validate a candidate before updating state. Conflicting external list changes require a restart. File replacement uses flushed, synced same-directory temporary files and tempfile persistence. No multi-process locking or cross-document transaction is provided. UI preferences use settings.json. The reader respects imported visible_fields, while editing still exposes all applicable fields.

## Alpha.3 batch editor

Batch UI is separated into desktop/rune/src/batch.rs. Checkboxes select targets independently of the active image. A frozen target list and per-field apply/remove sets create per-file WritePatch plans; mixed input never implies removal. Empty batch assignment is rejected unless the explicit remove control is selected. Per-file effective method is kept by default; incompatible field operations are counted. A pending plan contains immutable paths, individual patches, options and skipped entries. Review precedes batch/clear/mode-changing writes; no mutation until confirmation.

A single sequential background task invokes the existing verified writer per file, checks cancellation between jobs, and reports outcomes; completed files are not rolled back. Preview reads cannot overlap writing. Explicit clear targets only custom XMP tags in the same protected transaction, so standard metadata fallback can remain. In the core/CLI, omitted keys mean keep and empty values explicitly mean clear, a semantics change from alpha.2.

The locale registry embeds JSON dictionaries using include_str; localized UI text is retrieved by keys, native Rune menu names via Label::Menu, and settings store a language identifier. Low-level library diagnostics and license documents retain their original text.


## Alpha.2.2 desktop changes

The read-only pipeline remains 16-bit RGB -> ICC to sRGB -> orientation -> bounded resize -> RGBA8. Dev-profile opt-level 3 for image, zune-jpeg, moxcms, pxfm and tiff accelerates loops without changing the algorithm. A dedicated preview thread publishes through AppHandle; an independent watchdog waits on a channel for consumption by the UI. Generation tokens protect against stale results and delayed watchdog events. Panics become error results. A timeout cancels cooperatively, ends the loading indication, but does not forcibly terminate a decoder or permit concurrent writing. No preview starts while the writer is in flight. Stage timings go to stderr; Pixels construction is not GPU presentation time.

MenuItem definitions drive native system menus and Rune Kit fallback, with shared callbacks and reactive enabled/checked state. Local settings stay separate from photo metadata. Folder import is non-recursive.

## Metadata model
`catalog/fields.json` in the UI is the authoritative 29-field catalogue. The reader remains `kamadak-exif` + `roxmltree`, with FilmMeta XMP taking precedence, then AnalogExif, then standard fallbacks. The DNG digitizer routing depends on the explicit scan/camera method. The writer shares the catalogue and ports the Python `make_tags` policy in `write_plan.rs`. Empty strings explicitly remove existing custom properties; invalid identifiers, ISO and integer values are rejected. Inactive-mode FilmMeta fields are removed, as are the corresponding AnalogExif fields when the mirror is selected. Standard mirroring is opt-in; never performed on DNG, including DNG detected by tag in a .tif file.

## Writer pipeline
1. Inspect regular original file, format, 1 GB limit and initial SHA-256/metadata identity.
2. Validate patch and create an edit plan without modifying source.
3. Parse XMP (DTD disabled), remove affected direct property attributes/elements by source span, insert a new RDF Description with explicit namespace URIs. Do not reserialize unmodified XML. Preserve UTF-8/UTF-16 BOM and encoding, padding, unrelated XML and its vendor payload.
4. TIFF/DNG: exifkit stream rewrite of native TIFF graph, including XMP XMLPacket tag 700. JPEG: optionally update EXIF with exifkit, then replace only XMP APP1; preserve all other segments and complete compressed scan/tail. Duplicate or extended XMP is refused.
5. Independently inspect TIFF IFD graph, including IFD chains, SubIFDs, EXIF, GPS and interoperability pointers. Hash the exact bytes of all strips, tiles and JPEG thumbnails. Compare every other tag's type/count/content except legitimate relocatable pointers, primary XMP and explicitly mirrored standard fields. JPEG verifies bytes of all non-edited segments and scan/tail. Independently re-read metadata; compare planned values.
6. Flush and sync temp file; copy permissions and timestamps; recheck source fingerprint; if enabled, create a unique backup with exclusive create and verify its SHA-256. Recheck original, then atomically persist the temp file over original. If final persist fails the backup is retained.
7. Return verified snapshot/backup path. Desktop runs writes in a sequential background task; per-file results include failures and backup paths.

## Decisions
- exifkit 0.3.0 is pinned, enabled only for std/jpeg/tiff. It handles structural relocation safely on the tested files.
- xmpkit 0.1.6 is **not** a dependency. Earlier lab testing showed its TIFF writer corrupting image data. Whole-packet serialization is also unnecessary.
- The existing JPEG parser is extended to write XMP; no raster decoder or encoder is used.
- SHA-256 image checks cover the referenced payloads, not every conceivable proprietary offset convention. Unrecognized TIFF types, duplicate tags, suspicious IFD topology and excessive limits cause refusal. This is not a claim of universal RAW compatibility.
- File fingerprint checks reduce concurrency risk but are not a cross-process exclusive lock; atomic replacement semantics and metadata copying differ across operating systems. Filesystem aliases/xattrs/ACLs are not fully preserved by this prototype. Recovery from an original backup requires that backups were enabled.

## Preview subsystem (alpha.2.1)

The desktop-only preview module uses image (JPEG), tiff (RGB TIFF and rendered DNG directories) and moxcms. It never calls the writer or writes a thumbnail to the source file. The worker owns its read handles, checks a cancellation token between work units/rows, and serializes decode jobs. Generation numbers reject stale results; closing the panel clears its pixel handle. Decode size is bounded; the visible texture is sRGB RGBA8 after 16-bit conversion and resize. DNG RAW/IR directories are excluded by type and photometric interpretation. Prefer a tagged rendered DNG preview over a larger untagged one. No explicit monitor-profile transform is applied in this alpha.2.1; Rune/platform output behavior and native ICC v4/HDR remain validation work.

## beta.1 interface and distribution

The preview toggle uses the existing preview visibility state, generation invalidation, settings persistence and single-worker safety gates. The language registry embeds four dictionaries; keys and interpolation variables are validated together. Known core and decoder diagnostics map to UI keys, with original external error details retained. No metadata schema, transactional writer or library migration changes. Native CI uses the exact pinned Rune revision; each target builds and packages independently. Packaging stages license evidence and does not publish releases. Native installer and accessibility checks remain required.

## rc.1 packaging architecture

Original ICO/SVG are preserved; PNG/ICNS and raw About icon are derived assets. A dependency-free build script converts the derived Windows-compatible ICO to Win32 resource records for MSVC linking (7 RT_ICON resources and one RT_GROUP_ICON, ID 101). Six small frames are 32-bit DIB with alpha and AND masks; the largest remains PNG. On Windows Rune loads group 101 at 32 and 128 pixels rather than creating icons from decoded PNG pixels. Other platforms still load the original PNG at runtime. Linux desktop ID org.ofussr.FilmMeta matches installed icon and desktop entry. macOS bundle CFBundleIconFile points to included ICNS. User settings/data layout unchanged. The Git-root overlay, native CI matrix, isolated package lifecycle tests and fail-closed target license inventory live under packaging/ and .github/workflows.

## 1.0.0 release workflow

The stable version retains RC.2 application code and dependency resolution. Build and installer metadata use 1.0.0. GitHub Actions runs only on manual dispatch and uploads tested artifacts with notices, never publishes automatically. The owner reported successful native Windows RC.2 compilation and operation.

## 1.0.1 renderer and executable
The package remains filmmeta-rune internally; its binary target is filmmeta. The Windows release GUI uses the PE Windows subsystem, while debug and CLI targets retain console behavior. The icon resource link argument targets filmmeta. The existing ProgID is kept for compatibility with 1.0.0, but shell command paths and launchers use the new binary name.
Target-scoped Rune features enable DX12 and Metal while retaining Vulkan on Linux. CpuFirst::Gpu preserves CPU-first startup on Windows/Linux and Metal-first with no-device CPU fallback on macOS (no macOS background CPU-to-GPU handoff in this pinned revision). About reads the live AppHandle adapter identity, not an enumerated device, and distinguishes software GPU and CPU rendering. The image decode/ICC/write pipeline is unchanged.
Portable ZIP is generated from staged release executables and license evidence; macOS ZIP contains the signed-as-ad-hoc .app. Installer packaging is opt-in; CI remains manually dispatched.
