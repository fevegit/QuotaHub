[CmdletBinding()]
param(
    [string]$BatteryHubRoot,
    [string]$PdbPath,
    [switch]$BuildOnly,
    [switch]$VerbosePublisherTrace
)
$ErrorActionPreference = 'Stop'
if (-not $BatteryHubRoot) {
    $siblingBatteryHub = Join-Path $PSScriptRoot '..\BatteryHub'
    if (Test-Path -LiteralPath $siblingBatteryHub -PathType Container) {
        $BatteryHubRoot = (Resolve-Path -LiteralPath $siblingBatteryHub).Path
    } else {
        throw 'Specify -BatteryHubRoot with the BatteryHub source checkout containing the verified matching local PDB.'
    }
}
# Do not launch the tray/publisher at a higher integrity level than Explorer.
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'QuotaHub must be started from a normal, non-administrator PowerShell window. Elevated PowerShell is only for recovering an already elevated instance.'
}
Set-Location -LiteralPath $PSScriptRoot
if (Get-Process quotahub,QuotaHub-Xaml,QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) { throw 'Close existing QuotaHub from its tray menu, or run Stop-QuotaHub-Xaml.ps1 if using XAML. BatteryHub can stay running.' }
$expectedPdb = '8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D'
$expectedDll = 'A52F99F7BE8CC1EE360025D1C06C1480A489B1D309BEF230C05EB21A106CCF34'
if ((Get-FileHash -LiteralPath "$env:windir\System32\taskbar.dll" -Algorithm SHA256).Hash -ne $expectedDll) {
    throw 'Unsupported taskbar.dll: no XAML attachment attempted. Use Start-QuotaHub.ps1 for the tray fallback.'
}
if (-not $PdbPath) {
    $candidates = @(
        (Join-Path $BatteryHubRoot 'target\xaml-preview\artifacts\Taskbar.pdb')
        (Join-Path $BatteryHubRoot 'target\xaml-preview\candidate\host\Taskbar.pdb')
        (Join-Path $BatteryHubRoot 'target\xaml-preview\host\Taskbar.pdb')
    )
    $PdbPath = $candidates | Where-Object { (Test-Path -LiteralPath $_ -PathType Leaf) -and (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash -eq $expectedPdb } | Select-Object -First 1
    if (-not $PdbPath) { throw 'Matching Taskbar.pdb not found in BatteryHub build. Supply -PdbPath with the existing local matching symbol file.' }
}
$PdbPath = (Resolve-Path -LiteralPath $PdbPath).Path
if ((Get-FileHash -LiteralPath $PdbPath -Algorithm SHA256).Hash -ne $expectedPdb) { throw 'PDB hash mismatch; no attachment attempted.' }
$base = Join-Path $PSScriptRoot 'target\xaml-preview\candidate'
$run = Join-Path $base 'run'; $hostDir = Join-Path $base 'host'
New-Item -ItemType Directory -Force -Path $run,$hostDir | Out-Null
Write-Host '1/4 Rust tests and release build (experimental-xaml)'
cargo test --features experimental-xaml
if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
cargo build --release --bins --features experimental-xaml
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
Copy-Item -LiteralPath "$PSScriptRoot\target\release\quotahub.exe" -Destination "$run\QuotaHub-Xaml.exe" -Force
Write-Host '2/4 Native XAML adapter build and protocol checks'
& "$PSScriptRoot\scripts\Build-ExperimentalXaml.ps1" -PdbPath $PdbPath -OutputDirectory $hostDir
if ($BuildOnly) { Write-Host 'Build only: no QuotaHub or Explorer host started.'; return }
. "$PSScriptRoot\scripts\Resolve-Codex.ps1"
Initialize-QuotaHubCodex
Write-Host '3/4 Real quota probe (read only)'
& "$PSScriptRoot\target\release\quotahub-probe.exe"
if ($LASTEXITCODE -ne 0) { throw 'Quota probe failed; no widget started.' }
Write-Host '4/4 Starting isolated QuotaHub XAML preview'
$hostExe = Join-Path $hostDir 'QuotaHubTaskbarHostTest.exe'
$log = Join-Path $hostDir 'QuotaHubExperimentalXamlService.log'
Remove-Item -LiteralPath $log -Force -ErrorAction SilentlyContinue
if ($VerbosePublisherTrace) {
    $env:QUOTAHUB_XAML_TRACE_PATH = Join-Path $base 'publisher-xaml.jsonl'
    Remove-Item -LiteralPath $env:QUOTAHUB_XAML_TRACE_PATH -Force -ErrorAction SilentlyContinue
} else {
    Remove-Item Env:\QUOTAHUB_XAML_TRACE_PATH -ErrorAction SilentlyContinue
}
$app = Start-Process -FilePath "$run\QuotaHub-Xaml.exe" -ArgumentList '--xaml-preview' -WorkingDirectory $run -PassThru
$native = Start-Process -FilePath $hostExe -ArgumentList @('--serve', [string]$app.Id) -WorkingDirectory $hostDir -WindowStyle Hidden -PassThru
$deadline = (Get-Date).AddSeconds(35)
while ((Get-Date) -lt $deadline -and -not $native.HasExited -and -not $app.HasExited) {
    if (Select-String -LiteralPath $log -Pattern 'event=service-attached' -Quiet -ErrorAction SilentlyContinue) { Write-Host 'Host attached; widget hides tray fallback only after a verified visible slot.'; break }
    Start-Sleep -Milliseconds 500
}
if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 25 }
if ($native.HasExited) { Write-Warning "XAML host exited ($($native.ExitCode)); tray fallback remains available." }
Write-Host "Host log: $log"
Write-Host 'Use .\Stop-QuotaHub-Xaml.ps1 to detach safely. BatteryHub has not been stopped or modified.'