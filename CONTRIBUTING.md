# Contributing

Thanks for helping improve QuotaHub. Keep changes focused and preserve its
read-only access to Codex quota data: the app must not submit prompts or other
inference requests.

## Before opening a pull request

- Search existing issues and describe the user-visible problem or change.
- Keep BatteryHub-derived files under GPL-3.0-or-later and retain their notices.
- Do not add telemetry, credentials, external services, or automatic remote
  updates without an explicit design review.
- Run `cargo test --locked` and
  `pwsh -NoProfile -File tests/Test-UpdatePreparation.ps1 -Package <fresh-portable-zip> -Channel tray`.
- For native XAML changes, run the native protocol and host tests and record the
  exact Windows build, `taskbar.dll` hash, matching PDB identity, and tests.
- Describe any checks that require Windows UI, Explorer, or Codex access and
  state clearly when they were not run.

Do not include account data, logs, access tokens, PDBs, generated binaries, or
personal configuration in a change. Never weaken archive, symbol, process, or
Explorer identity checks to make a build pass.

## Review

Pull requests need a maintainer review of behavior, privacy, security, licensing,
and the generated release artifacts. A green CI run does not validate the
native Explorer integration on other Windows builds.
