# Performance audit — 0.45.0

## Measurements

On the installed Windows native preview, Measure-QuotaHub.ps1 sampled idle
processes at one-second intervals. The 15-second pre-change sample recorded
19.48 MiB for QuotaHub-Xaml and 10.55 MiB for QuotaHubTaskbarHostTest.
The 30-second post-change sample recorded 19.51 and 10.54 MiB respectively.
Both samples rounded machine CPU utilization to 0%. Working sets can share
pages. These measurements do not establish a memory or CPU improvement.

A single post-change thread count was 11 and 5 respectively. No matching
GPU engine instances were returned by the formatted GPU performance
counter at the time of inspection. This does not exclude transient GPU work.
The Linux systemd service reported one task, 14,577,664 bytes of memory
and zero restarts at inspection.

## Changes

Reset configuration is copied only when starting a network worker.
Reminder checks read timestamps without cloning the full quota snapshot.
Relay reads use a 16 KiB buffer and an 8 MiB response limit. Large responses
are rejected. Update downloads retain their original limit.

## Validation

159 Rust tests and 3 Python tests passed. Release build with experimental-xaml
passed. Installed executable hash matched the release binary. The existing
notification cadence and source polling intervals were retained.

Run .\Measure-QuotaHub.ps1 -Seconds 30 from the repository for another sample.
Use the same visible windows and idle conditions for comparisons. For a
rollback run the restaurar.ps1 in the latest LocalAppData/QuotaHub/backup-performance-*
directory from a normal PowerShell session.

## Limits

No sustained load, long-duration leak test, controlled startup benchmark,
GPU trace, quota request latency measurement or physical Android delivery
was verified in this audit. Windows notification visibility, audio playback,
and locked-screen Samsung delivery with the PC off require physical testing.
