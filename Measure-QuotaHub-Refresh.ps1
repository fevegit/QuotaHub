# Optional isolated read-only probe benchmark. No prompts or credit resets.
[CmdletBinding()]
param([ValidateRange(1,5)][int]$Runs=2)
$ErrorActionPreference='Stop'
$probe=Join-Path $PSScriptRoot 'target\release\quotahub-probe.exe'
if (-not (Test-Path -LiteralPath $probe -PathType Leaf)) { throw 'Build QuotaHub before measuring.' }
. "$PSScriptRoot\scripts\Resolve-Codex.ps1"
Initialize-QuotaHubCodex
$tmp=Join-Path ([IO.Path]::GetTempPath()) ('QuotaHub-bench-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  $rows = foreach ($run in 1..$Runs) {
    $out=Join-Path $tmp 'out.json'; $err=Join-Path $tmp 'err.txt'
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $p=Start-Process -FilePath $probe -WorkingDirectory $PSScriptRoot -RedirectStandardOutput $out -RedirectStandardError $err -WindowStyle Hidden -PassThru
    $children=@{}; $peak=0.0; $sampleCount=0
    try {
      while (-not $p.HasExited) {
        $sampleCount++
        $total=0.0
        # Direct children of this probe only; other Codex sessions are excluded.
        $matches=@(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($p.Id) AND Name = 'codex.exe'" -ErrorAction SilentlyContinue)
        foreach ($child in $matches) {
          $proc=Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue
          if ($proc) { try {
            $key="$($proc.Id):$($proc.StartTime.Ticks)"
            $cpu=[double]$proc.TotalProcessorTime.TotalMilliseconds
            $total += [double]$proc.WorkingSet64
            $children[$key]=[Math]::Max([double]$children[$key],$cpu)
          } catch {} finally { $proc.Dispose() } }
        }
        $peak=[Math]::Max($peak,$total)
        if ($clock.Elapsed.TotalSeconds -gt 90) { throw 'Probe exceeded expected duration; inspect QuotaHub before repeating.' }
        if (-not $p.HasExited) { Start-Sleep -Milliseconds 100 }
      }
      $p.WaitForExit(); $clock.Stop()
      if ($p.ExitCode -ne 0) { throw "Read-only probe failed (exit $($p.ExitCode)). Run Compare-QuotaHub-Quota.ps1 for diagnosis." }
      $snapshot=Get-Content -LiteralPath $out -Raw | ConvertFrom-Json
      $cpuSum=0.0; foreach ($v in $children.Values) { $cpuSum += $v }
      [pscustomobject]@{Run=$run; 'Observed wall ms'=[Math]::Round($clock.Elapsed.TotalMilliseconds); 'Codex children seen'=$children.Count; 'Codex CPU ms (minimum)'=if($children.Count){[Math]::Round($cpuSum,1)}else{$null}; 'Codex peak WS MiB (sampled)'=if($children.Count){[Math]::Round($peak/1MB,2)}else{$null}; Samples=$sampleCount; '5h left'=$snapshot.five_hour.remaining_percent; '7d left'=$snapshot.weekly.remaining_percent}
    } finally { $p.Dispose() }
    if ($run -lt $Runs) { Start-Sleep -Seconds 2 }
  }
  $rows | Format-Table -AutoSize
  Write-Host 'Observed wall time includes sampling overhead. Child CPU/peak are lower bounds; short-lived children can be missed. Explorer and grandchildren excluded. No inference requested.'
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
