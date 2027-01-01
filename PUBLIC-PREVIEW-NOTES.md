# QuotaHub v0.45.0 - Public Preview

This preview contains the native taskbar host and adapter with tray fallback, a per-user graphical installer, and a portable ZIP. QuotaHub is an independent, unofficial project and is not affiliated with or endorsed by OpenAI or Anthropic.

- Codex quota calls use the locally installed Codex app-server allowlist; no inference requests are made.
- Optional Claude Pro quota uses the official Claude Code `/usage` command in non-interactive mode. It makes no model request and uses no generation tokens. It requires the native Claude Code executable and a Claude.ai Pro or Max sign-in; see the README. Optional Reset Alerts can read public status feeds and publish to your own ntfy topics; see the README privacy section.
- Tested native configuration: Windows 11 x64 build 26300.9818, primary horizontal taskbar, with exact Explorer, `taskbar.dll`, and Microsoft PDB identities checked by the host. Other builds, vertical taskbars, and secondary taskbars are unsupported by this native preview; failed safety checks fall back to the notification area.
- The installer has no official Authenticode signature. Windows may show its normal publisher or SmartScreen notice; do not disable Windows protections.
- Remote update checks/downloads remain disabled. No production signing key is configured; publishing this repository does not enable remote updates.
- Security coverage is limited: a targeted review and dependency audit were performed for this release. Codex Security remains blocked before threat modeling. This is not a completed security audit.
- Includes corresponding source and notices under GPL-3.0-or-later.

This is a free preview. Bug reports, suggestions, and pull requests are welcome; I review contributions when I have time.
