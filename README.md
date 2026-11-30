# QuotaHub 0.43.0 — Windows quota monitor

QuotaHub displays the real 5-hour and weekly Codex usage limits in the Windows taskbar. It is a small, read-only companion for people who use Codex regularly. QuotaHub is independent software and is not an official OpenAI product.

> This is a local publication candidate. No public release or official update-signing key is configured. Remote update access is disabled.

## Features

- Read-only quota queries through the local Codex installation; no inference requests are made.
- Remaining or used quota display, history, charts, reset times and optional notifications.
- Native Windows taskbar preview with tray fallback when the verified integration is unavailable.
- Grouped and Individual layouts with saved positions, subject to the supported native taskbar layout.
- Local preferences and history, separate from BatteryHub.

## Installation

The portable package can be extracted to a writable user folder and started with `QuotaHub.exe`. The graphical setup, when supplied, installs per-user and requires no administrator rights. Exit QuotaHub before moving or replacing a portable directory. Settings and history are stored under `%LOCALAPPDATA%\QuotaHub` and are preserved by uninstall.

The native XAML preview is experimental and targets only the verified Windows 11 build and exact taskbar symbol identities documented in `packaging/NATIVE-README.txt`. The matching Microsoft PDB is not redistributed. If native checks fail, QuotaHub stays in tray mode. Secondary and vertical taskbars and arbitrary Windows builds are unsupported.

Requires Windows 11 x64 and an existing signed-in Codex Desktop or CLI installation. The launcher discovers Codex locally; no separate backend is used.

## Build and test

Install Rust 1.85 or newer and the Windows MSVC build tools. From this directory, run `cargo test --locked` and `cargo build --release --locked`. Native preview packaging needs the documented matching local PDB and the native build tools. `Build-QuotaHub-Package.ps1` writes only to a new output directory. See `CONTRIBUTING.md` for review expectations.

## Security and updates

Remote updates are disabled until the official repository and release public key are configured. The updater rejects packages without an authenticated signature and verified SHA-256 manifest. See `SECURITY.md` to report vulnerabilities and `docs/DEPENDENCY-AUDIT.md` for dependency review and residual risks.

## Credits and license

QuotaHub is distributed under GPL-3.0-or-later. It reuses and adapts the BatteryHub native icon renderer and experimental taskbar integration by ferloom and contributors, building on the original BatteryHub work by krisgfx9 and contributors. See `THIRD_PARTY_NOTICES.md` and `LICENSE`. QuotaHub and BatteryHub remain independent applications.

All features are free; donations are optional and never required. A support link will be added only after an official account is verified. Community contributions are welcome and are reviewed for quality, security, performance and compatibility before acceptance.
