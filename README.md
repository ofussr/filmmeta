# FilmMeta

<p align="center"><img src="rust-tauri/desktop/rune/assets/filmmeta.svg" width="128" alt="FilmMeta"></p>

Local metadata editor for film photography. Read and write FilmMeta and compatible AnalogExif XMP in JPEG, TIFF and DNG without re-encoding the image. Includes a personal equipment/film library and read-only colour-managed preview. MIT-licensed project code; dependency notices are separate.

**Version: 1.0.0.**

The project owner successfully built and ran the RC.2 desktop application on native Windows x64, including the corrected application title and icon. This release uses the same application source and pinned dependencies; final native installer builds are to be generated and tested via Actions.

## Windows
From this repository's root, after installing Git, Rustup and MSVC C++ build tools:

```powershell
powershell -ExecutionPolicy Bypass -File .\run-windows.ps1
```

The script fetches only the pinned Rune checkout and builds the application. It does not modify GitHub. Optional Open With registration: `open-with.ps1`.

## Build and documentation

- [Build, usage, formats and limitations](rust-tauri/README.md)
- [Changelog](rust-tauri/CHANGELOG.md)
- [Architecture](rust-tauri/ARCHITECTURE.md)
- [Roadmap](rust-tauri/ROADMAP.md)
- [Validation](rust-tauri/VALIDATION.md)
- [Third-party notices](rust-tauri/THIRD_PARTY_NOTICES.md)
- [Release and GitHub checklist](packaging/RELEASE_CHECKLIST.md)

Native CI uses four target-specific runners and runs only on manual dispatch. Release artifacts include dependency notices; GitHub releases are created manually. No trusted signing certificate or notarization is configured. The Rust rewrite is independent of the legacy Python/Qt application and of the earlier Tauri prototype. Legacy history should remain in Git.
