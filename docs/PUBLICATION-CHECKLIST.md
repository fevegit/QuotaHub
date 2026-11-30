# Human review before publication

## Evidence available for this candidate

- Branch `prep/publication-2026`, source commit `2fe4c300682f946806e944a2ebaf98c26e7b09cb` before this documentation commit.
- The isolated native-preview candidate ran together with BatteryHub on Windows 11 Pro x64 build 26300.9818, on the primary horizontal taskbar. The paired real taskbar crop is in the BatteryHub checkout at `res/publication-taskbar-candidates.png`.
- The portable package and setup package include the native host/adapter, not only tray mode, and carry a source archive. Their prior package hashes were checked; repackage after the documentation commit so embedded source matches the final local commit.
- The Codex client restricts RPC requests to `initialize`, `account/read`, and `account/rateLimits/read`. It does not issue inference, reset, or account-change methods. See `docs/COMPATIBILITY.md`.
- Remote updates are disabled. The local signed-manifest/update and recovery implementation has dedicated tests and local test fixtures; this is not evidence that an official remote repository/key exists or that remote update checks work.
- No repository was created, no workflow was dispatched, and nothing was uploaded or published.

## Required maintainer decisions/checks

- Choose an official repository owner/name and configure the remote only after confirming ownership. No remote is configured in this checkout.
- Configure an official public update key and repository through a separate reviewed change before enabling remote updates. A local untracked `release-signing.pub` exists in the checkout; keep it out of Git, source archives, and all distribution artifacts. It is not a production release key.
- Keep Authenticode status explicit: no official signing certificate is configured. Do not tell users to disable Windows safeguards.
- The native adapter is gated to exact Windows/taskbar identities. Other Windows builds, secondary/vertical taskbars, other DPI settings, full physical drag validation, and all application-reordering scenarios remain unverified here.
- Existing dependency review dated 2026-11-29 found no known vulnerable crate and one informational chrono maintenance advisory. See `docs/DEPENDENCY-AUDIT.md`; replacement was deferred to avoid timezone/serialization regressions. Re-review before a stable release if the lockfile changes.
- `actionlint` was unavailable. Workflow action references were inspected for full-length commit pins, but workflows were not executed.
- No fresh duplicate hosted security scan is claimed by this checklist. Review changes after prior scan snapshots and use existing security artifacts without treating them as coverage of later commits.
- Confirm the official repository, maintainer contact, and donation account before adding repository topics, security contacts, a `FUNDING.yml`, or public support links. Donations remain optional; no account/link is configured.
- Verify GPL-3.0-or-later source, `THIRD_PARTY_NOTICES.md`, and source archives with every release.