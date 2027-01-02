<p align="center"><img src="res/quotahub.png" width="88" alt="QuotaHub icon"></p>

<h1 align="center">QuotaHub</h1>

<p align="center">Codex and Claude usage limits in your Windows taskbar.<br>Native, free and open source.</p>

<p align="center"><a href="README.es.md">Español</a> · <a href="https://github.com/fevegit/QuotaHub/releases">Download</a> · GPL-3.0-or-later</p>

<p align="center"><img src="docs/media/widget.png" width="232" alt="QuotaHub widget in the Windows taskbar showing 75 percent for Codex and 31 percent for Claude"></p>

## What it does

- **Taskbar widget.** Remaining or used percentage for each provider: 5-hour, weekly, lowest of both, or both. Horizontal, vertical or individually placed.
- **Hover card.** Both providers with reset countdowns, seven-day history, banked resets and reset status.
- **Dashboard.** Overview, history, statistics and CSV export.
- **Reset Alerts.** Tells you about extraordinary quota resets, and keeps *announced*, *applied publicly* and *applied in your account* apart.
- **Notifications.** Persistent Windows notifications, separate sounds per provider, independent Windows/mobile routing by event type, persistent per-channel deduplication, and optional phone alerts through ntfy.

<p align="center">
  <img src="docs/media/dashboard.png" width="620" alt="Dashboard with one card per provider and weekly history">
  <img src="docs/media/hover.png" width="240" alt="Hover card with both providers">
</p>

<p align="center"><sub>Current native QuotaHub surfaces captured in isolated preview mode with deterministic sample data; no personal account information is shown.</sub></p>

## Install

1. Download the installer or the portable ZIP from [Releases](https://github.com/fevegit/QuotaHub/releases) and check it against `SHA256SUMS.txt`.
2. Run the installer (per user, no administrator rights), or extract the ZIP to a writable folder and open `QuotaHub.exe`.

The binaries are not code-signed, so Windows SmartScreen may warn you. Do not turn off Windows protections.

### Requirements

- Windows 11 x64.
- **Codex:** Codex Desktop or CLI, signed in.
- **Claude (optional):** the native Claude Code executable, signed in with a Pro or Max plan (`claude login`). Set `QUOTAHUB_CLAUDE_EXE` if it is not in `%USERPROFILE%\.local\bin`.

### Taskbar widget compatibility

The widget inside the taskbar is experimental. It attaches only to the exact build it was verified on (Windows 11 build **26300.9818**, primary horizontal taskbar), checking Explorer, `taskbar.dll` and the matching Microsoft symbol file. On first use it offers to download that symbol file from Microsoft. Everywhere else QuotaHub uses notification-area icons, and every other feature works the same. Details in [Compatibility](docs/COMPATIBILITY.md).

## Settings

<img src="docs/media/settings-widget.png" width="620" alt="Widget settings with a live preview">

Right-click the widget for **Dashboard**, **Refresh quotas**, **Reset Alerts**, **Settings** and **Exit**. Settings pages: General, Providers, Widget, Hover, Notifications, Reset Alerts, Appearance, Advanced and About. The interface is available in English and Spanish.

## Reset Alerts

| State | Meaning | Source |
|---|---|---|
| **Announced** | A reset has been announced. | Public feeds or your relay |
| **Applied publicly** | A source reports that it has been applied. | Public feeds or your relay |
| **Applied in your account** | Your own quota readings show it. | Local comparison, no extra queries |

Account detection is deliberately strict. It requires a large recovery (to 90 % or more, up by at least 35 points) well before the scheduled renewal, plus unchanged banked resets or a matching announcement. Scheduled renewals, redeemed reset credits, account changes and stale or failed readings are not reported as extraordinary resets. When the evidence is not enough, nothing is claimed. The time shown is when QuotaHub **detected** the change; the time it was applied is unknown.

QuotaHub never redeems a reset credit. Banked resets are shown for Codex when Codex reports them; Claude credit data is unavailable because the provider does not expose a reliable source.

### Notifications and phone alerts

Enable them under **Settings → Reset Alerts**. Windows notifications stay until dismissed, subject to your Focus and notification settings.

For phone alerts you need your own ntfy topics. Treat ntfy.sh topic names as private: anyone who knows one can read and publish messages. ntfy shows the provider icon beside the notification content; Android controls the primary notification icon. The optional [relay](reset-service/README.md) runs on a Linux host and delivers public announcements even when your PC is off. Resets detected in your account can only be sent while QuotaHub is running.

## Performance

Final 90-second idle check on one Windows 11 PC, app and native host together, with the XAML host running and no hover open.

| Working set | Private memory | CPU | GPU |
|---|---|---|---|
| 30.85 MiB | 8.10 MiB | < 0.01 % | 0 % observed |

Compared with the previously approved 29.03 MiB working set and 6.50 MiB private memory, this short check was 1.82 MiB and 1.60 MiB higher respectively. CPU and 3D GPU activity remained below the measurement threshold. Windows can trim working-set pages; results vary by machine and session. No extra Windows service is installed.

## Privacy

- Quota data comes from the tools already on your PC: the Codex app-server (account and rate-limit methods only) and Claude Code's `/usage` command. No inference requests, no tokens spent, no credentials read or stored by QuotaHub.
- Settings and seven days of history stay in `%LOCALAPPDATA%\QuotaHub`. There is no telemetry.
- Network access by QuotaHub itself: status feeds and ntfy.sh, only if you enable them, and the Microsoft symbol server if you accept the download.
- If you configure phone alerts, a reset detected in your account sends the provider, the before and after percentages and the detection time to your ntfy topic.

## Build

QuotaHub is native Rust with Win32 UI and an optional C++/XAML taskbar host; it has no Electron or WebView dependency. See [Building](docs/BUILDING.md) and [Architecture](docs/ARCHITECTURE.md). Bug reports and pull requests are welcome; see [Contributing](CONTRIBUTING.md) and [Security](SECURITY.md).

## Credits and license

[GPL-3.0-or-later](LICENSE). QuotaHub adapts native rendering and taskbar code from [BatteryHub](https://github.com/fevegit/BatteryHub) by ferloom and contributors, based on the original work by krisgfx9. See [Third-party notices](THIRD_PARTY_NOTICES.md). Developed with AI assistance.

QuotaHub is an independent project, not affiliated with or endorsed by OpenAI or Anthropic. Codex, Claude and their logos are trademarks of their owners.
