# Explicit local provisioning for the experimental portable native edition.
# Network only with -Download; no elevation, Explorer attachment or launch.
[CmdletBinding()]
param(
    [Parameter(Mandatory,ParameterSetName='Local')][string]$PdbPath,
    [Parameter(Mandatory,ParameterSetName='Download')][switch]$Download,
    [Parameter(ParameterSetName='Download')][switch]$VerifyOnly
)
$ErrorActionPreference = 'Stop'
$hostDir = Join-Path $PSScriptRoot 'target\xaml-preview\candidate\host'
if ($Download -and $VerifyOnly) {
    . "$PSScriptRoot\scripts\Get-QuotaHubSymbols.ps1"
    Get-QuotaHubSymbols -Directory $hostDir -VerifyOnly
    return
}
foreach ($name in @('QuotaHubExplorerXamlAdapter.dll','QuotaHubTaskbarHostTest.exe')) {
    if (-not (Test-Path -LiteralPath (Join-Path $hostDir $name) -PathType Leaf)) { throw 'Native package required.' }
}
if ($Download) {
    . "$PSScriptRoot\scripts\Get-QuotaHubSymbols.ps1"
    Get-QuotaHubSymbols -Directory $hostDir
    return
}
if (Get-Process quotahub,QuotaHub-Xaml,QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) { throw 'Exit QuotaHub before provisioning. BatteryHub may stay running.' }
if ((Get-FileHash -LiteralPath "$env:windir\System32\taskbar.dll" -Algorithm SHA256).Hash -ne 'A52F99F7BE8CC1EE360025D1C06C1480A489B1D309BEF230C05EB21A106CCF34') { throw 'Unsupported taskbar.dll. Use tray mode.' }
$pdb = (Resolve-Path -LiteralPath $PdbPath).Path
$expected = '8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D'
if ((Get-FileHash -LiteralPath $pdb -Algorithm SHA256).Hash -ne $expected) { throw 'PDB hash mismatch.' }
$dest = Join-Path $hostDir 'Taskbar.pdb'
if ($pdb -ine $dest) { Copy-Item -LiteralPath $pdb -Destination $dest -Force }
if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $expected) { throw 'Provisioned PDB hash mismatch.' }
Write-Host 'Matching local PDB provisioned. QuotaHub.exe will attempt native mode; --tray-only disables it for a launch. Nothing started.'
