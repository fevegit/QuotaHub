# Architecture

QuotaHub has independent Rust components for Codex discovery and read-only
quota parsing, polling, local settings/history, drawing, and Windows taskbar
presentation. The tray application is the safe fallback. The optional native
XAML path uses a Rust publisher, a C++ taskbar adapter, and a local shared
surface/protocol; it is guarded by exact Explorer, DLL, and symbol checks.

QuotaHub's settings, logs, mutexes, shared memory, and update staging use
QuotaHub-specific names and paths so it can coexist with BatteryHub. The native
host hides QuotaHub's tray icons only while the verified slot and heartbeat are
healthy. A failure returns to the tray path.

Quota reads launch a Codex executable for local authenticated, read-only
inspection. The application must not request model inference, upload telemetry,
or store raw account email. History scope is a local pseudonym and is not
encryption. See the privacy notes in `README.md`.
