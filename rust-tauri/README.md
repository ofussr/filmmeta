# FilmMeta — Rust reader prototype

FilmMeta reads metadata from film photographs. This experimental Rust and Tauri implementation is developed separately from the Python application. It is not a replacement release yet.

## Current functionality

- Read JPEG, classic TIFF and DNG metadata without changing the image file.
- Resolve 29 fields using FilmMeta XMP, AnalogExif XMP and standard EXIF/XMP fallbacks; show the source of each value.
- Keep the original 14 fields visible by default, with an option to display all fields.
- Browse multiple files, search their names, and display individual read errors.
- Switch between English and Russian, and between light and dark themes.
- Use the same reading engine from a desktop window or a JSON command-line interface.

Writing metadata, presets, recursive folder import, installer packaging and Steamworks achievements are not implemented in this prototype. The Python and C# branches remain available.

## Run a downloaded build

Download a `FilmMeta-Reader-windows-latest` or `FilmMeta-Reader-ubuntu-22.04` artifact from a successful **Rust and Tauri** GitHub Actions run. Extract the entire archive and keep the `licenses` directory with the executable.

On Windows, run `FilmMeta.exe`. Microsoft Edge WebView2 Runtime must be installed. It is not bundled.

The Linux binary requires GTK 3 and WebKitGTK 4.1. On Ubuntu 22.04, install `libgtk-3-0 libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, then run `./filmmeta`. This is a native binary with system dependencies, not an AppImage. macOS is not built or tested yet.

The CLI artifacts contain `filmmeta-cli` (`filmmeta-cli.exe` on Windows):

```sh
filmmeta-cli read photo.jpg scan.tif frame.dng
filmmeta-cli fields
filmmeta-cli --version
```

`read` prints a JSON report containing successful files and individual errors. Exit codes: `0` success, `1` one or more read failures, `2` invalid arguments. Photographs are opened for reading only.

## Build from source

Install Rust 1.100.0. On Windows, install the Visual Studio C++ Build Tools, Windows SDK, and WebView2 Runtime. On Ubuntu, install `build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf`.

From the `rust-tauri` directory:

```sh
cargo test --locked -p filmmeta-core -p filmmeta-cli
cargo run --locked -p filmmeta-cli -- read photo.jpg
cargo run --locked -p filmmeta-desktop
cargo build --locked --release -p filmmeta-desktop
node --test ui/tests/*.test.js
```

The frontend uses plain JavaScript modules and CSS. Node.js is needed only for frontend tests; no npm dependencies or frontend build step are required.

## Structure

| Directory | Purpose |
| --- | --- |
| `crates/filmmeta-core` | File validation, EXIF/XMP parsing and field resolution |
| `crates/filmmeta-cli` | Command-line JSON reports |
| `desktop/src-tauri` | Native window, file picker and Rust commands |
| `ui` | Interface, shared field catalog and keyed translations |
| `tools` | Dependency attribution packaging |

## Compatibility and limits

The compatibility suite compares values, sources and DNG detection against 28 synthetic image fixtures produced by the Python implementation. It also checks image hashes and modification times. Additional checks cover invalid headers, BigTIFF rejection, XML entity rejection and UTF-16 XMP. These fixtures do not establish compatibility with every camera or scanner.

The reader accepts files up to 2 GB. BigTIFF is rejected. XMP packets are limited to 16 MiB and parsed without DTD expansion. JPEG extended XMP is detected and reported as a warning but is not decoded yet. TIFF metadata parsing can allocate substantial memory for large files. Cancellation takes effect between files, after the current read finishes.

FilmMeta's own XMP values have priority over AnalogExif values. Ordinary image EXIF fields provide fallbacks. For DNG, digitizer EXIF is assigned according to the stored digitization method, rather than silently treated as the original film camera.

## License and distribution

FilmMeta source code is MIT licensed. The Rust reader uses `kamadak-exif` (BSD-2-Clause) and `roxmltree` (MIT or Apache-2.0); the desktop host uses Tauri (MIT or Apache-2.0). GitHub Actions checks the dependency license graph and includes dependency notices and license texts in build artifacts.

Five transitive dependencies use MPL-2.0: `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`. Their unmodified source packages and original notices are included in `third-party-source` in every archive. Their files remain MPL-2.0; FilmMeta's own files remain MIT. This follows the source availability and larger-work provisions in [MPL sections 3.1–3.3](https://www.mozilla.org/en-US/MPL/2.0/) and [Mozilla's FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/). New versions require explicit review in `deny.toml` and the packaging script.

The prototype does not use Python, pyexiv2, Exiv2, Qt or the Steamworks SDK. WebView2 is a separately installed Microsoft runtime. GTK and WebKitGTK are separately installed Linux system libraries with their own licenses. Steamworks integration and its SDK distribution requirements must be handled when that feature is added.

Do not treat this prototype or its CI checks as a completed Steam release package.
