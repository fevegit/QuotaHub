# Third-party notices

QuotaHub is distributed under GPL-3.0-or-later. Keep this notice and the root
`LICENSE` with source and binary redistributions.

## BatteryHub

QuotaHub incorporates and adapts BatteryHub Personal-XAML code by ferloom and
contributors, itself derived from Wireless Device Battery Monitor by krisgfx9
and contributors. In particular, `src/gui.rs` and `src/cardfx.rs` retain
BatteryHub drawing and card primitives; `src/win_icons.rs`, `src/win_menu.rs`,
`src/win_card.rs`, the compatibility layers, and the experimental XAML host
contain derived or adapted work. Relevant source attribution is recorded in
file headers and `README.md`. Upstream project:
<https://github.com/ferloom/Wireless-Device-Battery-Monitor>.

BatteryHub source and its derivatives remain under GPL-3.0-or-later. QuotaHub
does not include the original BatteryHub installer, updater, device drivers, or
device-specific data. Do not remove upstream copyright notices when editing or
redistributing derived files.

## Rust dependencies

Exact versions are recorded in `Cargo.lock`. The crate list and license texts that apply to the Windows binaries are in `docs/THIRD-PARTY-LICENSES.txt`.

## Provider names and marks

The Codex/OpenAI and Claude/Anthropic names and logos (`res/reset-openai*`, `res/reset-claude*`) are trademarks of their owners, used only to identify each provider. They are not covered by the GPL license of this project and no endorsement is implied. See `res/RESET-LOGOS.md`.

## Windows SDK and system components

The application uses Windows APIs through the `windows` crate and links Windows
system libraries for its optional native XAML bridge. These components remain
subject to their own Microsoft terms and are not relicensed by QuotaHub.
