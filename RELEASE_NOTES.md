# QuotaHub v0.43.1 — native preview

This review candidate includes the native Windows taskbar host/adapter and tray fallback, local Codex account/rate-limit reads, and the authenticated local update/rollback path. Quota requests are read-only and do not initiate inference requests.

The native host is gated to exact Windows/Explorer/taskbar/symbol identities and was tested with BatteryHub on Windows 11 x64 build 26300.9818, primary horizontal taskbar. See `docs/COMPATIBILITY.md` for limitations.

The setup and portable packages are unsigned with Authenticode. Official remote updates remain disabled until an official repository and public key are configured. Verify SHA-256 and read the security/dependency notes before use.