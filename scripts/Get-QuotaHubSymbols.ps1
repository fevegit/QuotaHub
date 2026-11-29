# SPDX-License-Identifier: GPL-3.0-or-later
# A single pinned Microsoft public symbol. No executable downloads or shell changes.
function Get-QuotaHubSymbols {
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Directory, [switch]$VerifyOnly, [int]$LauncherPid = 0)
    $ErrorActionPreference = 'Stop'
    $expected = '8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D'
    $dll = Join-Path $env:SystemRoot 'System32\taskbar.dll'
    if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne 'A52F99F7BE8CC1EE360025D1C06C1480A489B1D309BEF230C05EB21A106CCF34') { throw 'Unsupported taskbar.dll. No download attempted.' }
    $version = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    if ($version.CurrentBuildNumber -ne '26300' -or $version.UBR -ne 9818) { throw 'Unsupported Windows build. No download attempted.' }
    if (-not $VerifyOnly -and (Get-Process quotahub,QuotaHub-Xaml,QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $LauncherPid })) { throw 'Exit QuotaHub before provisioning. BatteryHub may stay running.' }
    $dest = Join-Path $Directory 'Taskbar.pdb'
    if (-not $VerifyOnly -and (Test-Path -LiteralPath $dest -PathType Leaf) -and (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -eq $expected) { Write-Host 'PASS: cached matching symbol.'; return }
    $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
    if (-not (Test-Path -LiteralPath $curl -PathType Leaf)) { throw 'System curl.exe unavailable.' }
    # GUID in TaskbarHostTest.cpp + hexadecimal age 1. Do not accept alternate PDBs.
    $url = 'https://msdl.microsoft.com/download/symbols/Taskbar.pdb/8645A6F8C08FC8A18DACD4B77CF1E2EE1/Taskbar.pdb'
    if ($VerifyOnly) { $Directory = [IO.Path]::GetTempPath() }
    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) { throw 'Symbol destination directory unavailable.' }
    $temp = Join-Path $Directory ('.quotahub-symbol-' + [guid]::NewGuid().ToString('N') + '.tmp')
    try {
        # --disable must be first: ignore user curlrc. HTTPS-only redirects, finite time and size.
        & $curl --disable --fail --silent --show-error --location --max-redirs 5 --proto '=https' --proto-redir '=https' --connect-timeout 10 --max-time 45 --max-filesize 16777216 --output $temp $url
        if ($LASTEXITCODE -ne 0) { throw "Microsoft symbol download failed (curl $LASTEXITCODE)." }
        $file = Get-Item -LiteralPath $temp
        if ($file.Length -ne 7548928 -or (Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $expected) { throw 'Downloaded symbol does not match the pinned size/hash.' }
        if ($VerifyOnly) { Write-Host "PASS: Microsoft symbol SHA256 $expected ($($file.Length) bytes). No installed files changed."; return }
        if (Get-Process quotahub,QuotaHub-Xaml,QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $LauncherPid }) { throw 'QuotaHub started during provisioning; symbol not installed.' }
        if ([IO.File]::Exists($dest)) { [IO.File]::Replace($temp,$dest,$null) } else { [IO.File]::Move($temp,$dest) }
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $expected) { throw 'Installed symbol hash mismatch.' }
        Write-Host 'PASS: matching Microsoft symbol provisioned. No application started.'
    } finally { Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue }
}
