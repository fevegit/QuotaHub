# Changelog

## 0.43.1 — Native Public Preview

- Updated SHA-256 digest formatting for the resolved sha2 0.11 dependency.
- No new functionality. Native placement remains experimental and limited to the documented Windows build and exact taskbar symbols; unsupported configurations fall back to the tray.
- Remote updates remain disabled; the installer is unsigned and this preview is not a security audit.

## 0.43.0 — Native Public Preview

- Added guarded native taskbar placement, safe tray fallback, and an isolated per-user package flow.
- Hardened offline package staging and activation recovery; retained authenticated update checks in source.
- Remote update access remains disabled until an official repository and public key are configured.
- This candidate is limited to the documented Windows build and exact taskbar symbols; it is not a general Windows compatibility release.

Earlier development notes are preserved in the repository history.
