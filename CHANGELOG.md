# Changelog

## Unreleased

- Claude: accept Claude Code accounts that report `authMethod` `oauth_token` (for example from `claude setup-token`) when they also report a subscription plan. API keys, tokens without a plan, and any `apiProvider` other than `firstParty` (Bedrock, Vertex, Foundry, gateways) are still rejected.
- Claude: failed account checks are now cached for 10 seconds instead of 5 minutes, so signing in or fixing the setup takes effect on the next refresh. Successful checks are still cached for 5 minutes.
- Added regression tests for both changes.

## 0.44.0 — Native Public Preview with Claude

- Added an optional Claude Pro quota source: 5-hour and weekly limits and reset times, read through the official Claude Code `/usage` command in non-interactive mode. No model requests and no generation tokens.
- Added **View Codex** and **View Claude** to the context menu; the selection is saved and each provider keeps its own cached data.
- Claude refreshes every 5 minutes. Switching providers or choosing Refresh reads immediately. Errors and rate limits back off up to 30 minutes.
- Claude reset times use the time zone printed by Claude Code, including daylight-saving changes.
- Last valid Claude values stay visible and are marked stale when outdated.
- Manage usage opens the usage page of the selected provider.
- Per-model limits are not included yet. Codex behavior and layout are unchanged.
- Added the `chrono-tz` dependency for time-zone conversion.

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
