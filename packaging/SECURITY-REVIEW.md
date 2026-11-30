# Security review — current QuotaHub candidate

Scope: targeted source review of the local update verifier/activation/recovery path, launcher and Codex app-server RPC client. This is not an independent audit, hosted scan, exploit test, or certification of the Windows taskbar ABI.

## Confirmed controls in source

- The local update path requires a signed manifest, verifies package SHA-256, applies bounded/allowlisted package validation, stages into a fresh location, activates transactionally, writes recovery state, and exercises failure/recovery cases in local tests. The release key/repository is not configured; remote update access remains disabled.
- Codex access is through the locally installed app-server over stdio. The RPC allowlist permits only `initialize`, `account/read`, and `account/rateLimits/read`; there is no inference, reset, or account-change request path. Raw RPC data and credentials are not logged, and API-key environment variables are removed from the child process. The local Codex executable and its own service/network behavior are trusted dependencies.
- Native symbol retrieval uses the documented Microsoft HTTPS endpoint, bounded transfer, pinned PDB SHA-256, and exact build/taskbar checks. The matching symbol file is not included in public artifacts.
- Native preview remains gated to exact Windows/taskbar identities. Unsupported configurations fall back to tray mode.

## Residual risks and scope limits

- No official updater public key or repository exists in this candidate configuration; remote update checks and downloads are disabled. Local temporary-key tests do not establish production key custody or remote workflow security.
- The local Codex installation is trusted and may communicate with OpenAI to retrieve account data. QuotaHub does not make inference requests, but does not claim network isolation.
- `chrono` is retained despite informational RUSTSEC-2026-0543 maintenance status; the current dependency review found no known vulnerability. See `docs/DEPENDENCY-AUDIT.md`.
- Same-user hostile filesystem races, a compromised OS/Codex executable, and Windows private taskbar ABI changes are outside the assurance established here.
- Workflow references were statically checked for full commit SHAs; actionlint was unavailable and no workflow was dispatched.
- This targeted review does not cover commits made after the relevant existing audit snapshots as a whole; no duplicate hosted security scan was launched.