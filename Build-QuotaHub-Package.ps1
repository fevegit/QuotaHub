# Maintainer-only packaging; never starts QuotaHub, touches Explorer or installs tools.
[CmdletBinding()]
param([string]$OutputDirectory, [string]$InnoCompiler, [switch]$NativePreview, [string]$PdbPath)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$version = '0.45.0'
$sourceCommit = (git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Could not identify source commit.' }
$target = 'x86_64-pc-windows-msvc'
$suffix = if ($NativePreview) { '-native-preview' } else { '' }
if ($NativePreview) {
    if (-not $PdbPath) { throw 'Native preview requires an explicit matching local -PdbPath.' }
    $PdbPath = (Resolve-Path -LiteralPath $PdbPath).Path
    if ((Get-FileHash -LiteralPath $PdbPath -Algorithm SHA256).Hash -ne '8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D') { throw 'PDB hash mismatch.' }
} elseif ($PdbPath) { throw '-PdbPath is only used with -NativePreview.' }
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root "dist\$version$suffix" }
$out = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $out) { throw "Output exists: $out. Choose a fresh -OutputDirectory." }
if ($InnoCompiler) {
    $InnoCompiler = (Resolve-Path -LiteralPath $InnoCompiler).Path
    if ([IO.Path]::GetFileName($InnoCompiler) -ine 'ISCC.exe') { throw 'Specify the trusted Inno Setup ISCC.exe compiler.' }
}
Push-Location -LiteralPath $root
try {
    # Native mode is explicitly requested; its installer includes the native payload and tray fallback.
    $features = @()
    if ($NativePreview) { $features += @("--features", "experimental-xaml") }
    # Release binaries must not carry the maintainer's profile or checkout paths.
    # Encoded flags replace .cargo/config.toml rustflags, so the static CRT is repeated here.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','target-feature=+crt-static',"--remap-path-prefix=$cargoHome=cargo","--remap-path-prefix=$rustupHome=rustup","--remap-path-prefix=$root=quotahub") -join [char]0x1f
    cargo test --target $target @features
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
    cargo build --release --bins --locked --target $target @features
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    foreach ($exe in Get-ChildItem (Join-Path $root "target\$target\release") -Filter 'quotahub*.exe') {
        if ([IO.File]::ReadAllText($exe.FullName, [Text.Encoding]::Latin1).Contains($env:USERPROFILE)) { throw "Personal path embedded in $($exe.Name)." }
    }
    $metadata = cargo metadata --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $bin = Join-Path $metadata.target_directory "$target\release"
    $payload = Join-Path $out 'QuotaHub'
    $scripts = Join-Path $payload 'scripts'
    New-Item -ItemType Directory -Path $scripts -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $bin 'quotahub-launcher.exe') -Destination (Join-Path $payload 'QuotaHub.exe')
    Copy-Item -LiteralPath (Join-Path $bin 'quotahub-updater.exe') -Destination (Join-Path $payload 'QuotaHubUpdater.exe')
    $run = Join-Path $payload 'target\xaml-preview\candidate\run'
    New-Item -ItemType Directory -Path $run -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $bin 'quotahub.exe') -Destination (Join-Path $run 'QuotaHub-Xaml.exe')
    $resPayload = Join-Path $payload 'res'
New-Item -ItemType Directory -Path $resPayload -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'res\quotahub.ico') -Destination $resPayload
    Copy-Item -LiteralPath (Join-Path $root 'res\publication-taskbar-candidates.png') -Destination $resPayload
    foreach ($name in @('LICENSE','README.md','README.es.md','RELEASE_NOTES.md','Start-QuotaHub-Ready.ps1','Set-QuotaHub-Startup.ps1','Stop-QuotaHub-Xaml.ps1','Prepare-QuotaHub-Update.ps1')) {
        Copy-Item -LiteralPath (Join-Path $root $name) -Destination $payload
    }
    # A README proposal awaiting approval takes the place of the published one.
    foreach ($pair in @(@('README.next.md','README.md'),@('README.next.es.md','README.es.md'))) {
        $next = Join-Path $root $pair[0]
        if (Test-Path -LiteralPath $next) { Copy-Item -LiteralPath $next -Destination (Join-Path $payload $pair[1]) -Force }
    }
    Copy-Item -LiteralPath (Join-Path $root 'CHANGELOG.md') -Destination $payload
    Copy-Item -LiteralPath (Join-Path $root 'scripts\Resolve-Codex.ps1') -Destination $scripts
    Copy-Item -LiteralPath (Join-Path $root 'packaging\USER-README.txt') -Destination $payload
    foreach ($name in @('SECURITY.md','THIRD_PARTY_NOTICES.md','CONTRIBUTING.md')) {
        Copy-Item -LiteralPath (Join-Path $root $name) -Destination $payload
    }
    $docsPayload = Join-Path $payload 'docs'
    New-Item -ItemType Directory -Path $docsPayload | Out-Null
    foreach ($name in @('COMPATIBILITY.md','DEPENDENCY-AUDIT.md','RESET-ALERTS.md','THIRD-PARTY-LICENSES.txt','media')) {
        Copy-Item -LiteralPath (Join-Path $root "docs\$name") -Destination $docsPayload -Recurse
    }
    $packagingPayload = Join-Path $payload 'packaging'
    New-Item -ItemType Directory -Path $packagingPayload | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'packaging\SECURITY-REVIEW.md') -Destination $packagingPayload
    if ($NativePreview) {
        Copy-Item -LiteralPath (Join-Path $root 'scripts\Get-QuotaHubSymbols.ps1') -Destination $scripts
        $hostStage = Join-Path $out 'native-build'
        & "$root\scripts\Build-ExperimentalXaml.ps1" -PdbPath $PdbPath -OutputDirectory $hostStage
        $hostPayload = Join-Path $payload 'target\xaml-preview\candidate\host'
        New-Item -ItemType Directory -Path $hostPayload | Out-Null
        foreach ($name in @('QuotaHubExplorerXamlAdapter.dll','QuotaHubTaskbarHostTest.exe')) {
            Copy-Item -LiteralPath (Join-Path $hostStage $name) -Destination $hostPayload
        }
        Copy-Item -LiteralPath (Join-Path $root 'Enable-QuotaHub-NativePreview.ps1') -Destination $payload
        Copy-Item -LiteralPath (Join-Path $root 'packaging\NATIVE-README.txt') -Destination (Join-Path $payload 'USER-README.txt') -Force
        # The local PDB stays in maintainer-only build staging; only the adapter
        # DLL and host executable above enter the payload.
    }
    $channel = if ($NativePreview) { 'native-preview' } else { 'tray' }
    [ordered]@{ schema = 1; product = 'QuotaHub'; version = $version; sourceCommit = $sourceCommit; channel = $channel; architecture = 'windows-x64'; remoteUpdatesEnabled = $false } | ConvertTo-Json -Compress | Set-Content -LiteralPath (Join-Path $payload 'package.json') -Encoding ascii
    # Include corresponding source, license and exact resolved Cargo dependencies list.
    # Explicit allowlist: never include local history, build logs, PDBs, target or .git.
    $source = Join-Path $out 'source-stage'
    New-Item -ItemType Directory -Path $source | Out-Null
    foreach ($name in @('.cargo','.github','src','res','scripts','tests','packaging','docs','Cargo.toml','Cargo.lock','build.rs','LICENSE','README.md','README.es.md','RELEASE_NOTES.md','THIRD_PARTY_NOTICES.md','CONTRIBUTING.md','SECURITY.md','CODE_OF_CONDUCT.md','CHANGELOG.md','README.next.md','README.next.es.md','.gitignore','Build-QuotaHub-Package.ps1','Prepare-QuotaHub-Update.ps1','Enable-QuotaHub-NativePreview.ps1','Start-QuotaHub-Ready.ps1','Set-QuotaHub-Startup.ps1','Stop-QuotaHub-Xaml.ps1','Start-QuotaHub-Xaml.ps1','Start-QuotaHub.ps1','Measure-QuotaHub.ps1','Measure-QuotaHub-Refresh.ps1','Compare-QuotaHub-Quota.ps1')) {
        Copy-Item -LiteralPath (Join-Path $root $name) -Destination $source -Recurse
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    # Copy only public relay files; never include local configuration or databases.
    $relay = Join-Path $source 'reset-service'
    New-Item -ItemType Directory -Path $relay | Out-Null
    foreach ($name in @('mirror.py','test_mirror.py','classifier.py','service.py','config.example.json','quotahub-reset.service','README.md','rollback.sh','test_service.py','test_delivery.py','sysnote.py','test_sysnote.py','test_lifecycle.py','test_mobile.py')) {
        Copy-Item -LiteralPath (Join-Path $root "reset-service/$name") -Destination $relay
    }
    [IO.Compression.ZipFile]::CreateFromDirectory($source,(Join-Path $payload 'QuotaHub-source.zip'))
    $zip = Join-Path $out "QuotaHub-$version-windows-x64$suffix-portable.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($payload,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
    $artifacts = @($zip)
    if ($InnoCompiler) {
        $iss = Join-Path $out 'QuotaHub.iss'
        Copy-Item -LiteralPath (Join-Path $root 'packaging\QuotaHub.iss') -Destination $iss
        & $InnoCompiler $iss
        if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed. Portable ZIP is still available.' }
        $setup = Join-Path $out "QuotaHub-$version-windows-x64-native-preview-setup.exe"
        if (-not (Test-Path -LiteralPath $setup -PathType Leaf)) { throw 'Installer output missing.' }
        $artifacts += $setup
    }
    $artifacts | ForEach-Object { $hash = (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant(); "$hash  $([IO.Path]::GetFileName($_))" } | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
    Write-Host "Package(s) created in $out. No application started."
} finally { Pop-Location }
