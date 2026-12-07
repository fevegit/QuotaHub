QuotaHub 0.44.0 - Windows x64 packaging preview

Extract the entire portable ZIP to a writable folder and double-click QuotaHub.exe,
or run the optional setup program. No Rust, compiler or manual PowerShell needed.
Requires Windows 11 x64 and an existing signed-in Codex Desktop or CLI for Codex.
Claude is optional: see README.md, "Claude setup".
The launcher uses Windows' built-in PowerShell to discover the registered Codex
package. Restricted systems may need the native PATH/local discovery fallback.

This distribution uses notification-area icons only. The experimental native
widget is not included. It is still available in the separate developer preview.
If the icons are hidden, use Windows notification-area settings.
Do not run the development and installed editions simultaneously; they share
local preferences, history and the single-instance mutex. Exit QuotaHub before
upgrading, moving the portable directory or uninstalling. Startup is opt-in;
Windows script policy may prevent changes from the settings screen.
The uninstaller preserves settings and history in LOCALAPPDATA\QuotaHub.
No automatic updater, signing, or broad Windows compatibility verification yet.

GPL-3.0-or-later. See LICENSE, README.md and QuotaHub-source.zip for corresponding
source, build instructions and attribution to BatteryHub by ferloom and contributors.
Not an official OpenAI product. No separate backend or prompt generation.

Offline maintainer preview: Prepare-QuotaHub-Update.ps1 verifies or stages a
newer same-channel portable ZIP with an independently trusted SHA-256. It does
not launch, replace, update shortcuts or download anything. No automatic updates.
