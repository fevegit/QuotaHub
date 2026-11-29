# Security review — 0.42.0 development preview

Scope: static source inspection of the offline update verifier, launcher,
Microsoft symbol provisioner, shutdown scripts and Codex RPC client. This is
not an independent audit, a vulnerability scan or a Windows penetration test.

## Changes

- The offline verifier previously hashed the entire ZIP and validated the
  central-directory names and lengths, but VerifyOnly did not actually read
  every compressed entry. Both staging and verification now use the same
  bounded decompression helper. Actual byte counts must equal declared lengths.
  The JSON identity is also decoded from a bounded stream using strict UTF-8.
- Package identity checks require string fields and integer schema 1 rather
  than accepting PowerShell's implicit type conversions.
- The existing six Windows update tests are supplemented with five negative
  fixtures: duplicate case-insensitive name, missing file, reparse attribute,
  empty required file, and a string schema. Fixtures are temporary copies;
  none installs or starts an application. Pending execution on Windows.

## Existing controls reviewed

- Local update: external expected SHA-256, single read-only ZIP handle with
  write/delete sharing denied, exact allowlist, entry/aggregate size limits,
  duplicate detection, new-version and same-channel checks, new staging
  directory, no activation or remote downloads. A hash is not a signature.
- Codex: local subprocess, RPC request allowlist, no inference/reset requests,
  bounded NDJSON line size, sanitized errors/diagnostics, API-key variables
  removed from child environment. Existing user-installed Codex is trusted;
  PATH and explicit executable override are not cryptographic attestation.
- Symbols: fixed Microsoft HTTPS endpoint, time/size limits, pinned PDB
  SHA-256 and exact build/DLL checks; no symbols distributed with package.
- Native: exact Windows compatibility gates remain in place. No C++ adapter,
  memory protocol, layout, poll cadence or Explorer hook changes in 0.42.
- Shutdown: matches executable paths, no forced process termination in scripts,
  no Explorer or BatteryHub stop. Startup rejects elevated launches.

## Unresolved release gates

- Remote update source, authenticated release metadata/signing, rollback and
  safe activation are not implemented. Do not enable auto-installation.
- No clean-machine installer execution, cross-build native compatibility,
  or forced-termination regression test in this review.
- No dependency vulnerability scan (Cargo.lock is resolved on the maintainer
  machine); obtain and review the exact lockfile before release.
- Full native code/IPC security review and Windows runtime tests remain open.
- Local settings/history remain private user data. Account history scope is
  pseudonymous, not anonymous. Do not publish local files or logs.
- Same-user hostile filesystem races, a compromised OS or compromised local
  Codex binary are outside the offline verifier's threat model; staging is not
  a sandbox. SHA-256 must be supplied by an independently trusted channel.
