# Build and package

## Requirements

- Windows x64, Rust 1.85 or newer with the MSVC target, and Visual Studio C++
  Build Tools for native bridge builds.
- PowerShell 7 or Windows PowerShell for maintainer packaging scripts.
- Inno Setup only when producing the optional graphical installer.

## Tests and portable package

From the repository root:

```powershell
cargo test --locked
./Build-QuotaHub-Package.ps1 -OutputDirectory ./dist/0.42.0
./tests/Test-UpdatePreparation.ps1 -Package ./dist/0.42.0/QuotaHub-0.42.0-windows-x64-portable.zip -Channel tray
```

The package script builds the GUI launcher and tray application, creates a
portable ZIP, includes source and GPL license, and writes SHA-256 sums. To build
an installer, pass a trusted local `ISCC.exe` path using `-InnoCompiler`.
Native-preview packaging is separate, requires the exact matching local PDB,
and must never redistribute that PDB.

Review `SHA256SUMS.txt`, the package contents, and `package.json` before a
release. The updater is offline; no release URL or signing key is configured.
