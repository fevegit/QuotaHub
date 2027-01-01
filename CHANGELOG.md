# Changelog

## 0.45.0 — Multi-provider preview

Added
- Codex and Claude together: provider cards in the dashboard, one widget and one hover card for both.
- Widget modes per provider (5-hour, weekly, lowest, both) and horizontal, vertical and individual layouts.
- Settings with side navigation and live previews drawn by the production renderers.
- Reset detection from your own quota readings, separate from public announcements, with Windows and ntfy notifications.
- Banked resets for Codex (read only).
- Relay: community lead sources and a clearer message format.

Changed
- New visual design with shared Windows theme colours; simpler context menu.
- Hover: tighter layout and seven-day area charts.

Fixed
- Account resets no longer appear in Windows as a "New announcement".
- Blurry provider marks, including the square plate around the Claude mark.
- Quota selectors in history and statistics no longer show provider logos.
- Phone alert titles are sent as ASCII.
- Yanked `serde` and `pin-project-lite` versions updated.

### Included from earlier unreleased work

- Claude: accept Claude Code accounts that report `authMethod` `oauth_token` (for example from `claude setup-token`). With a subscription plan they are treated like a Claude.ai sign-in. Without a plan (`subscriptionType` null) they are accepted provisionally, only with `apiProvider` `firstParty`, and count as connected only once `/usage` returns real quota rows; their local history is kept apart. API keys and any other `apiProvider` (Bedrock, Vertex, Foundry, gateways) are still rejected.
- Claude: fixed a hang where a background process started by Claude Code (for example its updater) kept the output pipe open after `claude` exited. The read waited forever while holding the probe lock, so the widget stayed at "Not connected" and Refresh did nothing. The read now stops 3 seconds after the process exits and the probe is always released.
- Claude: both `claude auth status` and `claude -p "/usage"` now run through one bounded runner. On timeout the whole process tree is ended through a Windows job object (no leftover `claude` helpers), and the output reader is cancelled instead of left blocked, so no thread or process accumulates. After a normal exit a descendant that still holds the pipe is not killed; only the read is cancelled. The read is cancelled repeatedly after a stop flag is raised, so a cancel that lands before the reader enters its read cannot leave it blocked, and if the job object cannot be used the timeout falls back to `taskkill /T`.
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
