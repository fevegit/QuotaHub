# Dependency audit — 0.45.0

`cargo audit` scanned 77 locked crates on 2027-01-01: no known vulnerability. Two informational "unmaintained" advisories remain, [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543) (`chrono`) and [RUSTSEC-2026-0555](https://rustsec.org/advisories/RUSTSEC-2026-0555) (`chrono-tz`); neither has a patched version. Yanked `serde` 1.0.229 and `pin-project-lite` 0.2.18 were updated.

## Earlier review of `chrono`

Decision for this preparation branch: retain the locked dependency. A mechanical swap is not low risk because local timezone rendering must remain correct across past/future daylight-saving transitions, invalid timestamps, Spanish date formats and ISO-8601 export. No replacement was validated against those behaviors. Revisit before a stable public release; if replacing, prefer a maintained library and add parity coverage for DST boundaries, negative/out-of-range Unix timestamps, UTC export and exact display formats first. Residual risk is dependency maintenance/support, not a known security vulnerability.
