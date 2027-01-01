//! "Check for updates" and the version list: asks GitHub for this project's releases, and on
//! request downloads a release's setup, verifies it and starts it.
//!
//! Integrity rules (nothing unverified is ever started):
//!  * every release asset must come from `https://github.com/<REPO>/releases/download/`, and
//!    every redirect must stay on HTTPS and on GitHub's own hosts;
//!  * the release must have SHA256SUMS.txt listing the setup, and the setup's SHA-256 must match;
//!  * a release-signing public key must be configured in the build, and SHA256SUMS.txt must carry
//!    a valid ECDSA P-256 signature (SHA256SUMS.txt.sig) made with the matching private key;
//!    builds without a key refuse remote updates. Checksums from the same place as the file only
//!    catch a broken download; the signature also catches a release someone else uploaded;
//!  * the downloaded file stays open, with writing and deleting denied, from the hash check until
//!    the setup has started, so it cannot be swapped in between.
//!
//! Uses WinHTTP (part of Windows, loaded only when the user checks) and BCrypt.
use std::ffi::c_void;
use std::path::PathBuf;

use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::core::{HSTRING, PCWSTR};

/// GitHub repository the updates come from (owner/name).
pub const REPO: &str = match option_env!("QUOTAHUB_RELEASE_REPO") {
    Some(value) => value,
    None => "fevegit/QuotaHub",
};
/// Keep all remote release access off until the official project repository and trust key are set.
pub const UPDATES_ENABLED: bool = false;
/// Only the exact versioned x64 QuotaHub setup is accepted as an update asset.

/// Maximum response size accepted.
const MAX_BODY: usize = 64 * 1024 * 1024;
/// Public key (X || Y, 64 bytes, hex) of the release-signing key, set at build time from
/// `release-signing.pub`. Missing key: remote update verification refuses the release.
const RELEASE_KEY_HEX: Option<&str> = option_env!("QUOTAHUB_RELEASE_KEY");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// "1.1" (tag without the leading v)
    pub version: String,
    pub setup_name: String,
    pub setup_url: String,
    pub sums_url: Option<String>,
    pub sig_url: Option<String>,
    pub page_url: String,
    /// Published as a pre-release on GitHub.
    pub prerelease: bool,
}

#[derive(Clone, Debug)]
pub enum Check {
    UpToDate { latest: String },
    Available(Release),
    Failed(String),
}

/// Asks GitHub for the latest release and compares it with this build. Blocking (a second or so).
pub fn check() -> Check {
    if !UPDATES_ENABLED {
        return Check::Failed(
            "Remote updates are disabled until the official repository is configured.".into(),
        );
    }
    match latest_release() {
        Ok(r) if version_cmp(&r.version, env!("CARGO_PKG_VERSION")).is_gt() => Check::Available(r),
        Ok(r) => Check::UpToDate { latest: r.version },
        Err(e) => Check::Failed(e),
    }
}

fn latest_release() -> Result<Release, String> {
    let body = http_get(&format!(
        "https://api.github.com/repos/{REPO}/releases/latest"
    ))?;
    parse_release(&String::from_utf8_lossy(&body))
        .ok_or_else(|| "unexpected answer from GitHub".into())
}

/// Every release that has a setup, newest first (for installing a chosen, also older, version).
pub fn list_releases() -> Result<Vec<Release>, String> {
    if !UPDATES_ENABLED {
        return Err(
            "Remote updates are disabled until the official repository is configured.".into(),
        );
    }
    let body = http_get(&format!(
        "https://api.github.com/repos/{REPO}/releases?per_page=50"
    ))?;
    let text = String::from_utf8_lossy(&body);
    let mut out: Vec<Release> = split_objects(&text)
        .iter()
        .filter_map(|o| parse_release(o))
        .collect();
    out.sort_by(|a, b| version_cmp(&b.version, &a.version));
    out.dedup_by(|a, b| a.version == b.version);
    Ok(out)
}

/// The top-level objects of a JSON array (`[{...}, {...}]`), as text. Strings are skipped, so
/// braces inside release notes do not confuse it.
fn split_objects(json: &str) -> Vec<&str> {
    let b = json.as_bytes();
    let (mut out, mut depth, mut start, mut in_str, mut esc) =
        (Vec::new(), 0i32, 0usize, false, false);
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            match c {
                _ if esc => esc = false,
                b'\\' => esc = true,
                b'"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(&json[start..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

/// Picks the fields needed from GitHub's release JSON (a tiny scanner instead of a JSON library,
/// which would make the program several times larger). Asset URLs from anywhere but this
/// repository's release downloads are ignored.
fn parse_release(json: &str) -> Option<Release> {
    let tag = json_string(json, "tag_name")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() || !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let page_url = json_string(json, "html_url")
        .filter(|u| u.starts_with(&format!("https://github.com/{REPO}/releases/")))
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/latest"));
    let urls: Vec<String> = json_strings(json, "browser_download_url")
        .into_iter()
        .filter(|u| is_release_asset(u))
        .collect();
    let setup_name = format!("QuotaHub-{version}-windows-x64-setup.exe");
    let setup_url = urls.iter().find(|u| file_name(u) == setup_name)?.clone();
    let sums_url = urls
        .iter()
        .find(|u| file_name(u) == "SHA256SUMS.txt")
        .cloned();
    let sig_url = urls
        .iter()
        .find(|u| file_name(u) == "SHA256SUMS.txt.sig")
        .cloned();
    let prerelease = json.contains("\"prerelease\": true") || json.contains("\"prerelease\":true");
    Some(Release {
        version,
        setup_name: file_name(&setup_url).to_string(),
        setup_url,
        sums_url,
        sig_url,
        page_url,
        prerelease,
    })
}

/// A download URL of one of this repository's releases (no other host, path or scheme).
pub fn is_release_asset(url: &str) -> bool {
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    url.strip_prefix(&prefix).is_some_and(|rest| {
        let parts: Vec<&str> = rest.split('/').collect();
        parts.len() == 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && *p != "." && *p != "..")
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-/+".contains(c))
    })
}

fn file_name(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

/// All string values of `"key": "value"` in `json` (no escapes are expected in these values).
fn json_strings(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\"");
    let mut out = Vec::new();
    let mut rest = json;
    while let Some(i) = rest.find(&pat) {
        rest = &rest[i + pat.len()..];
        let after = rest.trim_start();
        let Some(after) = after.strip_prefix(':') else {
            continue;
        };
        let after = after.trim_start();
        let Some(after) = after.strip_prefix('"') else {
            continue;
        };
        if let Some(end) = after.find('"') {
            out.push(after[..end].to_string());
        }
    }
    out
}

fn json_string(json: &str, key: &str) -> Option<String> {
    json_strings(json, key).into_iter().next()
}

/// The expected SHA-256 (lower-case hex) of `name` in a SHA256SUMS.txt.
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?, it.next()?.trim_start_matches('*')))
        })
        .find(|(_, n)| *n == name)
        .map(|(h, _)| h.to_lowercase())
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A verified setup on disk, kept open (other processes may read it, nobody may change or
/// delete it) until `start` ran it.
#[derive(Debug)]
pub struct Verified {
    pub path: PathBuf,
    _lock: std::fs::File,
}

/// A local package authenticated by a separately signed, canonical manifest.
/// The archive is held open with write/delete sharing denied until activation starts.
#[derive(Debug)]
pub struct VerifiedLocalPackage {
    pub path: PathBuf,
    pub version: String,
    pub channel: String,
    pub sha256: String,
    _lock: std::fs::File,
}

/// Manifest format is intentionally small and canonical (UTF-8, LF-separated key=value lines):
/// schema=1, product=QuotaHub, version=x.y.z, channel=tray|native-preview,
/// architecture=windows-x64, package=<basename>.zip, sha256=<64 hex chars>.
pub fn verify_local_manifest(manifest_path: &std::path::Path) -> Result<VerifiedLocalPackage, String> {
    let key = release_key().ok_or("this build has no configured update trust key")?;
    let channel = if cfg!(feature = "experimental-xaml") { "native-preview" } else { "tray" };
    verify_local_manifest_with_key(manifest_path, &key, env!("CARGO_PKG_VERSION"), Some(channel))
}

fn verify_local_manifest_with_key(
    manifest_path: &std::path::Path,
    key: &[u8; 64],
    current_version: &str,
    expected_channel: Option<&str>,
) -> Result<VerifiedLocalPackage, String> {
    let metadata = std::fs::metadata(manifest_path).map_err(|e| format!("cannot read manifest: {e}"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 4096 {
        return Err("manifest size is outside limits".into());
    }
    let manifest = std::fs::read(manifest_path).map_err(|e| format!("cannot read manifest: {e}"))?;
    let text = std::str::from_utf8(&manifest).map_err(|_| "manifest is not UTF-8")?;
    if text.contains('\r') || !text.ends_with('\n') {
        return Err("manifest must use canonical LF lines and end with LF".into());
    }
    let fields = parse_local_manifest(text)?;
    if fields.get("schema").map(String::as_str) != Some("1")
        || fields.get("product").map(String::as_str) != Some("QuotaHub")
        || fields.get("architecture").map(String::as_str) != Some("windows-x64")
    {
        return Err("manifest identity does not match QuotaHub windows-x64".into());
    }
    let version = fields.get("version").cloned().ok_or("manifest has no version")?;
    if !valid_version(&version) || !version_cmp(&version, current_version).is_gt() {
        return Err("manifest version is invalid or not newer".into());
    }
    let channel = fields.get("channel").cloned().ok_or("manifest has no channel")?;
    if !matches!(channel.as_str(), "tray" | "native-preview")
        || expected_channel.is_some_and(|expected| expected != channel)
    {
        return Err("manifest channel is incompatible".into());
    }
    let filename = fields.get("package").ok_or("manifest has no package")?;
    if filename.len() > 160
        || !filename.ends_with(".zip")
        || filename.contains(['/', '\\', ':'])
        || !filename.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err("manifest package name is not a safe ZIP basename".into());
    }
    let expected = fields.get("sha256").ok_or("manifest has no SHA-256")?.to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("manifest SHA-256 is malformed".into());
    }
    let signature_path = manifest_path.with_extension("sig");
    let signature_meta = std::fs::symlink_metadata(&signature_path).map_err(|e| format!("cannot inspect manifest signature: {e}"))?;
    if !signature_meta.is_file() || signature_meta.file_type().is_symlink() || signature_meta.len() > 4096 {
        return Err("manifest signature file is invalid or oversized".into());
    }
    let signature_raw = std::fs::read(&signature_path).map_err(|e| format!("cannot read manifest signature: {e}"))?;
    let signature = decode_sig(&signature_raw).ok_or("manifest signature is malformed")?;
    if !verify_signature(&manifest, &signature, key) {
        return Err("manifest signature is invalid".into());
    }
    let package_path = manifest_path.parent().ok_or("manifest has no parent directory")?.join(filename);
    let package_meta = std::fs::symlink_metadata(&package_path).map_err(|e| format!("cannot inspect package: {e}"))?;
    if !package_meta.is_file() || package_meta.file_type().is_symlink() || package_meta.len() == 0 || package_meta.len() > MAX_BODY as u64 {
        return Err("update package is invalid or outside size limits".into());
    }
    let mut package = open_locked(&package_path).map_err(|e| format!("cannot lock package: {e}"))?;
    let length = package.metadata().map_err(|e| e.to_string())?.len();
    if length == 0 || length > MAX_BODY as u64 {
        return Err("package size is outside limits".into());
    }
    use std::io::Read;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = package.read(&mut buffer).map_err(|e| format!("cannot hash package: {e}"))?;
        if n == 0 { break; }
        use sha2::Digest;
        hasher.update(&buffer[..n]);
    }
    use sha2::Digest;
    let actual = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual != expected { return Err("package SHA-256 does not match signed manifest".into()); }
    Ok(VerifiedLocalPackage { path: package_path, version, channel, sha256: expected, _lock: package })
}

fn parse_local_manifest(text: &str) -> Result<std::collections::BTreeMap<String, String>, String> {
    let required = ["schema", "product", "version", "channel", "architecture", "package", "sha256"];
    let mut fields = std::collections::BTreeMap::new();
    for line in text.lines() {
        let (key, value) = line.split_once('=').ok_or("manifest contains a malformed line")?;
        if !required.contains(&key) || value.is_empty() || value.trim() != value || fields.insert(key.to_string(), value.to_string()).is_some() {
            return Err("manifest has an unknown, empty, or duplicate field".into());
        }
    }
    if fields.len() != required.len() || required.iter().any(|key| !fields.contains_key(*key)) {
        return Err("manifest is missing required fields".into());
    }
    Ok(fields)
}

fn valid_version(value: &str) -> bool {
    let mut parts = value.split('.');
    let valid = |part: &str| !part.is_empty() && part.len() <= 9 && (part == "0" || !part.starts_with('0')) && part.bytes().all(|c| c.is_ascii_digit());
    let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) else { return false };
    valid(a) && valid(b) && valid(c) && parts.next().is_none()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct UpdateJournal {
    schema: u32,
    install_root: PathBuf,
    backup_root: PathBuf,
    files: Vec<String>,
    previous_files: Vec<String>,
    phase: String,
}

struct UpdateLock { #[cfg(not(windows))] path: PathBuf, _file: std::fs::File }
#[cfg(not(windows))]
impl Drop for UpdateLock {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.path); }
}
fn acquire_update_lock(state_dir: &std::path::Path) -> Result<UpdateLock, String> {
    let path = state_dir.join("activation.lock");
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        // Keep the lock inode permanently. The kernel releases this exclusive handle even if
        // the updater crashes, so the next launch can recover an unfinished journal.
        std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(&path)
    };
    #[cfg(not(windows))]
    let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path);
    file.map(|file| UpdateLock {
        #[cfg(not(windows))]
        path,
        _file: file,
    })
        .map_err(|e| format!("another update or recovery is active: {e}"))
}

/// Applies an already authenticated and safely extracted payload. Only files in that payload are
/// changed; preferences and history live outside the installation root. A durable journal lets
/// the next process restore the prior files if activation was interrupted.
pub fn activate_staged_with_probe(
    staged_payload: &std::path::Path,
    install_root: &std::path::Path,
    mut health_probe: impl FnMut(&std::path::Path) -> bool,
) -> Result<(), String> {
    activate_staged_at(staged_payload, install_root, &update_state_dir(), &mut health_probe)
}

/// Entry used only by the separately staged updater helper. It waits for the exact old process,
/// starts the newly installed launcher with a one-time readiness marker, and commits only after
/// the tray process has created its window and remained alive.
pub fn apply_local_update_from_helper(
    staged_payload: &std::path::Path,
    install_root: &std::path::Path,
    previous_pid: u32,
) -> Result<(), String> {
    wait_for_process_exit(previous_pid)?;
    activate_staged_with_probe(staged_payload, install_root, |root| {
        let id = format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let state = update_state_dir();
        if std::fs::create_dir_all(&state).is_err() { return false; }
        let marker = state.join(format!("health-{id}.ready"));
        let exe = root.join("QuotaHub.exe");
        use std::os::windows::process::CommandExt;
        let Ok(mut child) = std::process::Command::new(&exe).args(["--update-health-check", marker.to_string_lossy().as_ref()])
            .creation_flags(0x08000000).spawn() else { return false; };
        let started = std::time::Instant::now();
        let mut ready = false;
        while started.elapsed() < std::time::Duration::from_secs(45) {
            if std::fs::read_to_string(&marker).is_ok_and(|s| s == "QuotaHub ready\n") { ready = true; break; }
            if child.try_wait().ok().flatten().is_some_and(|s| !s.success()) { break; }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if ready {
            // Confirm that the actual widget process, not only the quick-launch wrapper, holds
            // its instance mutex throughout a short stability window.
            let stable_since = std::time::Instant::now();
            while stable_since.elapsed() < std::time::Duration::from_secs(5) {
                if !tray_mutex_exists() { ready = false; break; }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        if !ready {
            let _ = std::process::Command::new(&exe).arg("--stop").creation_flags(0x08000000).status();
        }
        let _ = std::fs::remove_file(&marker);
        ready
    })
}

#[cfg(windows)]
fn wait_for_process_exit(pid: u32) -> Result<(), String> {
    use windows::{Win32::Foundation::WAIT_OBJECT_0, Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE}};
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(handle) => handle,
        Err(error) if error.code().0 == 0x8007_0057u32 as i32 => return Ok(()),
        Err(_) => return Err("cannot confirm that the previous QuotaHub process has exited".into()),
    };
    let result = unsafe { WaitForSingleObject(process, 180_000) };
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(process) };
    if result == WAIT_OBJECT_0 { Ok(()) } else { Err("timed out waiting for QuotaHub to close safely".into()) }
}

#[cfg(windows)]
fn tray_mutex_exists() -> bool {
    use windows::{core::w, Win32::Foundation::CloseHandle, Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE}};
    let Ok(mutex) = (unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\QuotaHub.Tray.Preview")) }) else { return false; };
    let _ = unsafe { CloseHandle(mutex) };
    true
}

fn activate_staged_at(
    staged_payload: &std::path::Path,
    install_root: &std::path::Path,
    state_dir: &std::path::Path,
    health_probe: &mut impl FnMut(&std::path::Path) -> bool,
) -> Result<(), String> {
    let stage = staged_payload.canonicalize().map_err(|e| format!("invalid staged payload: {e}"))?;
    let install = install_root.canonicalize().map_err(|e| format!("invalid install root: {e}"))?;
    if !stage.is_dir() || !install.is_dir() || stage == install {
        return Err("staging and installation paths are invalid".into());
    }
    let staged_files = collect_payload_files(&stage)?;
    if staged_files.is_empty() || !staged_files.iter().any(|p| p == "QuotaHub.exe") {
        return Err("staged update does not contain QuotaHub.exe".into());
    }
    std::fs::create_dir_all(state_dir).map_err(|e| format!("cannot prepare update state: {e}"))?;
    reject_reparse(state_dir)?;
    let _lock = acquire_update_lock(state_dir)?;
    let journal_path = state_dir.join("transaction.json");
    if journal_path.exists() { return Err("an unfinished update needs recovery before another activation".into()); }
    wait_for_files_unlocked(&install, &staged_files)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let id = format!("{}-{now}", std::process::id());
    let backup = state_dir.join(format!("backup-{id}"));
    std::fs::create_dir(&backup).map_err(|e| format!("cannot create rollback area: {e}"))?;
    let mut previous = Vec::new();
    for relative in &staged_files {
        let source = stage.join(relative);
        let meta = std::fs::symlink_metadata(&source).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.file_type().is_symlink() { return Err("staged payload contains a non-regular file".into()); }
        let destination = install.join(relative);
        if destination.exists() {
            reject_reparse(&destination)?;
            if !destination.is_file() { return Err("installation target is not a regular file".into()); }
            let backup_file = backup.join(relative);
            if let Some(parent) = backup_file.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            std::fs::copy(&destination, &backup_file).map_err(|e| format!("cannot preserve existing file: {e}"))?;
            previous.push(relative.clone());
        }
    }
    let mut journal = UpdateJournal { schema: 1, install_root: install.clone(), backup_root: backup.clone(), files: staged_files.clone(), previous_files: previous, phase: "activating".into() };
    write_journal(&journal_path, &journal)?;
    let result = (|| {
        for relative in &staged_files {
            let source = stage.join(relative);
            let destination = install.join(relative);
            if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("cannot create install folder: {e}"))?; }
            let temp = destination.with_extension(format!("update-{id}.tmp"));
            std::fs::copy(&source, &temp).map_err(|e| format!("cannot stage replacement: {e}"))?;
            atomic_replace(&temp, &destination)?;
        }
        if !health_probe(&install) { return Err("updated application failed its startup health check".into()); }
        journal.phase = "healthy".into();
        write_journal(&journal_path, &journal)?;
        Ok(())
    })();
    if let Err(error) = result {
        return match restore_journal(&journal) {
            Ok(()) => {
                let _ = std::fs::remove_file(&journal_path);
                let _ = std::fs::remove_dir_all(&backup);
                Err(error)
            }
            Err(e) => Err(format!("{error}; automatic rollback failed: {e}; recovery journal and backups were retained")),
        };
    }
    let _ = std::fs::remove_file(&journal_path);
    let _ = std::fs::remove_dir_all(&backup);
    Ok(())
}

/// Called before normal UI startup. A leftover activating journal means the previous update
/// process did not confirm health, so restore its exact prior file set before showing the widget.
pub fn recover_interrupted_update() -> Result<bool, String> {
    recover_at(&update_state_dir())
}

/// Called by the freshly launched tray process during activation. The marker is constrained to
/// the updater's state directory and created exclusively so stale files cannot pass the probe.
pub fn record_startup_health(marker: &std::path::Path) -> Result<(), String> {
    let state = update_state_dir();
    let parent = marker.parent().ok_or("health marker has no parent")?;
    let name = marker.file_name().and_then(|n| n.to_str()).ok_or("invalid health marker name")?;
    if !marker.is_absolute() || !name.starts_with("health-") || !name.ends_with(".ready")
        || parent.canonicalize().ok() != state.canonicalize().ok()
    { return Err("health marker is outside the update state directory".into()); }
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(marker)
        .map_err(|e| format!("cannot create startup health marker: {e}"))?;
    use std::io::Write;
    file.write_all(b"QuotaHub ready\n").map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

fn recover_at(state_dir: &std::path::Path) -> Result<bool, String> {
    let journal_path = state_dir.join("transaction.json");
    if !journal_path.exists() { return Ok(false); }
    let _lock = acquire_update_lock(state_dir)?;
    let bytes = std::fs::read(&journal_path).map_err(|e| format!("cannot read update journal: {e}"))?;
    if bytes.len() > 64 * 1024 { return Err("update journal exceeds limits".into()); }
    let journal: UpdateJournal = serde_json::from_slice(&bytes).map_err(|e| format!("invalid update journal: {e}"))?;
    if journal.schema != 1 || journal.files.len() > 64 || journal.install_root.parent().is_none()
        || journal.backup_root.parent() != Some(state_dir)
        || !matches!(journal.phase.as_str(), "activating" | "healthy")
        || journal.files.iter().any(|p| !safe_relative(std::path::Path::new(p)) || !allowed_payload_path(p))
        || journal.previous_files.iter().any(|p| !journal.files.contains(p)) {
        return Err("update journal identity is invalid".into());
    }
    reject_reparse(&journal.install_root)?;
    reject_reparse(&journal.backup_root)?;
    if journal.phase != "healthy" { restore_journal(&journal)?; }
    let _ = std::fs::remove_file(&journal_path);
    let _ = std::fs::remove_dir_all(&journal.backup_root);
    Ok(true)
}

fn restore_journal(journal: &UpdateJournal) -> Result<(), String> {
    wait_for_files_unlocked(&journal.install_root, &journal.files)?;
    for relative in &journal.files {
        let rel = std::path::Path::new(relative);
        if !safe_relative(rel) { return Err("unsafe path in update journal".into()); }
        let destination = journal.install_root.join(rel);
        let backup = journal.backup_root.join(rel);
        if journal.previous_files.iter().any(|p| p == relative) {
            let temp = destination.with_extension("rollback.tmp");
            if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            std::fs::copy(&backup, &temp).map_err(|e| format!("cannot restore prior file: {e}"))?;
            atomic_replace(&temp, &destination)?;
        } else if destination.exists() {
            std::fs::remove_file(&destination).map_err(|e| format!("cannot remove newly introduced file: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn wait_for_files_unlocked(root: &std::path::Path, files: &[String]) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let mut locked = false;
        for relative in files {
            let path = root.join(relative);
            if !path.exists() { continue; }
            match std::fs::OpenOptions::new().read(true).share_mode(0).open(&path) {
                Ok(file) => drop(file),
                Err(_) => { locked = true; break; }
            }
        }
        if !locked { return Ok(()); }
        if std::time::Instant::now() >= deadline {
            return Err("timed out waiting for QuotaHub and its taskbar host to release update files".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[cfg(not(windows))]
fn wait_for_files_unlocked(_root: &std::path::Path, _files: &[String]) -> Result<(), String> { Ok(()) }

fn collect_payload_files(root: &std::path::Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    let mut total = 0u64;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if meta.file_type().is_symlink() { return Err("staged payload contains a symbolic link".into()); }
            if meta.is_dir() { pending.push(path); continue; }
            if !meta.is_file() { return Err("staged payload contains a special file".into()); }
            let rel = path.strip_prefix(root).map_err(|_| "staged payload escaped its root")?;
            let rel_string = rel.to_string_lossy().replace('\\', "/");
            if !safe_relative(rel) || !allowed_payload_path(&rel_string) { return Err("staged payload contains an unsupported path".into()); }
            total = total.saturating_add(meta.len());
            if files.len() >= 64 || total > MAX_BODY as u64 { return Err("staged payload exceeds limits".into()); }
            files.push(rel_string);
        }
    }
    files.sort();
    Ok(files)
}

fn allowed_payload_path(path: &str) -> bool {
    matches!(path,
        "QuotaHub.exe" | "QuotaHubUpdater.exe" | "quotahub.ico" | "LICENSE" | "README.md" | "USER-README.txt" |
        "QuotaHub-source.zip" | "package.json" | "Start-QuotaHub-Ready.ps1" |
        "Set-QuotaHub-Startup.ps1" | "Stop-QuotaHub-Xaml.ps1" | "Prepare-QuotaHub-Update.ps1" |
        "Apply-QuotaHub-Update.ps1" | "scripts/Resolve-Codex.ps1" |
        "target/xaml-preview/candidate/run/QuotaHub-Xaml.exe" | "Enable-QuotaHub-NativePreview.ps1" |
        "scripts/Get-QuotaHubSymbols.ps1" | "target/xaml-preview/candidate/host/QuotaHubTaskbarHostTest.exe" |
        "target/xaml-preview/candidate/host/QuotaHubExplorerXamlAdapter.dll")
}

fn safe_relative(path: &std::path::Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn reject_reparse(path: &std::path::Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() { return Err("reparse point in update path".into()); }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return Err("reparse point in update path".into()); }
    }
    Ok(())
}

fn atomic_replace(source: &std::path::Path, destination: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)] {
        use std::os::windows::ffi::OsStrExt;
        use windows::{core::PCWSTR, Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH}};
        let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = destination.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }
            .map_err(|e| format!("atomic file replacement failed: {}", e.message()))?;
        Ok(())
    }
    #[cfg(not(windows))] {
        std::fs::rename(source, destination).map_err(|e| format!("atomic file replacement failed: {e}"))
    }
}

fn write_journal(path: &std::path::Path, journal: &UpdateJournal) -> Result<(), String> {
    let bytes = serde_json::to_vec(journal).map_err(|e| e.to_string())?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, bytes).map_err(|e| format!("cannot persist update journal: {e}"))?;
    if path.exists() { atomic_replace(&temp, path) } else { std::fs::rename(&temp, path).map_err(|e| format!("cannot publish update journal: {e}")) }
}

fn update_state_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("QuotaHub").join("UpdateState")
}

impl Verified {
    /// Starts the setup with `args`; the file lock is released once the process runs.
    pub fn start(self, args: &[&str], no_window: bool) -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new(&self.path);
        cmd.args(args);
        if no_window {
            cmd.creation_flags(0x0800_0000);
        }
        cmd.spawn().map(|_| ())
    }
}

/// Downloads the setup of `r`, verifies it (see the module notes) and returns it, locked, from a
/// new folder under %TEMP%.
pub fn download(r: &Release) -> Result<Verified, String> {
    if !is_release_asset(&r.setup_url) {
        return Err("the release's setup is not on this project's GitHub release page".into());
    }
    let sums_url = r.sums_url.as_ref().ok_or(
        "the release has no SHA256SUMS.txt, so the setup cannot be verified - it was not started",
    )?;
    if !UPDATES_ENABLED {
        return Err(
            "Remote updates are disabled until the official repository is configured.".into(),
        );
    }
    let sums_raw = http_get(sums_url)?;
    let key = release_key()
        .ok_or("no official release-signing key is configured; the update was not started")?;
    {
        let sig_url = r.sig_url.as_ref().ok_or(
            "the release is not signed (no SHA256SUMS.txt.sig) - the setup was not started",
        )?;
        let sig = http_get(sig_url)?;
        if !verify_signature(
            &sums_raw,
            &decode_sig(&sig).ok_or("the release signature is damaged")?,
            &key,
        ) {
            return Err("the release signature does not match this program's release key - the setup was not started".into());
        }
    }
    let sums = String::from_utf8_lossy(&sums_raw).to_string();
    let expected = expected_hash(&sums, &r.setup_name)
        .ok_or("the release's SHA256SUMS.txt does not list the setup")?;
    let data = http_get(&r.setup_url)?;
    let actual = sha256_hex(&data)?;
    if actual != expected {
        return Err(format!(
            "checksum mismatch (expected {expected}, got {actual}) - the setup was not started"
        ));
    }
    // A fresh folder per download (no fixed, guessable path).
    let dir = std::env::temp_dir().join(format!(
        "QuotaHub-Update-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&r.setup_name);
    std::fs::write(&path, &data).map_err(|e| e.to_string())?;
    // Lock it, then check what is on disk is still what was verified.
    let lock = open_locked(&path).map_err(|e| e.to_string())?;
    let on_disk = std::fs::read(&path).map_err(|e| e.to_string())?;
    if sha256_hex(&on_disk)? != expected {
        return Err("the saved setup changed after it was verified - it was not started".into());
    }
    Ok(Verified { path, _lock: lock })
}

/// Opens `path` for reading with only read sharing: no one can write, rename or delete it.
fn open_locked(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 /* FILE_SHARE_READ */)
        .open(path)
}

pub fn sha256(data: &[u8]) -> Result<[u8; 32], String> {
    let mut hash = [0u8; 32];
    let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) };
    if st.is_err() {
        return Err("SHA-256 failed".into());
    }
    Ok(hash)
}

pub fn sha256_hex(data: &[u8]) -> Result<String, String> {
    Ok(sha256(data)?.iter().map(|b| format!("{b:02x}")).collect())
}

// ---- release signatures ------------------------------------------------------------------------

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// The release-signing public key (X || Y) built into this program, if any.
pub fn release_key() -> Option<[u8; 64]> {
    RELEASE_KEY_HEX
        .and_then(hex_bytes)
        .and_then(|v| v.try_into().ok())
}

/// SHA256SUMS.txt.sig: the 64-byte signature (r || s), raw or as hex text.
fn decode_sig(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() == 64 {
        return Some(b.to_vec());
    }
    hex_bytes(std::str::from_utf8(b).ok()?).filter(|v| v.len() == 64)
}

/// Checks an ECDSA P-256 signature (r || s) of SHA-256(`data`) with public key X || Y.
pub fn verify_signature(data: &[u8], sig: &[u8], key: &[u8; 64]) -> bool {
    let Ok(hash) = sha256(data) else { return false };
    let mut blob = Vec::with_capacity(8 + 64);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(key);
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut k,
            &blob,
            0,
        )
        .is_err()
        {
            return false;
        }
        let ok = BCryptVerifySignature(k, None, &hash, sig, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        ok
    }
}

// ---- WinHTTP -----------------------------------------------------------------------------------

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Hosts a download may be redirected to (GitHub's API, pages and release file servers).
pub fn trusted_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "github.com"
        || h == "api.github.com"
        || h.ends_with(".githubusercontent.com")
        || h == "githubusercontent.com"
}

/// HTTPS GET. Redirects are followed by WinHTTP but never to plain HTTP, and the final address
/// must be on one of GitHub's hosts. Errors on non-200 answers and on bodies over MAX_BODY.
pub fn http_get(url: &str) -> Result<Vec<u8>, String> {
    if !UPDATES_ENABLED {
        return Err(
            "Remote updates are disabled until the official repository is configured.".into(),
        );
    }
    fetch_https(url, false)
}

/// Poll only the public ntfy relay. Redirects are disabled for bearer topic URLs.
pub fn reset_feed_get(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://ntfy.sh/") { return Err("Invalid relay".into()); }
    fetch_https(url, true)
}

/// Publish one account-level reset event to the configured private ntfy topic.
/// Topic names are treated as bearer secrets: never log them and never follow redirects.
pub fn publish_reset_ntfy(topic:&str,title:&str,body:&str,provider:usize)->Result<(),String> {
    if !valid_reset_notification(topic,title,body,provider) {
        return Err("Invalid reset notification".into());
    }
    unsafe {
        let session=Handle(WinHttpOpen(&HSTRING::from(format!("QuotaHub/{}",env!("CARGO_PKG_VERSION"))),WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,PCWSTR::null(),PCWSTR::null(),0));
        if session.0.is_null(){return Err("WinHTTP is not available".into());}
        let _=WinHttpSetTimeouts(session.0,5000,5000,8000,10000);
        let policy=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        WinHttpSetOption(Some(session.0),WINHTTP_OPTION_REDIRECT_POLICY,Some(&policy.to_le_bytes())).map_err(|_|"Cannot disable notification redirects".to_string())?;
        let connect=Handle(WinHttpConnect(session.0,&HSTRING::from("ntfy.sh"),443,0));
        if connect.0.is_null(){return Err("Cannot reach notification service".into());}
        let path=HSTRING::from(format!("/{topic}"));
        let request=Handle(WinHttpOpenRequest(connect.0,&HSTRING::from("POST"),&path,PCWSTR::null(),PCWSTR::null(),std::ptr::null(),WINHTTP_FLAG_SECURE));
        if request.0.is_null(){return Err("Cannot create notification request".into());}
        let icon=if provider==0{"openai"}else{"claude"};
        let icon_url=format!("https://raw.githubusercontent.com/fevegit/QuotaHub/e03827e38b0c74acefc7f8d0fddd6ac46d8a8806/res/reset-{icon}.png");
        let headers:Vec<u16>=format!("Content-Type: text/plain; charset=utf-8\r\nX-Title: {title}\r\nX-Icon: {icon_url}\r\n").encode_utf16().collect();
        WinHttpAddRequestHeaders(request.0,&headers,WINHTTP_ADDREQ_FLAG_ADD).map_err(|_|"Cannot prepare notification headers".to_string())?;
        WinHttpSendRequest(request.0,None,Some(body.as_ptr() as *const _),body.len() as u32,body.len() as u32,0).map_err(|_|"Cannot send account reset notification".to_string())?;
        WinHttpReceiveResponse(request.0,std::ptr::null_mut()).map_err(|_|"Notification service did not respond".to_string())?;
        let mut status=0u32;let mut len=4u32;let mut index=0u32;
        WinHttpQueryHeaders(request.0,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,PCWSTR::null(),Some(&mut status as *mut u32 as *mut c_void),&mut len,&mut index).map_err(|_|"Cannot verify notification response".to_string())?;
        if (200..300).contains(&status){Ok(())}else{Err(format!("Notification service returned HTTP {status}"))}
    }
}

fn valid_reset_notification(topic:&str,title:&str,body:&str,provider:usize)->bool {
    provider<2 && (32..=64).contains(&topic.len()) && topic.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-')) &&
        !title.is_empty() && title.len()<=160 && !title.chars().any(|c|matches!(c,'\r'|'\n')) &&
        !body.is_empty() && body.len()<=1800
}
#[cfg(test)] mod mobile_publish_tests {
    use super::*;
    #[test] fn ntfy_publication_is_limited_to_valid_topics_and_small_single_events(){
        let topic="a".repeat(43);
        assert!(valid_reset_notification(&topic,"Codex - Extraordinary reset applied","Weekly quota: 8% → 100%",0));
        assert!(!valid_reset_notification(&topic,"Codex","event",2));
        assert!(!valid_reset_notification("../private","Codex","event",0));
        assert!(!valid_reset_notification(&topic,"Codex\r\nAuthorization: secret","event",0));
        assert!(!valid_reset_notification(&topic,"Codex","x".repeat(1801).as_str(),0));
    }
}

pub fn public_status(provider:usize)->Result<Vec<u8>,String> {
    let url=match provider {
        0=>"https://status.openai.com/api/v2/incidents.json",
        1=>"https://status.claude.com/api/v2/incidents.json",
        _=>return Err("Unknown provider".into())
    };
    fetch_https(url,true)
}

fn fetch_https(url: &str, relay: bool) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or("only https URLs are used")?;
    let (host, path) = rest
        .split_once('/')
        .map(|(h, p)| (h, format!("/{p}")))
        .unwrap_or((rest, "/".into()));
    if !(if relay { matches!(host,"ntfy.sh"|"status.openai.com"|"status.claude.com") } else { trusted_host(host) }) {
        return Err(format!("{host} is not one of GitHub's hosts"));
    }
    unsafe {
        let session = Handle(WinHttpOpen(
            &HSTRING::from(format!("QuotaHub/{}", env!("CARGO_PKG_VERSION"))),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHTTP is not available".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        // Never follow a redirect from HTTPS to HTTP (also WinHTTP's default; set explicitly).
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy.to_le_bytes()),
        );
        if relay {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            let _ = WinHttpSetOption(Some(session.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy.to_le_bytes()));
        }
        let connect = Handle(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0));
        if connect.0.is_null() {
            return Err(format!("cannot reach {host}"));
        }
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            &HSTRING::from("GET"),
            &HSTRING::from(path.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("cannot create the request".into());
        }
        let headers: Vec<u16> = "Accept: application/vnd.github+json\r\n"
            .encode_utf16()
            .collect();
        let _ = WinHttpAddRequestHeaders(request.0, &headers, WINHTTP_ADDREQ_FLAG_ADD);
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|e| format!("no connection ({})", e.message()))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("no answer ({})", e.message()))?;
        // Where the redirects ended.
        let mut buf = vec![0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        if WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_URL,
            Some(buf.as_mut_ptr().cast()),
            &mut len,
        )
        .is_ok()
        {
            let final_url = String::from_utf16_lossy(&buf[..(len as usize / 2).min(buf.len())]);
            let final_url = final_url.trim_end_matches('\0');
            let ok = final_url
                .strip_prefix("https://")
                .and_then(|r| r.split(['/', ':']).next())
                .is_some_and(|h| if relay { matches!(h,"ntfy.sh"|"status.openai.com"|"status.claude.com") } else { trusted_host(h) });
            if !ok {
                return Err(format!(
                    "the download was redirected to an unexpected address ({final_url})"
                ));
            }
        }
        let mut status = 0u32;
        let mut len = 4u32;
        let mut index = 0u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut len,
            &mut index,
        );
        if status != 200 {
            return Err(if status == 404 {
                "no release found".into()
            } else {
                format!("HTTP {status}")
            });
        }
        let mut body = Vec::new();
        let limit = if relay { 8 * 1024 * 1024 } else { MAX_BODY };
        let mut buf = vec![0u8; if relay { 16 * 1024 } else { 64 * 1024 }];
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|e| e.message().to_string())?;
            if read == 0 {
                break;
            }
            if body.len() + read as usize > limit {
                return Err("the download is far larger than expected - stopped".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
        }
        Ok(body)
    }
}

fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(s: &str) -> Vec<u64> {
        s.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    }
    parts(a).cmp(&parts(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temporary_key_and_signature(data: &[u8]) -> ([u8; 64], Vec<u8>) {
        use windows::Win32::Security::Cryptography::*;
        unsafe {
            let mut key = BCRYPT_KEY_HANDLE::default();
            BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut key, 256, 0).ok().unwrap();
            BCryptFinalizeKeyPair(key, 0).ok().unwrap();
            let hash = sha256(data).unwrap();
            let mut sig = vec![0u8; 80];
            let mut size = 0;
            BCryptSignHash(key, None, &hash, Some(&mut sig), &mut size, BCRYPT_FLAGS(0)).ok().unwrap();
            sig.truncate(size as usize);
            let mut blob = vec![0u8; 128];
            let mut n = 0;
            BCryptExportKey(key, None, BCRYPT_ECCPUBLIC_BLOB, Some(&mut blob), &mut n, 0).ok().unwrap();
            blob.truncate(n as usize);
            let public: [u8; 64] = blob[8..].try_into().unwrap();
            let _ = BCryptDestroyKey(key);
            (public, sig)
        }
    }
    #[test]
    fn remote_updates_are_hard_disabled() {
        assert!(!UPDATES_ENABLED);
        assert!(matches!(check(), Check::Failed(_)));
        assert!(list_releases().is_err());
    }
    #[test]
    fn versions_are_compared_numerically() {
        assert!(version_cmp("0.42.0", "0.9.9").is_gt());
    }
    #[test]
    fn signatures_verify_and_tampering_is_caught() {
        let data = b"temporary local QuotaHub test key";
        let (public, sig) = temporary_key_and_signature(data);
        assert!(verify_signature(data, &sig, &public));
        assert!(!verify_signature(b"tampered", &sig, &public));
    }

    #[test]
    fn signed_local_manifest_binds_identity_package_and_digest() {
        let payload = b"isolated QuotaHub update archive fixture";
        let digest = sha256_hex(payload).unwrap();
        let manifest = format!("schema=1\nproduct=QuotaHub\nversion=0.43.0\nchannel=tray\narchitecture=windows-x64\npackage=QuotaHub-0.43.0.zip\nsha256={digest}\n");
        let (key, sig) = temporary_key_and_signature(manifest.as_bytes());
        let dir = std::env::temp_dir().join(format!("QuotaHub-update-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let mp = dir.join("update.manifest");
        std::fs::write(&mp, &manifest).unwrap();
        std::fs::write(dir.join("update.sig"), &sig).unwrap();
        std::fs::write(dir.join("QuotaHub-0.43.0.zip"), payload).unwrap();
        let verified = verify_local_manifest_with_key(&mp, &key, "0.42.0", Some("tray")).unwrap();
        assert_eq!(verified.version, "0.43.0");
        assert_eq!(verified.channel, "tray");
        assert_eq!(verified.sha256, digest);
        assert!(verify_local_manifest_with_key(&mp, &key, "0.43.0", Some("tray")).is_err());
        assert!(verify_local_manifest_with_key(&mp, &key, "0.42.0", Some("native-preview")).is_err());
        std::fs::write(dir.join("QuotaHub-0.43.0.zip"), b"tampered archive").unwrap_err();
        drop(verified);
        std::fs::write(dir.join("QuotaHub-0.43.0.zip"), b"tampered archive").unwrap();
        assert!(verify_local_manifest_with_key(&mp, &key, "0.42.0", Some("tray")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn staged_activation_rolls_back_on_failed_health_and_preserves_external_data() {
        let base = std::env::temp_dir().join(format!("QuotaHub-transaction-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let stage = base.join("stage/QuotaHub");
        let install = base.join("install");
        let state = base.join("state");
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(stage.join("QuotaHub.exe"), b"new executable").unwrap();
        std::fs::write(stage.join("LICENSE"), b"new license").unwrap();
        std::fs::write(install.join("QuotaHub.exe"), b"old executable").unwrap();
        std::fs::write(install.join("LICENSE"), b"old license").unwrap();
        std::fs::write(base.join("preferences.json"), b"keep settings").unwrap();
        let failed = activate_staged_at(&stage, &install, &state, &mut |_| false);
        assert!(failed.is_err());
        assert_eq!(std::fs::read(install.join("QuotaHub.exe")).unwrap(), b"old executable");
        assert_eq!(std::fs::read(install.join("LICENSE")).unwrap(), b"old license");
        assert_eq!(std::fs::read(base.join("preferences.json")).unwrap(), b"keep settings");
        assert!(!state.join("transaction.json").exists());
        let succeeded = activate_staged_at(&stage, &install, &state, &mut |_| true);
        assert!(succeeded.is_ok());
        assert_eq!(std::fs::read(install.join("QuotaHub.exe")).unwrap(), b"new executable");
        assert_eq!(std::fs::read(install.join("LICENSE")).unwrap(), b"new license");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn interrupted_activation_recovers_before_next_launch() {
        let base = std::env::temp_dir().join(format!("QuotaHub-recovery-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let install = base.join("install");
        let state = base.join("state");
        let backup = state.join("backup-fixture");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(install.join("QuotaHub.exe"), b"partially activated").unwrap();
        std::fs::write(backup.join("QuotaHub.exe"), b"previous executable").unwrap();
        std::fs::create_dir_all(&state).unwrap();
        write_journal(&state.join("transaction.json"), &UpdateJournal {
            schema: 1, install_root: install.clone(), backup_root: backup.clone(),
            files: vec!["QuotaHub.exe".into(), "LICENSE".into()],
            previous_files: vec!["QuotaHub.exe".into()], phase: "activating".into(),
        }).unwrap();
        assert!(recover_at(&state).unwrap());
        assert_eq!(std::fs::read(install.join("QuotaHub.exe")).unwrap(), b"previous executable");
        assert!(!install.join("LICENSE").exists());
        assert!(!state.join("transaction.json").exists());
        assert!(!recover_at(&state).unwrap());
        let held = acquire_update_lock(&state).unwrap();
        assert!(acquire_update_lock(&state).is_err());
        drop(held);
        assert!(acquire_update_lock(&state).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }
}
