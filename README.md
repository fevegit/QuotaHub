<p align="center"><img src="res/quotahub.png" width="96" alt="QuotaHub icon"></p>

<h1 align="center">QuotaHub</h1>

<p align="center"><strong>Your AI limits. At a glance.</strong><br>A free, open-source Codex quota monitor for Windows.</p>

<p align="center"><a href="README.es.md">Español</a> · GPL-3.0-or-later</p>

<p align="center"><img src="res/publication-taskbar-candidates.png" width="520" alt="Real Windows 11 taskbar capture with BatteryHub and QuotaHub running together"></p>

## About this project

I use OpenAI Codex regularly and wanted a simple way to see remaining usage limits without opening another window. Inspired by BatteryHub, I adapted parts of its rendering and native taskbar integration for a lightweight quota monitor. QuotaHub was developed with the assistance of OpenAI Codex.

QuotaHub is an independent community project. It is not an official OpenAI product and is not affiliated with or endorsed by OpenAI. BatteryHub and QuotaHub are separate applications with no required dependency between them. Its companion project is [BatteryHub](https://github.com/fevegit/BatteryHub).

## Download

The v0.43.0 native-preview installer and portable ZIP are prepared for review. The approved project address is [fevegit/QuotaHub](https://github.com/fevegit/QuotaHub); the repository has not been created, so no public release or download URL exists yet. The packages include the native host/adapter and tray fallback; they are not tray-only packages. The first release is planned as Public Preview after review.

The per-user installer does not require administrator rights. The installer and portable executable do not have an official Authenticode signature. Windows may show its normal publisher or SmartScreen notice; do not disable Windows protections.

## Features

- Read-only Codex quota queries via the locally installed Codex app-server; no inference requests are made.
- Current 5-hour and weekly limits, remaining/used percentages, reset times, history, charts, and optional low-quota notifications.
- Grouped layout presents both counters together; Individual allows each counter its own saved anchor. Layout and taskbar position are independent preferences.
- Native central and lateral taskbar anchors on the exact supported configuration, with tray fallback when safety checks fail.
- Local settings/history, separate from BatteryHub. No telemetry.

## Requirements and compatibility

Requires Windows 11 x64 and a signed-in Codex Desktop or CLI installation. The native preview was validated only on Windows 11 Pro x64 build 26300.9818, on the primary horizontal taskbar, with the exact Explorer, `taskbar.dll`, and Microsoft PDB identities checked by its host. Vertical and secondary taskbars and other Windows builds are unsupported by this preview. See [compatibility details](docs/COMPATIBILITY.md).

A real candidate capture shows QuotaHub running beside BatteryHub. It documents one machine and taskbar layout, not a universal compatibility guarantee.

## Privacy

QuotaHub launches the locally installed Codex app-server over standard input/output and requests only initialization, account information, and rate-limit data. Its request allowlist excludes inference, reset, and account-change methods. The Codex installation may contact OpenAI services to retrieve the user's account data; QuotaHub does not claim offline operation. Local preferences and history are kept separately under `%LOCALAPPDATA%\QuotaHub`.

## Resource usage

In a 30-second idle sample on 30 November 2026, while BatteryHub was also running on Windows 11 Pro x64 build 26300, QuotaHub's app and native host had a combined **29.13 MB working set**. No CPU delta was reported at `Get-Process` resolution in that interval. This is a single short sample, not a benchmark or guarantee; it did not measure disk writes and excludes Explorer and other applications.
## Updates and security

Remote update access is disabled until an official repository and public signing key are configured. The updater verifies signed local manifests and package SHA-256 and supports transactional activation/recovery, but no production remote release key or repository is configured. See [SECURITY.md](SECURITY.md), [dependency review](docs/DEPENDENCY-AUDIT.md), and the [targeted security review](packaging/SECURITY-REVIEW.md).

## Free & Open Source

QuotaHub is free and open source under GPL-3.0-or-later. There are no paid features, subscriptions, advertisements, or required donations. Donations may be offered voluntarily in the future; there is no verified account or donation link yet.

## Community & Contributions

This is a personal project maintained in spare time, with AI-assisted development. Time is limited, so immediate replies or fixes cannot be guaranteed. Bug reports, suggestions, and pull requests are welcome. I review contributions when I have time, before merging. Use the [QuotaHub issue templates](https://github.com/fevegit/QuotaHub/issues/new/choose) once the approved repository is available. See [CONTRIBUTING.md](CONTRIBUTING.md). Do not include credentials, quota logs, private account information, or personal paths in public reports.

## Credits and license

QuotaHub reuses and adapts BatteryHub native rendering and taskbar components by ferloom and contributors, building on the original C++ BatteryHub by krisgfx9 and contributors. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [LICENSE](LICENSE). OpenAI Codex assisted development; suggestions were reviewed and adapted.