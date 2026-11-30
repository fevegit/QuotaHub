# Building and packaging

From this directory, install the Rust MSVC toolchain pinned by `rust-toolchain.toml` and run:

```powershell
cargo test --locked
cargo build --release --locked
```

Native-preview packaging additionally requires Visual Studio 2022 C++ Build Tools and the exact Microsoft public PDB described in `packaging/NATIVE-README.txt`. The matching PDB is a local build input and is not redistributed. `Build-QuotaHub-Package.ps1` packages a native preview to a new output directory; do not overwrite an existing artifact directory. The portable ZIP and graphical setup package both contain the native host/adapter when the required verified files are provisioned; the launcher falls back to tray mode if native validation fails.

The package includes the source corresponding to the packaged commit. Remote updates are compile-time disabled until the official repository and public key are configured. Never place private or temporary signing keys in the repository or release payload. Authenticode signing is not configured.

ative-preview-26300.9818 with matching 	askbar.dll, Visual Studio C++ Build Tools, Rust 1.99.0, a verified Microsoft public PDB, and ISCC_PATH. It uploads portable/installer artifacts for review and does not create releases. Keep untrusted pull requests on hosted CI runners.

The GitHub Actions native-preview workflow is manual-only, runs on the repository's default branch, and requires a dedicated Windows runner labeled `native-preview-26300.9818` with matching `taskbar.dll`, Visual Studio C++ Build Tools, Rust 1.99.0, a verified Microsoft public PDB, and `ISCC_PATH`. It uploads portable and installer artifacts for review and does not create releases. Keep untrusted pull requests on hosted CI runners.
