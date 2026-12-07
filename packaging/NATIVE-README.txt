QuotaHub 0.44.0 - Experimental native portable package (Windows x64)

This is NOT a general Windows compatibility release. It includes the native
adapter and supervisor but not the Windows symbol file. Without the exact local
Taskbar.pdb, it starts in the notification area. No Rust or Visual Studio is
needed at runtime. Codex must be signed in for Codex. Claude is optional: it
needs the official Claude Code executable and a Claude.ai Pro or Max sign-in
(see README.md, "Claude setup").

Supported candidate: Windows build 26300.9818 and the exact taskbar.dll/PDB
identities checked by the launcher and native host. No unsupported build is
intentionally attached. Double-click QuotaHub.exe; if the matching symbol is
missing on a compatible taskbar, the launcher offers a one-time download from
the Microsoft public symbol server. No means tray mode, and a failed download
also falls back to the tray. The file is pinned by GUID/age, length and SHA-256;
it is not bundled or redistributed. Retry explicitly with QuotaHub.exe
--download-symbols. The download uses system PowerShell and curl.exe, without
administrator privileges, with a 45-second curl time limit. No account data is
sent to Microsoft by the symbol downloader. A local PDB is still supported:
close QuotaHub (not BatteryHub) and run Enable-QuotaHub-NativePreview.ps1
-PdbPath <local matching PDB>, or -Download to acquire it explicitly.
The host repeats preflight and retains tray fallback until a verified visible
widget is available. Use QuotaHub.exe --tray-only to disable native for a launch.
To return to tray mode, exit QuotaHub and remove the provisioned Taskbar.pdb;
if prompted again, decline the download.

Do not run development and installed/portable copies simultaneously. They
share local settings, history and the single-instance mutex. No auto-update,
code signing, or broad Windows validation yet. This variant is portable only.
GPL-3.0-or-later. See LICENSE, README.md and QuotaHub-source.zip for source and
attribution to BatteryHub by ferloom and contributors. Not an OpenAI product.

Offline maintainer preview: Prepare-QuotaHub-Update.ps1 verifies or stages a
newer same-channel portable ZIP with an independently trusted SHA-256. It does
not launch, replace, update shortcuts or download anything. No automatic updates.
