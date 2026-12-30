# FilmMeta

<p align="center"><img src="rust/desktop/rune/assets/filmmeta.svg" width="128" alt="FilmMeta"></p>

Local metadata editor for film photography. Read and write FilmMeta and compatible AnalogExif XMP in JPEG, TIFF and DNG without re-encoding the image. Includes a personal equipment/film library and read-only colour-managed preview. MIT-licensed project code; dependency notices are separate.

**Version: 1.0.1.**

Version 1.0.1 corrects the published 1.0.0 release: native GPU rendering with CPU fallback, renderer diagnostics in About, a console-free Windows release GUI and portable archives by default. The pinned Rune revision and metadata/library formats are unchanged. Extract the Windows or Linux ZIP and run FilmMeta.exe or filmmeta; on macOS extract FilmMeta.app. No installer is required.

## Windows
From this repository's root, after installing Git, Rustup and MSVC C++ build tools:

```powershell
powershell -ExecutionPolicy Bypass -File .\run-windows.ps1
```

The script fetches only the pinned Rune checkout and builds the application. It does not modify GitHub. Optional Open With registration: `open-with.ps1`.

## Build and documentation

- [Build, usage, formats and limitations](rust/README.md)
- [Changelog](rust/CHANGELOG.md)
- [Architecture](rust/ARCHITECTURE.md)
- [Roadmap](rust/ROADMAP.md)
- [Validation](rust/VALIDATION.md)
- [Third-party notices](rust/THIRD_PARTY_NOTICES.md)
- [Release and GitHub checklist](packaging/RELEASE_CHECKLIST.md)

Native CI uses four target-specific runners and runs only on manual dispatch. Portable ZIPs are always built; native installers are opt-in via the installers input. Release artifacts include dependency notices; GitHub releases are created manually. No trusted signing certificate or notarization is configured. The Rust rewrite is independent of the legacy Python/Qt application and of the earlier Tauri prototype. Legacy history should remain in Git.
