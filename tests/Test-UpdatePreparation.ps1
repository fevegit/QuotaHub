# Maintainer smoke test for a real freshly built portable package. Does not launch or stage it.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Package,[Parameter(Mandatory)][ValidateSet('tray','native-preview')][string]$Channel)
$ErrorActionPreference = 'Stop'
$script = Join-Path (Split-Path -Parent $PSScriptRoot) 'Prepare-QuotaHub-Update.ps1'
$hash = (Get-FileHash -LiteralPath $Package -Algorithm SHA256).Hash
Add-Type -AssemblyName System.IO.Compression
$packageStream = [IO.File]::OpenRead((Resolve-Path -LiteralPath $Package).ProviderPath)
try {
    $packageArchive = [IO.Compression.ZipArchive]::new($packageStream,[IO.Compression.ZipArchiveMode]::Read,$true)
    try {
        $identityEntry = $packageArchive.GetEntry('QuotaHub/package.json')
        if ($null -eq $identityEntry) { throw 'Package identity entry missing.' }
        $identityReader = [IO.StreamReader]::new($identityEntry.Open())
        try { $packageVersion = [version](($identityReader.ReadToEnd() | ConvertFrom-Json).version) } finally { $identityReader.Dispose() }
    } finally { $packageArchive.Dispose() }
} finally { $packageStream.Dispose() }
if ($packageVersion.Build -gt 0) { $older = "$($packageVersion.Major).$($packageVersion.Minor).$($packageVersion.Build - 1)" }
elseif ($packageVersion.Minor -gt 0) { $older = "$($packageVersion.Major).$($packageVersion.Minor - 1).0" }
elseif ($packageVersion.Major -gt 0) { $older = "$($packageVersion.Major - 1).0.0" }
else { throw 'The update fixture needs a version newer than 0.0.0.' }
if ($packageVersion.Build -lt 999999999) { $newer = "$($packageVersion.Major).$($packageVersion.Minor).$($packageVersion.Build + 1)" }
elseif ($packageVersion.Minor -lt 999999999) { $newer = "$($packageVersion.Major).$($packageVersion.Minor + 1).0" }
else { throw 'Cannot create a bounded newer-version fixture.' }
function Expect-Rejection([string]$Label,[string]$Reason,[scriptblock]$Action) {
    try { & $Action } catch { if ($_.Exception.Message -notlike "*$Reason*") { throw }; Write-Host "PASS: $Label"; return }
    throw "Expected rejection: $Label"
}
& $script -Package $Package -ExpectedSha256 $hash -CurrentVersion $older -Channel $Channel -VerifyOnly
$badHash = if ($hash[0] -eq '0') { '1' + $hash.Substring(1) } else { '0' + $hash.Substring(1) }
Expect-Rejection 'Wrong digest' 'SHA-256 mismatch' { & $script -Package $Package -ExpectedSha256 $badHash -CurrentVersion '0.41.0' -Channel $Channel -VerifyOnly }
Expect-Rejection 'Same version' 'not newer' { & $script -Package $Package -ExpectedSha256 $hash -CurrentVersion $packageVersion.ToString() -Channel $Channel -VerifyOnly }
Expect-Rejection 'Downgrade' 'not newer' { & $script -Package $Package -ExpectedSha256 $hash -CurrentVersion $newer -Channel $Channel -VerifyOnly }
$other = if ($Channel -eq 'tray') { 'native-preview' } else { 'tray' }
Expect-Rejection 'Different channel' 'archive entry' { & $script -Package $Package -ExpectedSha256 $hash -CurrentVersion '0.41.0' -Channel $other -VerifyOnly }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('QuotaHub-test-' + [guid]::NewGuid().ToString('N') + '.zip')
try {
    [IO.File]::Copy((Resolve-Path -LiteralPath $Package).ProviderPath,$fixture,$false)
    $archive = [IO.Compression.ZipFile]::Open($fixture,[IO.Compression.ZipArchiveMode]::Update)
    try { $null = $archive.CreateEntry('QuotaHub/../unexpected.exe') } finally { $archive.Dispose() }
    $fixtureHash = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash
Expect-Rejection 'Traversal even with matching test digest' 'Unexpected archive entry' { & $script -Package $fixture -ExpectedSha256 $fixtureHash -CurrentVersion $older -Channel $Channel -VerifyOnly }
} finally { if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Force } }
# Negative fixtures use fresh temporary copies and their matching test digests.
# A matching hash alone must not permit unexpected archive structures.
function Test-MutatedPackage([string]$Label,[string]$Reason,[scriptblock]$Mutation) {
    $fixture = Join-Path ([IO.Path]::GetTempPath()) ('QuotaHub-test-' + [guid]::NewGuid().ToString('N') + '.zip')
    try {
        [IO.File]::Copy((Resolve-Path -LiteralPath $Package).ProviderPath,$fixture,$false)
        $archive = [IO.Compression.ZipFile]::Open($fixture,[IO.Compression.ZipArchiveMode]::Update)
        try { & $Mutation $archive } finally { $archive.Dispose() }
        $fixtureHash = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash
        Expect-Rejection $Label $Reason { & $script -Package $fixture -ExpectedSha256 $fixtureHash -CurrentVersion $older -Channel $Channel -VerifyOnly }
    } finally { if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Force } }
}
function Find-TestEntry($Archive,[string]$Name) {
    $entry = $Archive.Entries | Where-Object { $_.FullName.Replace('\','/') -ieq $Name } | Select-Object -First 1
    if ($null -eq $entry) { throw "Fixture entry missing: $Name" }
    return $entry
}
Test-MutatedPackage 'Case-insensitive duplicate' 'Duplicate archive entry' {
    param($archive)
    $duplicate = $archive.CreateEntry('quotahub/license')
    # Use a nonempty entry so rejection specifically tests the duplicate rule.
    $writer = [IO.StreamWriter]::new($duplicate.Open())
    try { $writer.Write('duplicate') } finally { $writer.Dispose() }
}
Test-MutatedPackage 'Missing required file' 'Missing archive entry' {
    param($archive)
    (Find-TestEntry $archive 'QuotaHub/LICENSE').Delete()
}
Test-MutatedPackage 'Reparse-point attribute' 'Unsupported archive entry type' {
    param($archive)
    $entry = Find-TestEntry $archive 'QuotaHub/LICENSE'
    $entry.ExternalAttributes = $entry.ExternalAttributes -bor 0x400
}
Test-MutatedPackage 'Empty required file' 'Entry size outside preview limits' {
    param($archive)
    $entry = Find-TestEntry $archive 'QuotaHub/LICENSE'
    $stream = $entry.Open()
    try { $stream.SetLength(0) } finally { $stream.Dispose() }
}
Test-MutatedPackage 'String schema instead of integer' 'Invalid package identity' {
    param($archive)
    $entry = Find-TestEntry $archive 'QuotaHub/package.json'
    $stream = $entry.Open()
    try {
        $reader = [IO.StreamReader]::new($stream,[Text.Encoding]::UTF8,$true,1024,$true)
        try { $meta = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        $meta.schema = '1'
        $bytes = [Text.Encoding]::UTF8.GetBytes(($meta | ConvertTo-Json -Compress))
        $stream.SetLength(0); $stream.Position = 0
        $stream.Write($bytes,0,$bytes.Length)
    } finally { $stream.Dispose() }
}
Write-Host 'PASS: Eleven offline update validation cases; no installed files changed.' 
