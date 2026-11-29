$ErrorActionPreference = 'Stop'
$base = Join-Path $PSScriptRoot 'target\xaml-preview\candidate'
$hostExe = Join-Path $base 'host\QuotaHubTaskbarHostTest.exe'
$appExe = Join-Path $base 'run\QuotaHub-Xaml.exe'
foreach ($entry in @(@{Name='QuotaHubTaskbarHostTest'; Path=$hostExe}, @{Name='QuotaHub-Xaml'; Path=$appExe})) {
    foreach ($process in @(Get-Process -Name $entry.Name -ErrorAction SilentlyContinue)) {
        try { $image = $process.Path } catch { $image = $null }
        if ($process.HasExited) { continue }
        if ([string]::IsNullOrWhiteSpace($image)) { throw "Cannot verify $($entry.Name) PID $($process.Id). It may be elevated. Stop it from a matching-permission shell; do not force terminate Explorer." }
        if ($image -ine $entry.Path) { throw "Another QuotaHub installation is running (PID $($process.Id)). Close it from its own installation." }
    }
}
if ((Get-Process QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath $hostExe)) {
    & $hostExe --stop
    if ($LASTEXITCODE -ne 0) { throw 'Host stop request failed; nothing force terminated.' }
}
$deadline = (Get-Date).AddSeconds(20)
while ((Get-Process QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
if (Get-Process QuotaHubTaskbarHostTest -ErrorAction SilentlyContinue) { throw 'Native host has not exited; no force termination attempted.' }
if (Get-Process QuotaHub-Xaml -ErrorAction SilentlyContinue) {
    if (-not (Test-Path -LiteralPath $appExe -PathType Leaf)) { throw 'QuotaHub executable missing; no stop request sent.' }
    $request = Start-Process -FilePath $appExe -ArgumentList '--stop' -Wait -PassThru
    if ($request.ExitCode -eq 2) { Write-Host 'No tray window found; waiting for an already exiting process.' }
    elseif ($request.ExitCode -ne 0) { throw "QuotaHub stop request rejected (exit $($request.ExitCode)); check permissions. Nothing force terminated." }
}
$deadline = (Get-Date).AddSeconds(70)
while ((Get-Process QuotaHub-Xaml -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
if (Get-Process QuotaHub-Xaml -ErrorAction SilentlyContinue) { throw 'QuotaHub did not exit within 70 seconds. A read may still be active or shutdown may be blocked. No force termination attempted.' }
Write-Host 'QuotaHub stopped. BatteryHub unchanged.' 
