# Third-party dependencies

## Alpha.5

Uses Rune single-instance, native file drops and virtual rows from the existing pinned checkout. The optional Windows script uses PowerShell and the system registry API. No added package dependencies.

## Alpha.4 desktop storage

The desktop crate now also directly uses tempfile (MIT OR Apache-2.0), already locked for the core writer. No new third-party package or bundled library content was introduced.

FilmMeta's own code is licensed under MIT; see the repository LICENSE. Upstream Rune is pinned as documented in README, not bundled into this source archive.

Metadata core:
- exifkit 0.3.0 — MIT; normal dependency libm, MIT.
- kamadak-exif 0.6.2 — BSD-2-Clause.
- roxmltree 0.21.2 — MIT OR Apache-2.0.
- serde / serde_json — permissive dual license.
- sha2 — MIT OR Apache-2.0; tempfile — MIT OR Apache-2.0.
- xmpkit, Exiv2, pyexiv2, Qt and Python are not linked into this Rust implementation.

The source distribution does not bundle third-party binaries. Cargo.lock pins versions; the runtime/build graph must be audited before releasing any binary, with applicable license texts and notices collected. The Rune-specific deny.toml policy is not a completed distribution audit. Rune's own assets and optional platform features require review, particularly fonts, system dependencies and platform packages. Steamworks is not integrated or redistributed. This is not a commercial-release clearance.

## Recorded local graph, 2026-12-29
`cargo +stable tree --locked -p filmmeta-rune --edges normal,build --prefix none --format '{p} | {l}'` on Linux found only MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense and Unicode-3.0 expressions, plus MIT AND OFL-1.1 for `rune-text-fonts`. No GPL/LGPL/MPL expressions appeared in that active build graph. OFL is explicitly scoped to the font crate in deny.toml. This checks declared licenses, not all asset attributions, unused target features, distribution obligations, or every platform's dependencies.

## Preview additions
- image 0.25.10 — MIT OR Apache-2.0 (JPEG/TIFF features only).
- tiff 0.11.3 — MIT.
- moxcms 0.8.2 — BSD-3-Clause OR Apache-2.0.
- Little CMS 2 is used only by the optional independent validation script, not linked into FilmMeta.
Linux active normal/build dependency graph was checked again; no GPL/LGPL/MPL expressions. Full binary distribution audit remains open.

## Alpha.2.2
Rune Kit and Rune Kit Core are part of the same pinned Rune checkout; the facade selects only its menu feature. See the pinned Rune license and Cargo.lock. Recheck platform-specific dependency and asset licenses before binary distribution.
The active Linux normal/build graph was checked again after adding Rune Kit: no GPL/LGPL/MPL expressions. It additionally includes 0BSD OR MIT OR Apache-2.0 (permissive); full native platform distribution review is pending.

## Alpha.3
No dependency versions, features or third-party assets changed relative to alpha.2.2. The batch editor and locale dictionaries are FilmMeta project code. Prior license audit scope and distribution limitations still apply.

## Beta.1

No Rust dependency changes. Four-language dictionaries, interface changes and packaging scripts are FilmMeta code. The original MIT LICENSE is included at the archive root. Candidate packaging copies the target dependency inventory, available package license/notice files, upstream Rune notices and font license files. This is not certification of license completeness: review packages lacking explicit text, embedded asset attribution, system dependencies and redistribution obligations separately per platform. Inno Setup, dpkg-deb and hdiutil are external build tools, not linked into FilmMeta. Do not publish candidate artifacts before the audit.

## RC.1 target audit

Pinned Rune revision and Cargo.lock dependency versions are unchanged. FilmMeta's original icon (ICO/SVG and derived PNG/ICNS/256px RGBA) is project artwork covered by the project's MIT license. Target-resolved Cargo inventories, including normal/build/dev resolution, were examined for Windows x64, Linux x64, macOS Intel and macOS Apple Silicon; see ../packaging/evidence. Counts: 109, 116, 109 and 109 packages respectively, zero unreviewed expressions or missing collected notice files under the policy. The active normal/build graphs contain no GPL/LGPL/MPL declarations. The allowlist accepts all terms conservatively; OFL-1.1 is permitted only for pinned rune-text-fonts. This is a check of declared licensing and available notices, not a complete source-line audit/legal opinion.

The package generator includes each crate's license/notice files (shared Rune/FilmMeta copyright where applicable), Rune's root and crate notices (including Chromium cursors, accessibility attribution, font notices, SVG and third-party grammar/math asset notices), the verbatim Unicode-3.0 header from rune-unicode's generated table, and the installed Rust standard-library copyright inventory and license texts. The latter contains notices for upstream components that are not necessarily in the shipped binary; their inclusion does not assert that every listed codebase is linked. OS system libraries are not redistributed in these packages. Review source-derived attribution and platform-specific obligations before public release.

## RC.2

No change to the dependency set or license policy. The Windows-compatible icon is a pixel-preserving format conversion of FilmMeta’s own original icon; no third-party asset introduced.

## 1.0.0

The release retains the RC.2 dependency versions, pinned Rune revision, assets and MIT license policy. Target inventories are collected for the stable version; release packaging regenerates the notices per native target. No new third-party code or assets.

## 1.0.1

The pinned Rune source revision and external crate versions are unchanged. Native DX12/Metal feature forwarding adds two optional Rune workspace packages to Cargo.lock (rune-media-av and rune-media-surface); this is conservative resolution evidence, not a statement that media playback is enabled. The four target inventories were regenerated: 118 packages on Linux, 111 each on Windows and both Macs, zero declared-license policy or notice-file gaps. Portable archives and optional installers include the same collected notices; this remains a declared-license and source-notice check, not a legal opinion.
