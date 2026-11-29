[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$probe = Join-Path $PSScriptRoot 'target\release\quotahub-probe.exe'
if (-not (Test-Path -LiteralPath $probe -PathType Leaf)) { throw 'Build QuotaHub first with Start-QuotaHub-Xaml.ps1.' }
$original = [Environment]::GetEnvironmentVariable('QUOTAHUB_CODEX_EXE','Process')
try {
    Remove-Item Env:\QUOTAHUB_CODEX_EXE -ErrorAction SilentlyContinue
    Write-Host 'Automatic detection (same path selection as QuotaHub):'
    & $probe --diagnose
    if ($LASTEXITCODE -ne 0) { Write-Warning 'Automatic quota probe failed.' }
    $store = @(Get-AppxPackage -Name OpenAI.Codex -ErrorAction SilentlyContinue | Sort-Object Version -Descending | ForEach-Object { Join-Path $_.InstallLocation 'app\resources\codex.exe' } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf })
    if ($store.Count -gt 0) {
        $env:QUOTAHUB_CODEX_EXE = $store[0]
        Write-Host 'Codex Desktop Store executable:'
        & $probe --diagnose
        if ($LASTEXITCODE -ne 0) { Write-Warning 'Desktop quota probe failed.' }
    } else { Write-Host 'No accessible Store executable found.' }
} finally { [Environment]::SetEnvironmentVariable('QUOTAHUB_CODEX_EXE',$original,'Process') }
