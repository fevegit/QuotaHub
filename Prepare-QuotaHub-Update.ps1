# Explicit offline portable-update staging. Never stops or launches an application.
# The expected hash must come from a separately trusted source (not the ZIP).
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256,
    [string]$CurrentVersion,
    [ValidateSet('tray','native-preview')][string]$Channel,
    [switch]$VerifyOnly,
    [switch]$Activate,
    [string]$InstallRoot,
    [int]$ProcessId
)
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Use normal PowerShell, not administrator.' }
function Read-Version([string]$Value) {
    if ($Value -cnotmatch '^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$') { throw 'Invalid version; expected major.minor.patch.' }
    return [version]$Value
}
function Assert-PackageIdentity($Meta, [string]$RequiredChannel = '') {
    if ($Meta -isnot [PSCustomObject] -or
        ($Meta.schema -isnot [int] -and $Meta.schema -isnot [long]) -or $Meta.schema -ne 1 -or
        $Meta.product -isnot [string] -or $Meta.product -cne 'QuotaHub' -or
        $Meta.architecture -isnot [string] -or $Meta.architecture -cne 'windows-x64' -or
        $Meta.channel -isnot [string] -or $Meta.channel -cnotin @('tray','native-preview') -or
        $Meta.version -isnot [string]) { throw 'Invalid package identity.' }
    if ($RequiredChannel -and $Meta.channel -cne $RequiredChannel) { throw 'Incompatible package identity or channel.' }
}
# Bound actual decompression, including when verification does not create files.
function Read-BoundedEntry($Entry, [System.IO.Stream]$Destination = $null) {
    $inputStream = $Entry.Open()
    try {
        $buffer = New-Object byte[] 65536
        $count = 0L
        while (($n = $inputStream.Read($buffer,0,$buffer.Length)) -gt 0) {
            $count += $n
            if ($count -gt $Entry.Length) { throw 'Decompressed entry exceeds declared length.' }
            if ($null -ne $Destination) { $Destination.Write($buffer,0,$n) }
        }
        if ($count -ne $Entry.Length) { throw 'Decompressed entry length mismatch.' }
    } finally { $inputStream.Dispose() }
}
$localIdentity = Join-Path $PSScriptRoot 'package.json'
if (Test-Path -LiteralPath $localIdentity -PathType Leaf) {
    if ($CurrentVersion -or $Channel) { throw 'Installed package identity cannot be overridden.' }
    $local = Get-Content -LiteralPath $localIdentity -Raw | ConvertFrom-Json
    Assert-PackageIdentity $local
    $CurrentVersion = $local.version; $Channel = $local.channel
} elseif (-not $CurrentVersion -or -not $Channel) { throw 'Development verification requires -CurrentVersion and -Channel.' }
$current = Read-Version $CurrentVersion
$installPath = $null
if ($Activate) {
    if (-not $InstallRoot -or $ProcessId -le 0) { throw 'Activation requires the exact install root and current process ID.' }
    $installPath = [IO.Path]::GetFullPath($InstallRoot)
    if (-not (Test-Path -LiteralPath $installPath -PathType Container) -or -not (Test-Path -LiteralPath (Join-Path $installPath 'QuotaHub.exe') -PathType Leaf)) { throw 'The selected QuotaHub installation was not found.' }
    if ((Get-Item -LiteralPath $installPath).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'The installation root is a reparse point.' }
}
$path = (Resolve-Path -LiteralPath $Package).ProviderPath
if ([IO.Path]::GetExtension($path) -ine '.zip') { throw 'Only portable ZIP packages are supported.' }
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$files = @(
    'QuotaHub.exe','QuotaHubUpdater.exe','LICENSE','README.md','README.es.md','RELEASE_NOTES.md',
    'USER-README.txt','QuotaHub-source.zip','package.json','CONTRIBUTING.md','SECURITY.md',
    'THIRD_PARTY_NOTICES.md','Prepare-QuotaHub-Update.ps1','Start-QuotaHub-Ready.ps1',
    'Set-QuotaHub-Startup.ps1','Stop-QuotaHub-Xaml.ps1','scripts/Resolve-Codex.ps1',
    'docs/COMPATIBILITY.md','docs/DEPENDENCY-AUDIT.md','packaging/SECURITY-REVIEW.md',
    'res/quotahub.ico','res/publication-taskbar-candidates.png',
    'target/xaml-preview/candidate/run/QuotaHub-Xaml.exe'
)
if ($Channel -eq 'native-preview') { $files += @('Enable-QuotaHub-NativePreview.ps1','scripts/Get-QuotaHubSymbols.ps1','target/xaml-preview/candidate/host/QuotaHubTaskbarHostTest.exe','target/xaml-preview/candidate/host/QuotaHubExplorerXamlAdapter.dll') }
$allowed = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
$directories = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
[void]$directories.Add('QuotaHub/')
foreach ($f in $files) {
    $full = 'QuotaHub/' + $f; [void]$allowed.Add($full)
    $parts = $full.Split('/')
    for ($i = 1; $i -lt $parts.Length; $i++) { [void]$directories.Add(($parts[0..($i-1)] -join '/') + '/') }
}
$stream = $null; $zip = $null; $stage = $null; $complete = $false
try {
    # Hash and parse the same open file; deny concurrent write/delete sharing.
    $stream = [IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
    if ($stream.Length -le 0 -or $stream.Length -gt 64MB) { throw 'Package size outside preview limits.' }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') } finally { $sha.Dispose() }
    if ($actual -ine $ExpectedSha256) { throw 'Package SHA-256 mismatch.' }
    $stream.Position = 0
    $zip = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read,$true)
    if ($zip.Entries.Count -gt 64) { throw 'Too many archive entries.' }
    $seen = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $total = 0L; $identity = $null
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName.Replace('\','/')
        if (-not $seen.Add($name)) { throw "Duplicate archive entry: $name" }
        # Reject Unix links/special files and Windows reparse points; create regular files only.
        $kind = ($entry.ExternalAttributes -shr 16) -band 0xF000
        if ($kind -notin @(0,0x8000,0x4000) -or ($entry.ExternalAttributes -band 0x400)) { throw 'Unsupported archive entry type.' }
        if ($directories.Contains($name)) {
            if ($entry.Length -ne 0) { throw 'Nonempty directory entry.' }; continue
        }
        if (-not $allowed.Contains($name) -or $kind -eq 0x4000) { throw "Unexpected archive entry: $name" }
        if ($entry.Length -le 0 -or $entry.Length -gt 32MB) { throw 'Entry size outside preview limits.' }
        $total += $entry.Length
        if ($total -gt 64MB) { throw 'Uncompressed size outside preview limits.' }
        if ($name -ieq 'QuotaHub/package.json') { $identity = $entry }
    }
    foreach ($name in $allowed) { if (-not $seen.Contains($name)) { throw "Missing archive entry: $name" } }
    if ($null -eq $identity -or $identity.Length -gt 4096) { throw 'Missing or oversized package identity.' }
    $identityBytes = [IO.MemoryStream]::new()
    try {
        Read-BoundedEntry $identity $identityBytes
        $utf8 = [Text.UTF8Encoding]::new($false,$true)
        $meta = $utf8.GetString($identityBytes.ToArray()) | ConvertFrom-Json
    } finally { $identityBytes.Dispose() }
    Assert-PackageIdentity $meta $Channel
    $next = Read-Version $meta.version
    if ($next -le $current) { throw 'Package is not newer than current version.' }
    # A matching digest authenticates nothing by itself. Check actual entry
    # streams too, without extracting anything in VerifyOnly mode.
    if ($VerifyOnly) {
        foreach ($entry in $zip.Entries) {
            if (-not $directories.Contains($entry.FullName.Replace('\','/'))) { Read-BoundedEntry $entry }
        }
        Write-Host "PASS: SHA-256, package layout, bounded decompression, channel $Channel, version $current -> $next. Nothing changed."
        return
    }
    $base = Join-Path $env:LOCALAPPDATA 'QuotaHub-UpdateStaging'
    $baseItem = New-Item -ItemType Directory -Path $base -Force
    if ($baseItem.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Staging root is a reparse point.' }
    $candidate = Join-Path $base "$next-$Channel-$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $candidate -ErrorAction Stop
    $stage = $candidate
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName.Replace('\','/')
        if ($directories.Contains($name)) { continue }
        # The allowlist fixes all destination paths. Never overwrite existing files.
        $dest = Join-Path $stage ($name.Replace('/','\'))
        $null = New-Item -ItemType Directory -Path ([IO.Path]::GetDirectoryName($dest)) -Force
        $outputStream = [IO.File]::Open($dest,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { Read-BoundedEntry $entry $outputStream } finally { $outputStream.Dispose() }
    }
    $complete = $true
    if ($Activate) { Write-Host "PASS: Staged $next ($Channel) after signature/hash checks. The detached updater will manage shutdown and activation." }
    else { Write-Host "PASS: Staged $next ($Channel). Existing installation, settings and processes unchanged." }
    Write-Host "Candidate: $(Join-Path $stage 'QuotaHub')"
    if ($Activate) {
        $payload = Join-Path $stage 'QuotaHub'
        $updater = Join-Path $payload 'QuotaHubUpdater.exe'
        if (-not (Test-Path -LiteralPath $updater -PathType Leaf)) { throw 'Verified update is missing its detached updater.' }
        $arguments = @('--apply', ('"' + $payload + '"'), ('"' + $installPath + '"'), [string]$ProcessId)
        $updateProcess = Start-Process -FilePath $updater -ArgumentList $arguments -WorkingDirectory ([IO.Path]::GetTempPath()) -WindowStyle Hidden -PassThru
        if ($updateProcess.WaitForExit(1200)) { throw "Detached updater exited before handoff (code $($updateProcess.ExitCode))." }
        Write-Host 'PASS: Detached updater started. QuotaHub will close itself after this operation returns.'
    } else {
        Write-Host 'No launch or shortcut changes. Review the candidate before switching manually.'
    }
} finally {
    if ($zip) { $zip.Dispose() }; if ($stream) { $stream.Dispose() }
    if ($stage -and -not $complete) { Remove-Item -LiteralPath $stage -Recurse -Force }
}
