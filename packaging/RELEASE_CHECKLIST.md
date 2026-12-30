# FilmMeta 1.0.1 publication checklist

This archive is an overlay laid out at the existing FilmMeta Git repository root: `rust/`, `.github/workflows/build-desktop-packages.yml`, `packaging/`, PowerShell scripts, root README and LICENSE. It is NOT nested inside an extra filmmeta-local directory.

1. Create/choose a release branch in your existing repository. Retain Git history. Replace the obsolete workspace with the supplied `rust/` directory; do not keep the old build workflow or the legacy Python-only test workflow.
2. Review `git diff` and `git status`. Never add .local-rune, target, dist, private scans, settings or library data. The supplied source distribution contains generated synthetic photo fixtures only.
3. Upload/push manually. In GitHub Actions, choose Build desktop packages > Run workflow. It runs only on manual dispatch, not on push or pull requests. There is no publishing token or automatic release step. Leave installers unchecked to create only portable ZIPs; select it only when native installers are wanted. Watch all four jobs and download the release artifacts only after tests are green. GitHub wraps each upload in an outer *-artifacts.zip; extract that wrapper and publish the inner FilmMeta-1.0.1-<target>.zip, not the wrapper. The inner portable archives preserve executable permissions and the macOS app bundle.
4. Verify Windows Explorer/taskbar icon and real file-open handoff; Linux launcher and panel; Finder/Dock and opening documents on both Mac architectures. Check keyboard operation, actual scanner TIFFs and ICC v4 monitor handling. Confirm upgrading from a previous installed version preserves actual user data; optional installer CI does a same-version reinstall/replacement test, not an older-version upgrade.
5. Review all four target inventories in evidence/. The packaging script repeats the policy and notice checks and copies verbatim crate/asset/Rust library notices. Review upstream source-embedded attributions and system dependencies before public distribution; no GPL/LGPL/MPL terms in the recorded active Cargo graphs is not a lawyer's compliance guarantee.
6. Do not publish unsigned/notarization-unverified packages as signed software. For public distribution, decide whether to sign Windows executables/installers and notarize macOS, or clearly label unsigned builds and explain platform warnings. No signing key is included.
7. Once the 1.0.1 native jobs and portable smoke checks (plus installer checks if selected) pass, create the tag and GitHub release manually, attach the matching 1.0.1 packages and notices, and publish. Do not rename RC binaries to 1.0.1.

## Local commands
From the repository root run the supplied run-windows.ps1 on Windows; for any target after native build:
```sh
python packaging/package.py --target x86_64-unknown-linux-gnu --toolchain 1.101.0-x86_64-unknown-linux-gnu
```
For a local DEB upgrade test, first add --installers to the package command, then use:
```sh
unshare -Ur python packaging/test-linux.py dist/FilmMeta-1.0.1-amd64.deb --previous /path/to/previous.deb
```
This uses an isolated package database. The Windows/macOS smoke scripts are designed for disposable native CI runners, not a user's existing installation.
