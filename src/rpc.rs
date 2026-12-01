//! SPDX-License-Identifier: GPL-3.0-or-later
//! Strictly read-only App Server client. Never logs raw RPC data or credentials.
use crate::model::Snapshot;
use chrono::Utc;
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, Command, Stdio}, sync::mpsc::{self, Receiver}, time::{Duration, Instant}};

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_LINE_BYTES: usize = 2 * 1024 * 1024;

// Stable locations observed in Codex Desktop and npm installations.
fn local_candidates(root: &Path, name: &str) -> Vec<PathBuf> {
    vec![root.join("OpenAI/Codex/bin").join(name),
         root.join("Programs/OpenAI/Codex/bin").join(name),
         root.join("Programs/Codex/resources").join(name),
         root.join("Microsoft/WinGet/Links").join(name)]
}
fn npm_candidates(root: &Path, name: &str) -> Vec<PathBuf> {
    let root = root.join("npm/node_modules/@openai/codex/node_modules/@openai");
    let mut candidates = Vec::new();
    for (package, target) in [("codex-win32-x64", "x86_64-pc-windows-msvc"),
                              ("codex-win32-arm64", "aarch64-pc-windows-msvc")] {
        let base = root.join(package).join("vendor").join(target);
        candidates.push(base.join("bin").join(name));
        candidates.push(base.join("codex").join(name));
    }
    candidates
}

pub fn find_codex() -> Option<PathBuf> {
    // Explicit override is authoritative; never execute cmd/bat wrappers.
    if let Some(p) = std::env::var_os("QUOTAHUB_CODEX_EXE") {
        let p = PathBuf::from(p);
        return p.is_absolute().then_some(p).filter(|p| p.is_file() &&
            (!cfg!(windows) || p.extension().is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("exe"))));
    }
    let name = if cfg!(windows) { "codex.exe" } else { "codex" };
    let mut candidates = Vec::new();
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        candidates.extend(local_candidates(Path::new(&p), name));
    }
    if let Some(p) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&p).filter(|p| p.is_absolute()).map(|p| p.join(name)));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        candidates.extend(npm_candidates(Path::new(&p), name));
    }
    // Optional Store fallback. WindowsApps may deny directory enumeration;
    // do not change permissions or require elevation.
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("ProgramFiles") {
        let root = PathBuf::from(root).join("WindowsApps");
        if let Ok(entries) = std::fs::read_dir(root) {
            let mut packages: Vec<_> = entries.flatten().filter_map(|e| {
                let file = e.file_name();
                let name = file.to_str()?;
                let mut parts = name.split('_');
                if parts.next()? != "OpenAI.Codex" { return None; }
                let version: Vec<u64> = parts.next()?.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
                let arch = parts.next()?;
                if arch != "x64" && arch != "arm64" { return None; }
                if !name.ends_with("__2p2nqsd0c76g0") { return None; }
                Some((version, e.path().join("app/resources/codex.exe")))
            }).collect();
            packages.sort_by(|a, b| b.0.cmp(&a.0));
            candidates.extend(packages.into_iter().map(|(_, p)| p));
        }
    }
    candidates.into_iter().find(|p| p.is_absolute() && p.is_file())
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[test]
    fn desktop_stable_bin_is_first() {
        let root = Path::new("local");
        assert_eq!(local_candidates(root, "codex.exe")[0], root.join("OpenAI/Codex/bin/codex.exe"));
    }
    #[test]
    fn npm_current_and_legacy_layouts() {
        let root = Path::new("roaming");
        let paths = npm_candidates(root, "codex.exe");
        assert_eq!(paths.len(), 4);
        assert_eq!(paths[0], root.join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"));
        assert_eq!(paths[1], root.join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"));
    }
}

struct Rpc {
    child: Child,
    input: ChildStdin,
    incoming: Receiver<Value>,
    id: u64,
}
impl Drop for Rpc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Rpc {
    fn launch(exe: &Path) -> Result<Self, String> {
        let mut cmd = Command::new(exe);
        cmd.args(["app-server", "--listen", "stdio://"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
            // Avoid sending paid API credentials to the child by environment.
            .env_remove("OPENAI_API_KEY").env_remove("CODEX_API_KEY");
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let home = PathBuf::from(home);
            if home.is_dir() { cmd.current_dir(home); }
        }
        #[cfg(windows)] {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn().map_err(|_| "Could not start Codex CLI".to_string())?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill(); let _ = child.wait(); return Err("Could not open local Codex pipes".into());
        };
        let (tx, incoming) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                // Bound memory even if the server sends an unexpectedly long line.
                let mut buf = Vec::new();
                let n = match std::io::Read::take(&mut reader, (MAX_LINE_BYTES + 1) as u64).read_until(b'\n', &mut buf) {
                    Ok(n) => n, Err(_) => break,
                };
                if n == 0 || n > MAX_LINE_BYTES { break; }
                if let Ok(v) = serde_json::from_slice::<Value>(&buf) {
                    if v.get("id").is_some() && tx.send(v).is_err() { break; }
                }
            }
        });
        let mut rpc = Self { child, input, incoming, id: 0 };
        rpc.request("initialize", Some(json!({"clientInfo":{"name":"quotahub","title":"QuotaHub","version":env!("CARGO_PKG_VERSION")}})))?;
        rpc.send(&json!({"method":"initialized","params":{}}))?;
        Ok(rpc)
    }
    fn send(&mut self, v: &Value) -> Result<(), String> {
        serde_json::to_writer(&mut self.input, v).map_err(|_| "Failed to write Codex request".to_string())?;
        self.input.write_all(b"\n").and_then(|_| self.input.flush()).map_err(|_| "Codex pipe closed".into())
    }
    fn request(&mut self, method: &'static str, params: Option<Value>) -> Result<Value, String> {
        // Allowlist prevents accidental generation, login changes, or reset consumption.
        if !matches!(method, "initialize" | "account/read" | "account/rateLimits/read") { return Err("Method not allowed".into()); }
        self.id += 1;
        let id = self.id;
        let mut msg = json!({"id":id,"method":method});
        if let Some(p) = params { msg["params"] = p; }
        self.send(&msg)?;
        let until = Instant::now() + TIMEOUT;
        loop {
            let v = self.incoming.recv_timeout(until.saturating_duration_since(Instant::now()))
                .map_err(|_| format!("{method}: timeout or Codex pipe closed"))?;
            // Never approve server-initiated requests.
            if v.get("method").is_some() { return Err("Unexpected server request; no action taken".into()); }
            if v.get("id").and_then(Value::as_u64) != Some(id) { continue; }
            if let Some(error) = v.get("error") {
                return Err(format!("{method}: RPC error {}", error.get("code").and_then(Value::as_i64).unwrap_or(0)));
            }
            return v.get("result").cloned().ok_or_else(|| format!("{method}: missing result"));
        }
    }
}

/// Only numeric quota fields are exposed to troubleshooting output. No raw RPC data.
fn quota_diagnostics(limits: &Value) -> Value {
    fn bucket(v: Option<&Value>) -> Value {
        let Some(v) = v.filter(|v| v.is_object()) else { return Value::Null; };
        let mut out = serde_json::Map::new();
        for name in ["primary", "secondary"] {
            if let Some(w) = v.get(name).filter(|w| w.is_object()) {
                let fields: serde_json::Map<String, Value> = ["usedPercent", "remainingPercent", "windowDurationMins", "resetsAt"]
                    .into_iter().filter_map(|key| w.get(key).filter(|v| v.is_number()).map(|v| (key.to_owned(), v.clone()))).collect();
                out.insert(name.to_owned(), Value::Object(fields));
            }
        }
        Value::Object(out)
    }
    json!({"namedCodex": bucket(limits.pointer("/rateLimitsByLimitId/codex")),
           "defaultBucket": bucket(limits.get("rateLimits").filter(|v| v.get("limitId").and_then(Value::as_str).is_none_or(|s|s=="codex")))})
}

pub fn fetch(exe: &Path) -> Result<Snapshot, String> {
    fetch_impl(exe, false).map(|(snapshot,_)|snapshot)
}
pub fn fetch_diagnostic(exe: &Path) -> Result<(Snapshot, Value), String> { fetch_impl(exe, true) }
fn fetch_impl(exe: &Path, diagnostic: bool) -> Result<(Snapshot, Value), String> {
    let mut rpc = Rpc::launch(exe)?;
    let account = rpc.request("account/read", Some(json!({"refreshToken":false})))?;
    let a = account.get("account").filter(|v| !v.is_null()).ok_or("Not signed in. Run codex login in a terminal.")?;
    if a.get("type").and_then(Value::as_str) != Some("chatgpt") {
        return Err("ChatGPT account required (API-key accounts are not used)".into());
    }
    let plan = a.get("planType").and_then(Value::as_str).map(str::to_owned);
    let limits = rpc.request("account/rateLimits/read", None)?;
    let mut snapshot = Snapshot::from_result(&limits, plan, Utc::now().timestamp())?;
    // A local pseudonymous scope; do not serialize or print the email. Include
    // account/workspace identifiers when provided and separate subscription plans.
    if let Some(email) = a.get("email").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
        use sha2::{Digest, Sha256};
        let fields = [email.trim().to_ascii_lowercase(), a.get("accountId").and_then(Value::as_str).unwrap_or("").to_owned(), a.get("workspaceId").and_then(Value::as_str).unwrap_or("").to_owned(), snapshot.plan.clone().unwrap_or_default()];
        let mut digest = Sha256::new();
        for field in fields { digest.update((field.len() as u64).to_le_bytes()); digest.update(field.as_bytes()); }
        snapshot.scope = Some(
            digest
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        );
    }
    let details=if diagnostic{quota_diagnostics(&limits)}else{Value::Null};
    Ok((snapshot,details))
}

#[cfg(test)]mod diagnostic_tests{use super::*;
 #[test]fn only_numeric_quota_fields(){let d=quota_diagnostics(&json!({"rateLimits":{"primary":{"usedPercent":100,"remainingPercent":1,"windowDurationMins":10080,"resetsAt":123,"email":"private","token":"secret"},"secondary":{"usedPercent":"private"}},"account":"private"}));let text=d.to_string();assert!(!text.contains("private")&&!text.contains("secret"));assert_eq!(d["defaultBucket"]["primary"]["remainingPercent"],1);assert!(d["defaultBucket"]["secondary"].get("usedPercent").is_none());}
}
