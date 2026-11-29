# Dependency audit — preparation snapshot

`cargo audit` scanned 73 locked crate dependencies on 2026-11-29. It reported
no known security vulnerabilities, but raised the informational advisory
[RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543): all
versions of `chrono` are marked unmaintained, with no patched release. QuotaHub
uses it for UTC timestamps and local date formatting in model, export, RPC,
tray, card, and dashboard code.

Before a public stable release, review replacing `chrono` with a maintained
date/time implementation or document an explicit maintainer decision to retain
it. The audit reported no fixed version to upgrade to. `Cargo.lock` remains
pinned; no dependency was changed in response to this informational advisory.
