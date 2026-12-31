<p align="center"><img src="res/quotahub.png" width="96" alt="QuotaHub icon"></p>

<h1 align="center">QuotaHub</h1>

<p align="center"><strong>Your AI limits. At a glance.</strong><br>A free, open-source Codex and Claude quota monitor for Windows.</p>

<p align="center"><a href="README.es.md">Español</a> · GPL-3.0-or-later</p>

<p align="center"><img src="res/publication-taskbar-candidates.png" width="520" alt="Real Windows 11 taskbar capture with BatteryHub and QuotaHub running together"></p>

## About this project

I use OpenAI Codex and Claude Code regularly and wanted a simple way to see remaining usage limits without opening another window. Inspired by BatteryHub, I adapted parts of its rendering and native taskbar integration for a lightweight quota monitor. QuotaHub was developed with the assistance of OpenAI Codex.

QuotaHub is an independent community project. It is not an official OpenAI or Anthropic product and is not affiliated with or endorsed by OpenAI or Anthropic. Claude is a trademark of Anthropic, PBC. BatteryHub and QuotaHub are separate applications with no required dependency between them. Its companion project is [BatteryHub](https://github.com/fevegit/BatteryHub).

## Download

The v0.44.0 Native Public Preview installer and portable ZIP are available on the [GitHub release page](https://github.com/fevegit/QuotaHub/releases/tag/v0.44.0). Both packages include the native host/adapter and tray fallback; they are not tray-only packages.

The per-user installer does not require administrator rights. The installer and portable executable do not have an official Authenticode signature. Windows may show its normal publisher or SmartScreen notice; do not disable Windows protections.

## Features

- Read-only Codex quota queries via the locally installed Codex app-server; no inference requests are made.
- Optional Claude Pro quota (5-hour and weekly limits, remaining/used percentages, reset times) through Claude Code's official `/usage` command; no model requests and no generation tokens. See [Claude setup](#claude-setup).
- Choose **View Codex** or **View Claude** in the context menu. The choice is saved, and each provider keeps its own history.
- Current 5-hour and weekly limits, remaining/used percentages, reset times, history, charts, and optional low-quota notifications.
- Grouped layout presents both counters together; Individual allows each counter its own saved anchor. Layout and taskbar position are independent preferences.
- Native central and lateral taskbar anchors on the exact supported configuration, with tray fallback when safety checks fail.
- Local settings/history, separate from BatteryHub. No telemetry.

## Requirements and compatibility

Requires Windows 11 x64 and, for Codex, a signed-in Codex Desktop or CLI installation. For Claude, see [Claude setup](#claude-setup). The native preview was validated only on Windows 11 Pro x64 build 26300.9818, on the primary horizontal taskbar, with the exact Explorer, `taskbar.dll`, and Microsoft PDB identities checked by its host. Vertical and secondary taskbars and other Windows builds are unsupported by this preview. See [compatibility details](docs/COMPATIBILITY.md).

A real candidate capture shows QuotaHub running beside BatteryHub. It documents one machine and taskbar layout, not a universal compatibility guarantee.

## Claude setup

QuotaHub reads Claude usage only through the official Claude Code binary on your machine.

Requirements:

- The official native Claude Code executable, usually `%USERPROFILE%\.local\bin\claude.exe`. To use another location, set `QUOTAHUB_CLAUDE_EXE` to its full path. QuotaHub does not run npm `.cmd` wrappers.
- Signed in with a Claude.ai Pro or Max subscription: run `claude login` in a terminal. A token from `claude setup-token` also works (QuotaHub confirms it by reading real quota rows). API keys and non-Anthropic providers (Bedrock, Vertex, Foundry, gateways) are not used.

Steps:

1. Sign in to Claude Code as above.
2. Open the QuotaHub context menu and choose **View Claude**. The first read happens immediately.

How it works: each Claude read runs `claude -p "/usage"`, Claude Code's own local `/usage` command in non-interactive mode, with hooks, Remote Control and MCP servers disabled for that process. This makes no model request, reports zero tokens and zero cost, and saves no session. QuotaHub does not read, copy or store credentials and never calls Anthropic's servers itself. It keeps only your plan and a SHA-256 hash of your account identity (email, organization and plan).

Refresh: Claude is read every 5 minutes (Codex keeps the refresh interval you set). Switching to Claude or choosing Refresh reads at once. After errors or rate limits, retries back off up to 30 minutes. Values are kept while they are current; when they are older than the refresh window, they remain visible and are marked as stale.

Limits: per-model limits are not shown yet. Reset times use the time zone Claude Code prints, for example Europe/Madrid, including daylight-saving changes.

## Privacy

QuotaHub launches the locally installed Codex app-server over standard input/output and requests only initialization, account information, and rate-limit data. Its request allowlist excludes inference, reset, and account-change methods. The Codex installation may contact OpenAI services to retrieve the user's account data; QuotaHub does not claim offline operation. Local preferences and history are kept separately under `%LOCALAPPDATA%\QuotaHub`. The Claude source follows [Claude setup](#claude-setup).

## Resource usage

In a 30-second idle sample on 30 November 2026, while BatteryHub was also running on Windows 11 Pro x64 build 26300, QuotaHub's app and native host had a combined **29.13 MB working set**. No CPU delta was reported at `Get-Process` resolution in that interval. This is a single short sample, not a benchmark or guarantee; it did not measure disk writes and excludes Explorer and other applications.

## Updates and security

Remote update access remains disabled until a production signing key is configured; creating this repository does not enable it. The updater verifies signed local manifests and package SHA-256 and supports transactional activation/recovery. See [SECURITY.md](SECURITY.md), [dependency review](docs/DEPENDENCY-AUDIT.md), and the [targeted security review](packaging/SECURITY-REVIEW.md). The Codex Security run is blocked before threat modeling, so this is not a completed audit.

## Free & Open Source

QuotaHub is free and open source under GPL-3.0-or-later. There are no paid features, subscriptions, advertisements, or required donations. Donations may be offered voluntarily in the future; there is no verified account or donation link yet.

## Community & Contributions

This is a personal project maintained in spare time, with AI-assisted development. Time is limited, so immediate replies or fixes cannot be guaranteed. Bug reports, suggestions, and pull requests are welcome. I review contributions when I have time, before merging. Use the [QuotaHub issue templates](https://github.com/fevegit/QuotaHub/issues/new/choose). See [CONTRIBUTING.md](CONTRIBUTING.md). Do not include credentials, quota logs, private account information, or personal paths in public reports.

## Credits and license

QuotaHub reuses and adapts BatteryHub native rendering and taskbar components by ferloom and contributors, building on the original C++ BatteryHub by krisgfx9 and contributors. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [LICENSE](LICENSE). OpenAI Codex assisted development; suggestions were reviewed and adapted.

Reset Alerts setup and limitations are documented in [docs/RESET-ALERTS.md](docs/RESET-ALERTS.md).
