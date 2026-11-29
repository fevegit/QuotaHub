# Explicit opt-in; no elevation, no scheduled task and no change to BatteryHub.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('Enable','Disable','Status')][string]$Action)
$ErrorActionPreference = 'Stop'
$startup = [Environment]::GetFolderPath('Startup')
if ([string]::IsNullOrWhiteSpace($startup)) { throw 'Current-user Startup folder unavailable.' }
$link = Join-Path $startup 'QuotaHub.lnk'
if ($Action -eq 'Disable') { if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link -ErrorAction Stop }; Write-Host 'QuotaHub startup disabled.'; return }
if ($Action -eq 'Status') { Write-Host "QuotaHub startup enabled: $(Test-Path -LiteralPath $link)"; return }
$launcher = Join-Path $PSScriptRoot 'Start-QuotaHub-Ready.ps1'
$app = Join-Path $PSScriptRoot 'target\xaml-preview\candidate\run\QuotaHub-Xaml.exe'
if (-not (Test-Path -LiteralPath $launcher -PathType Leaf) -or -not (Test-Path -LiteralPath $app -PathType Leaf)) { throw 'Build the preview first.' }
# Use the currently running PowerShell executable. Do not bypass its execution policy.
$psExe = (Get-Process -Id $PID).Path
$ws = New-Object -ComObject WScript.Shell
$shortcut = $ws.CreateShortcut($link)
$packagedLauncher = Join-Path $PSScriptRoot 'QuotaHub.exe'
if (Test-Path -LiteralPath $packagedLauncher -PathType Leaf) {
    $shortcut.TargetPath = $packagedLauncher
    $shortcut.Arguments = ''
} else {
    $shortcut.TargetPath = $psExe
    $shortcut.Arguments = '-NoProfile -WindowStyle Hidden -File "' + $launcher + '"'
}
$shortcut.WorkingDirectory = $PSScriptRoot
$shortcut.Description = 'Start QuotaHub at sign-in (read-only quota monitor)'
$shortcut.Save()
Write-Host 'QuotaHub startup enabled for the current Windows user.'
