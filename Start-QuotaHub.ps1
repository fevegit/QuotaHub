[CmdletBinding()]
param([string]$CodexExe, [switch]$ProbeOnly)
$ErrorActionPreference = 'Stop'
# Do not launch the tray/publisher at a higher integrity level than Explorer.
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'QuotaHub must be started from a normal, non-administrator PowerShell window. Elevated PowerShell is only for recovering an already elevated instance.'
}
Set-Location -LiteralPath $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Rust Cargo not found. Use your existing BatteryHub Rust build environment.' }
if ($CodexExe) {
    $env:QUOTAHUB_CODEX_EXE = (Resolve-Path -LiteralPath $CodexExe).Path
    if ([IO.Path]::GetExtension($env:QUOTAHUB_CODEX_EXE) -ne '.exe') { throw 'Specify codex.exe, not a .cmd or .ps1 wrapper.' }
}
Write-Host '1/3 Running unit tests...' -ForegroundColor Cyan
cargo test
if ($LASTEXITCODE -ne 0) { throw "Tests or compilation failed ($LASTEXITCODE)." }
Write-Host '2/3 Building release...' -ForegroundColor Cyan
cargo build --release --bins
if ($LASTEXITCODE -ne 0) { throw "Release build failed ($LASTEXITCODE)." }
. "$PSScriptRoot\scripts\Resolve-Codex.ps1"
Initialize-QuotaHubCodex
Write-Host '3/3 Reading real quota (no inference)...' -ForegroundColor Cyan
& "$PSScriptRoot\target\release\quotahub-probe.exe"
if ($LASTEXITCODE -ne 0) { throw 'Quota probe failed. See the error above. No tray was started.' }
if (-not $ProbeOnly) {
    Start-Process -FilePath "$PSScriptRoot\target\release\quotahub.exe"
    Write-Host 'QuotaHub preview started. If hidden, open the taskbar arrow to find its two icons.' -ForegroundColor Green
}
