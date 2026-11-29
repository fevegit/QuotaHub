# Resolve the registered desktop package without enumerating WindowsApps.
# Only sets a process-local override inherited by QuotaHub and its probe.
function Initialize-QuotaHubCodex {
    $override = $env:QUOTAHUB_CODEX_EXE
    if ($override) {
        if (($override -match '^(?:[A-Za-z]:[\\/]|\\\\[^\\]+\\[^\\]+\\)') -and
            [IO.Path]::GetFileName($override) -ieq 'codex.exe' -and
            (Test-Path -LiteralPath $override -PathType Leaf -ErrorAction SilentlyContinue)) {
            return
        }
        Write-Warning 'Ignoring an unavailable Codex executable override; trying automatic discovery.'
        Remove-Item Env:\QUOTAHUB_CODEX_EXE -ErrorAction SilentlyContinue
    }
    try {
        $packages = @(Get-AppxPackage -Name OpenAI.Codex -ErrorAction Stop |
            Where-Object { $_.Name -eq 'OpenAI.Codex' -and $_.PublisherId -eq '2p2nqsd0c76g0' -and $_.InstallLocation } |
            Sort-Object Version -Descending)
        foreach ($package in $packages) {
            $exe = Join-Path $package.InstallLocation 'app\resources\codex.exe'
            if (Test-Path -LiteralPath $exe -PathType Leaf -ErrorAction SilentlyContinue) {
                $env:QUOTAHUB_CODEX_EXE = $exe
                Write-Host "Codex Desktop detected: $exe"
                return
            }
        }
    } catch {
        Write-Verbose 'Registered Codex package lookup unavailable; using the native detector.'
    }
    # Rust retains its existing PATH, local desktop and npm discovery.
}
