# Read-only comparison of the two applications' resident processes.
[CmdletBinding()]
param([ValidateRange(15,600)][int]$Seconds = 90)
$ErrorActionPreference = 'Stop'
$session = (Get-Process -Id $PID).SessionId
$names = @('QuotaHub-Xaml','quotahub','QuotaHubTaskbarHostTest','batteryhub','batteryhub-taskbar','batteryhub-experimental-supervisor','BatteryHubTaskbarHostTest')
$cpus = [Environment]::ProcessorCount
function Sample-Apps {
    $rows = @(Get-Process -Name $names -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
    foreach ($p in $rows) {
        try {
            [pscustomobject]@{ Name=$p.ProcessName; Key="$($p.Id):$($p.StartTime.Ticks)"; Cpu=[double]$p.TotalProcessorTime.TotalSeconds; Working=[double]$p.WorkingSet64; Private=[double]$p.PrivateMemorySize64 }
        } catch { continue }
    }
}
$initial = @(Sample-Apps)
if (-not ($initial | Where-Object Name -in @('QuotaHub-Xaml','quotahub'))) { throw 'Start QuotaHub before measuring.' }
$stats = @{}
$last = @{}
$timer = [Diagnostics.Stopwatch]::StartNew()
$prevTime = 0.0
Write-Host "Sampling for $Seconds seconds. Leave both widgets visible and avoid hover for an idle comparison."
while ($true) {
    $samples = @(Sample-Apps)
    $t = $timer.Elapsed.TotalSeconds
    $dt = $t - $prevTime
    foreach ($p in $samples) {
        if (-not $stats.ContainsKey($p.Key)) { $stats[$p.Key] = @{Name=$p.Name; Count=0; SumWorking=0.0; SumPrivate=0.0; PeakWorking=0.0; Cpu=0.0; Observed=0.0} }
        $s=$stats[$p.Key]; $s.Count++; $s.SumWorking += $p.Working; $s.SumPrivate += $p.Private; $s.PeakWorking=[Math]::Max($s.PeakWorking,$p.Working)
        if ($last.ContainsKey($p.Key) -and $dt -gt 0) { $s.Cpu += [Math]::Max(0.0,($p.Cpu-$last[$p.Key])); $s.Observed += $dt }
    }
    $last=@{}; foreach ($p in $samples) { $last[$p.Key]=$p.Cpu }; $prevTime=$t
    if ($t -ge $Seconds) { break }; Start-Sleep -Milliseconds 1000
}
$stats.Values | Sort-Object Name | ForEach-Object {
    [pscustomobject]@{Process=$_.Name; Samples=$_.Count; 'CPU % machine'=if ($_.Observed -gt 0) {[Math]::Round(100*$_.Cpu/($_.Observed*$cpus),3)}else{$null}; 'Mean WS MiB'=[Math]::Round($_.SumWorking/$_.Count/1MB,2); 'Peak WS MiB'=[Math]::Round($_.PeakWorking/1MB,2); 'Mean private MiB'=[Math]::Round($_.SumPrivate/$_.Count/1MB,2)}
} | Format-Table -AutoSize
Write-Host 'Resident process measurements only. Shared working-set pages can overlap. Explorer-hosted code and transient Codex subprocesses are not attributed; this is not total application cost.'
