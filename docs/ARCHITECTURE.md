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

The optional Claude provider (selected from the context menu, default Codex)
runs the official, unmodified Claude Code binary with its local `/usage` command
in non-interactive mode (`claude -p "/usage" --output-format json`, with hooks,
Remote Control and MCP servers disabled for that process). That command performs
no model request and reports no token usage, so it consumes no generation
tokens. QuotaHub never reads or copies credentials and never calls Anthropic
endpoints itself. Account state comes from `claude auth status --json`, which
keeps the plan and a hashed scope only. The probe runs from a dedicated folder
without saving a session.
