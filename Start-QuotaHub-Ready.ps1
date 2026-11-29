# Launch a previously built preview without Cargo, MSVC, or a blocking quota probe.
[CmdletBinding()]
param([switch]$TrayOnly)
$ErrorActionPreference = 'Stop'
# Do not launch the tray/publisher at a higher integrity level than Explorer.
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'QuotaHub must be started from a normal, non-administrator PowerShell window. Elevated PowerShell is only for recovering an already elevated instance.'
}
$base = Join-Path $PSScriptRoot 'target\xaml-preview\candidate'
$run = Join-Path $base 'run'
$hostDir = Join-Path $base 'host'
$app = Join-Path $run 'QuotaHub-Xaml.exe'
$hostExe = Join-Path $hostDir 'QuotaHubTaskbarHostTest.exe'
if (Get-Process quotahub,QuotaHub-Xaml,QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) { Write-Host 'QuotaHub already running.'; return }
if (-not (Test-Path -LiteralPath $app -PathType Leaf)) { throw 'Build QuotaHub once with Start-QuotaHub-Xaml.ps1 before using this launcher.' }
. "$PSScriptRoot\scripts\Resolve-Codex.ps1"
Initialize-QuotaHubCodex
$native = $false
if (-not $TrayOnly) {
    try {
        $native = (Test-Path -LiteralPath $hostExe -PathType Leaf) -and
            (Test-Path -LiteralPath (Join-Path $hostDir 'QuotaHubExplorerXamlAdapter.dll') -PathType Leaf) -and
            ((Get-FileHash -LiteralPath "$env:windir\System32\taskbar.dll" -Algorithm SHA256).Hash -eq 'A52F99F7BE8CC1EE360025D1C06C1480A489B1D309BEF230C05EB21A106CCF34') -and
            ((Get-FileHash -LiteralPath (Join-Path $hostDir 'Taskbar.pdb') -Algorithm SHA256).Hash -eq '8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D')
    } catch { $native = $false }
}
if (-not $native) { Start-Process -FilePath $app -WorkingDirectory $run; Write-Host 'QuotaHub started in notification-area mode.'; return }
# The host repeats its own preflight and validates publisher identity before attaching.
# Failure leaves notification icons available; never restart Explorer.
$log = Join-Path $hostDir 'QuotaHubExperimentalXamlService.log'
Remove-Item -LiteralPath $log -Force -ErrorAction SilentlyContinue
Remove-Item Env:\QUOTAHUB_XAML_TRACE_PATH -ErrorAction SilentlyContinue
$p = Start-Process -FilePath $app -WorkingDirectory $run -ArgumentList '--xaml-preview' -PassThru
try {
    Start-Process -FilePath $hostExe -WorkingDirectory $hostDir -ArgumentList @('--serve',[string]$p.Id) -WindowStyle Hidden
} catch { Write-Warning 'Native host could not start. Notification-area fallback remains available.' }
