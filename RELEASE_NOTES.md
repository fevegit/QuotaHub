# QuotaHub v0.44.0 - native preview

This review candidate adds an optional Claude Pro quota source next to Codex. Choose **View Codex** or **View Claude** in the context menu; the choice is saved. Codex behavior is unchanged.

Claude usage is read through the official Claude Code binary's local `/usage` command in non-interactive mode. That command makes no model request, reports zero tokens and zero cost, and saves no session. QuotaHub does not read, copy or store credentials and does not call Anthropic's servers itself. Claude is refreshed every 5 minutes, with backoff after errors and rate limits. Per-model limits are not shown in this release.

The native host is gated to exact Windows/Explorer/taskbar/symbol identities and was tested with BatteryHub on Windows 11 x64 build 26300.9818, primary horizontal taskbar. See `docs/COMPATIBILITY.md` for limitations.

The setup and portable packages are unsigned with Authenticode. Official remote updates remain disabled until an official repository and public key are configured. Verify SHA-256 and read the security/dependency notes before use. Setup for Claude is described in the README.
