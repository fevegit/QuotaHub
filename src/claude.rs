//! SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only Claude usage source.
//!
//! Usage comes from the official, unmodified Claude Code binary running its own
//! `/usage` local command in non-interactive mode (`claude -p "/usage"`). That command
//! performs no model request, so it consumes no generation tokens and costs nothing.
//! QuotaHub never reads, copies or stores credentials, and never calls Anthropic
//! endpoints itself. Account state comes from `claude auth status --json`, of which
//! only the plan and a hashed scope are kept.
use crate::model::{Snapshot, Window};
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// Fixed refresh interval for Claude. Codex keeps the user's refresh setting.
pub const REFRESH_SECS: u64 = 300;
/// Upper bound for retry delays after temporary errors or rate limits.
pub const MAX_BACKOFF_SECS: u64 = 1800;

/// A successful account check is reused for this long.
const AUTH_TTL: Duration = Duration::from_secs(300);
/// A failed account check (timeout, signed out, unsupported account) is reused only briefly, so
/// signing in or fixing the setup takes effect on the next refresh instead of minutes later.
const AUTH_ERROR_TTL: Duration = Duration::from_secs(10);
const AUTH_TIMEOUT: Duration = Duration::from_secs(15);
const USAGE_TIMEOUT: Duration = Duration::from_secs(45);
/// After Claude Code exits, how long to keep waiting for its output pipe to close. A background
/// process started by Claude Code (for example its updater) can inherit the pipe and keep it open.
const DRAIN_GRACE: Duration = Duration::from_secs(3);
/// How long a blocked pipe read is cancelled repeatedly before the reader is given up on.
const CANCEL_WINDOW: Duration = Duration::from_secs(3);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FIVE_HOUR_MINUTES: i64 = 300;
const WEEK_MINUTES: i64 = 10080;
/// Hooks, Remote Control and MCP servers stay out of the probe. The user's saved settings are untouched.
const USAGE_SETTINGS: &str = r#"{"disableAllHooks":true,"remoteControlAtStartup":false}"#;

/// Serializes every Claude process started by QuotaHub, so provider switches never overlap probes.
static PROBE_LOCK: Mutex<()> = Mutex::new(());

/// Dedicated working folder for the probe, so no project history is created for it.
pub fn probe_dir() -> Option<PathBuf> {
    crate::settings::root().map(|root| root.join("probe"))
}

/// Explicit override first, then the native installer location and PATH. Never runs .cmd or .bat wrappers.
pub fn find_exe() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("QUOTAHUB_CLAUDE_EXE") {
        let p = PathBuf::from(p);
        return (p.is_absolute() && p.is_file() && is_exe(&p)).then_some(p);
    }
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        candidates.push(PathBuf::from(home).join(".local").join("bin").join("claude.exe"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).filter(|p| p.is_absolute()).map(|p| p.join("claude.exe")));
    }
    candidates.into_iter().find(|p| p.is_file() && is_exe(p))
}

fn is_exe(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Auth {
    pub plan: Option<String>,
    /// Local pseudonymous scope (SHA-256). The email is hashed, never stored.
    pub scope: String,
    /// Token sign-in without a reported plan: valid only if `/usage` returns quota rows.
    pub provisional: bool,
}

/// Parses `claude auth status --json`. Only the subscription type and a hashed identity are kept.
///
/// Accepted: a Claude.ai subscription sign-in (`authMethod` "claude.ai"), or an OAuth token
/// (`authMethod` "oauth_token", e.g. `CLAUDE_CODE_OAUTH_TOKEN` from `claude setup-token`) with
/// `apiProvider` "firstParty". Token sign-ins do not always report a plan; without one the
/// account is `provisional` and only counts as connected once `/usage` returns real quota rows.
/// Rejected: API keys and any other method, and any `apiProvider` other than Anthropic's own
/// (Bedrock, Vertex, Foundry, custom gateways), including when it is missing for a token.
pub fn parse_auth(v: &Value) -> Result<Auth, String> {
    if v.get("loggedIn").and_then(Value::as_bool) != Some(true) {
        return Err("Not signed in to Claude. Run claude login in a terminal.".into());
    }
    let provider = v.get("apiProvider").and_then(Value::as_str);
    if provider.is_some_and(|p| p != "firstParty") {
        return Err("Claude subscription account required (external providers are not used)".into());
    }
    let plan = v.get("subscriptionType").and_then(Value::as_str).map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned);
    let provisional = match v.get("authMethod").and_then(Value::as_str) {
        Some("claude.ai") => false,
        Some("oauth_token") if plan.is_some() => false,
        Some("oauth_token") if provider == Some("firstParty") => true,
        _ => return Err("Claude subscription account required (API-key accounts are not used)".into()),
    };
    let email = v.get("email").and_then(Value::as_str).unwrap_or("").trim().to_ascii_lowercase();
    let org = v.get("orgId").and_then(Value::as_str).unwrap_or("").to_owned();
    let fields = [email, org, plan.clone().unwrap_or_default()];
    let mut digest = Sha256::new();
    digest.update(b"claude-provider\0");
    if provisional {
        // Keeps plan-less token readings apart from confirmed accounts in local history.
        digest.update(b"provisional\0");
    }
    for field in fields {
        digest.update((field.len() as u64).to_le_bytes());
        digest.update(field.as_bytes());
    }
    let scope: String = digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(Auth { plan, scope, provisional })
}

fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn run_auth(exe: &Path) -> Result<Value, String> {
    let mut cmd = Command::new(exe);
    no_window(cmd.args(["auth", "status", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()));
    let stdout = run_bounded(&mut cmd, AUTH_TIMEOUT, DRAIN_GRACE).map_err(|e| match e {
        RunError::Start => "Could not start Claude Code".to_string(),
        RunError::Timeout => "Claude Code auth status timed out".to_string(),
        RunError::Output => "Claude Code auth status unavailable".to_string(),
    })?;
    serde_json::from_slice(&stdout).map_err(|_| "Claude Code auth status unavailable".to_string())
}

/// Last account check. Successes live for `AUTH_TTL`, failures only for `AUTH_ERROR_TTL`.
struct AuthCache(Option<(Instant, Result<Auth, String>)>);

impl AuthCache {
    fn get(&self, now: Instant) -> Option<Result<Auth, String>> {
        let (at, result) = self.0.as_ref()?;
        let ttl = if result.is_ok() { AUTH_TTL } else { AUTH_ERROR_TTL };
        (now.saturating_duration_since(*at) < ttl).then(|| result.clone())
    }
    fn put(&mut self, now: Instant, result: Result<Auth, String>) {
        self.0 = Some((now, result));
    }
}

static AUTH: Mutex<AuthCache> = Mutex::new(AuthCache(None));

fn auth(exe: &Path) -> Result<Auth, String> {
    let mut cache = AUTH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(result) = cache.get(Instant::now()) {
        return result;
    }
    let result = run_auth(exe).and_then(|v| parse_auth(&v));
    cache.put(Instant::now(), result.clone());
    result
}

/// Runs `claude -p "/usage"` and returns its JSON output. Killed on timeout.
fn run_usage(exe: &Path) -> Result<Vec<u8>, String> {
    let dir = probe_dir().ok_or("LocalAppData unavailable")?;
    std::fs::create_dir_all(&dir).map_err(|_| "Could not prepare the Claude probe folder".to_string())?;
    let mut cmd = Command::new(exe);
    no_window(cmd.args([
        "-p",
        "/usage",
        "--output-format",
        "json",
        "--no-session-persistence",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--settings",
        USAGE_SETTINGS,
    ])
    .current_dir(&dir)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null()));
    run_bounded(&mut cmd, USAGE_TIMEOUT, DRAIN_GRACE).map_err(|e| match e {
        RunError::Start => "Could not start Claude Code".to_string(),
        RunError::Timeout => "Claude usage check timed out".to_string(),
        RunError::Output => "Could not read Claude Code output".to_string(),
    })
}

/// Reader threads that have not ended yet (tests assert it returns to zero).
#[cfg(test)]
static LIVE_READERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[derive(Debug, PartialEq)]
enum RunError {
    Start,
    Timeout,
    Output,
}

/// Groups a child and everything it starts so a timeout can end the whole tree, not just the
/// direct child. Without it a stuck `claude` would leave its helpers running after every probe.
#[cfg(windows)]
mod tree {
    use std::{os::windows::io::AsRawHandle, process::{Child, ChildStdout}};
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            IO::CancelIoEx,
            JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject},
        },
    };

    pub struct Job(HANDLE);

    impl Job {
        /// Puts `child` in a new job. Closing the job later does not kill anything by itself.
        pub fn adopt(child: &Child) -> Option<Job> {
            unsafe {
                let job = CreateJobObjectW(None, None).ok()?;
                if AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).is_err() {
                    let _ = CloseHandle(job);
                    return None;
                }
                Some(Job(job))
            }
        }
        pub fn kill(&self) {
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Fallback when the job could not be created or joined: `taskkill /T` walks the parent links.
    pub fn kill_by_pid(pid: u32) {
        use std::{os::windows::process::CommandExt, process::{Command, Stdio}};
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(super::CREATE_NO_WINDOW)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .status();
    }

    pub fn raw(out: &ChildStdout) -> isize {
        out.as_raw_handle() as isize
    }

    /// Aborts a blocked read on the pipe so its reader thread can end. `raw` must still be open.
    pub fn cancel_read(raw: isize) {
        unsafe {
            let _ = CancelIoEx(HANDLE(raw as *mut core::ffi::c_void), None);
        }
    }
}

#[cfg(not(windows))]
mod tree {
    use std::process::{Child, ChildStdout};
    pub struct Job;
    impl Job {
        pub fn adopt(_: &Child) -> Option<Job> {
            None
        }
        pub fn kill(&self) {}
    }
    pub fn kill_by_pid(_: u32) {}
    pub fn raw(_: &ChildStdout) -> isize {
        0
    }
    pub fn cancel_read(_: isize) {}
}

/// Starts `cmd` (stdout must be piped) and returns what it wrote to stdout.
///
/// Bounded in time and cleanup: after `timeout` the child and its whole process tree are killed;
/// once the child has exited, the pipe is given `grace` to close, then the read is cancelled.
/// A descendant that inherited the pipe (for example an updater) is left alone on a normal exit,
/// but it can no longer keep a reader thread or the probe lock occupied.
fn run_bounded(cmd: &mut Command, timeout: Duration, grace: Duration) -> Result<Vec<u8>, RunError> {
    run_bounded_with(cmd, timeout, grace, tree::Job::adopt)
}

/// `run_bounded` with the job creation injectable, so the "job unavailable" path can be tested.
fn run_bounded_with(
    cmd: &mut Command,
    timeout: Duration,
    grace: Duration,
    adopt: fn(&Child) -> Option<tree::Job>,
) -> Result<Vec<u8>, RunError> {
    let mut child = cmd.spawn().map_err(|_| RunError::Start)?;
    // If this fails (no job support, or the process already left) the timeout falls back to taskkill /T.
    let job = adopt(&child);
    let Some(stdout) = child.stdout.take() else {
        kill_tree(&mut child, job.as_ref());
        return Err(RunError::Output);
    };
    // The pipe stays alive in `pipe_keep` until this function returns, so cancelling the read can
    // never touch a closed (or reused) handle.
    let raw = tree::raw(&stdout);
    let pipe_keep = Arc::new(Mutex::new(stdout));
    let buf = Arc::new(Mutex::new(Vec::new()));
    let (done_tx, done_rx) = mpsc::channel::<()>();
    // Set before any cancel: the reader never starts a new read once it is set.
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let stop = Arc::clone(&stop);
        let (pipe, sink) = (Arc::clone(&pipe_keep), Arc::clone(&buf));
        #[cfg(test)]
        LIVE_READERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while !stop.load(Ordering::SeqCst) {
                let read = pipe.lock().unwrap_or_else(|e| e.into_inner()).read(&mut chunk);
                match read {
                    Ok(0) | Err(_) => break,
                    Ok(n) => sink.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(&chunk[..n]),
                }
            }
            #[cfg(test)]
            LIVE_READERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            let _ = done_tx.send(());
        })
    };
    // Waits for the reader to end. If the pipe is still held open, raises `stop` and cancels the read
    // again and again: one cancel is lost if the reader has not entered ReadFile yet, but then it
    // either sees `stop` before its next read or is cancelled by the next attempt.
    let finish = |wait: Duration| {
        let mut ended = done_rx.recv_timeout(wait).is_ok();
        if !ended {
            stop.store(true, Ordering::SeqCst);
            let until = Instant::now() + CANCEL_WINDOW;
            while !ended && Instant::now() < until {
                tree::cancel_read(raw);
                ended = done_rx.recv_timeout(Duration::from_millis(10)).is_ok();
            }
        }
        if ended {
            let _ = reader.join();
        }
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                kill_tree(&mut child, job.as_ref());
                finish(Duration::from_millis(500));
                return Err(RunError::Timeout);
            }
        }
    }
    finish(grace);
    let bytes = std::mem::take(&mut *buf.lock().unwrap_or_else(|e| e.into_inner()));
    Ok(bytes)
}

fn kill_tree(child: &mut Child, job: Option<&tree::Job>) {
    match job {
        Some(job) => job.kill(),
        None => tree::kill_by_pid(child.id()),
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[derive(Debug, PartialEq)]
pub struct Usage {
    pub session: Option<Window>,
    pub weekly: Option<Window>,
}

/// Parses the JSON envelope printed by `claude -p "/usage" --output-format json`.
pub fn parse_usage_json(bytes: &[u8], now_unix: i64) -> Result<Usage, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| "Could not parse Claude usage output".to_string())?;
    let text = v.get("result").and_then(Value::as_str).unwrap_or("");
    let lower = text.to_ascii_lowercase();
    if lower.contains("rate limit") || lower.contains("rate_limit") || lower.contains("429") {
        return Err("Claude usage is rate limited. Retrying later.".into());
    }
    if v.get("is_error").and_then(Value::as_bool) == Some(true) || text.is_empty() {
        return Err(if lower.contains("login") || lower.contains("sign in") || lower.contains("authenticat") {
            "Not signed in to Claude. Run claude login in a terminal.".into()
        } else {
            "Could not read Claude usage. Check that Claude Code is signed in.".into()
        });
    }
    let session = usage_line(text, "Current session", now_unix, FIVE_HOUR_MINUTES);
    let weekly = usage_line(text, "Current week (all models)", now_unix, WEEK_MINUTES);
    if session.is_none() && weekly.is_none() {
        return Err("Could not parse Claude usage output".into());
    }
    Ok(Usage { session, weekly })
}

/// One row such as `Current session: 8% used · resets Dec 7, 4:59am (Europe/Madrid)`.
fn usage_line(text: &str, label: &str, now_unix: i64, minutes: i64) -> Option<Window> {
    let line = text.lines().map(str::trim_start).find(|l| l.starts_with(label))?;
    let rest = line[label.len()..].trim_start().strip_prefix(':')?.trim_start();
    let (value, after) = rest.split_once('%')?;
    let pct: f64 = value.trim().parse().ok()?;
    if !(0.0..=100.0).contains(&pct) {
        return None;
    }
    let after = after.trim_start();
    let used = if after.starts_with("used") {
        pct
    } else if after.starts_with("left") || after.starts_with("remaining") {
        100.0 - pct
    } else {
        return None;
    };
    let used = used.round() as i32;
    let reset = after.split_once("resets ").and_then(|(_, r)| parse_reset(r, now_unix));
    Some(Window { used_percent: used, remaining_percent: 100 - used, duration_minutes: minutes, reset_at_unix: reset })
}

fn month_number(name: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let key = name.get(..3)?.to_ascii_lowercase();
    MONTHS.iter().position(|m| *m == key).map(|i| i as u32 + 1)
}

/// Reads `Dec 7, 4:59am`, `Dec 7, 5am` or `Dec 7, 12pm` into a month, day and time.
fn parse_clock(text: &str) -> Option<(u32, u32, NaiveTime)> {
    let text = text.trim().trim_end_matches(',');
    let mut parts = text.split_whitespace();
    let month = month_number(parts.next()?)?;
    let day: u32 = parts.next()?.trim_end_matches(',').parse().ok()?;
    let clock = parts.next()?.to_ascii_lowercase();
    if parts.next().is_some() {
        return None;
    }
    let (hm, is_pm) = if let Some(h) = clock.strip_suffix("pm") {
        (h, true)
    } else {
        (clock.strip_suffix("am")?, false)
    };
    let (hour, minute) = match hm.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None => (hm.parse::<u32>().ok()?, 0),
    };
    if !(1..=12).contains(&hour) || minute > 59 {
        return None;
    }
    let hour24 = match (hour, is_pm) {
        (12, false) => 0,
        (12, true) => 12,
        (h, true) => h + 12,
        (h, false) => h,
    };
    Some((month, day, NaiveTime::from_hms_opt(hour24, minute, 0)?))
}

/// Parses the reset text printed by `/usage`, e.g. `Dec 7, 4:59am (Europe/Madrid)`.
/// The printed IANA zone is applied exactly (DST included). Without a zone, the machine's
/// local zone is used. An unknown zone name leaves the reset unknown instead of guessing.
/// The year is not printed, so the occurrence nearest to `now_unix` within eight days is used.
pub fn parse_reset(text: &str, now_unix: i64) -> Option<i64> {
    let (clock, zone) = match text.split_once('(') {
        Some((head, zone)) => (head, Some(zone.trim().trim_end_matches(')').trim())),
        None => (text, None),
    };
    let (month, day, time) = parse_clock(clock)?;
    match zone {
        Some(name) => {
            let tz: chrono_tz::Tz = name.parse().ok()?;
            nearest_occurrence(&tz, month, day, time, now_unix)
        }
        None => nearest_occurrence(&Local, month, day, time, now_unix),
    }
}

fn nearest_occurrence<Tz: TimeZone>(tz: &Tz, month: u32, day: u32, time: NaiveTime, now_unix: i64) -> Option<i64> {
    let now_year = tz.timestamp_opt(now_unix, 0).single()?.year();
    let candidates = [now_year - 1, now_year, now_year + 1].into_iter().filter_map(|year| {
        let naive: NaiveDateTime = NaiveDate::from_ymd_opt(year, month, day)?.and_time(time);
        tz.from_local_datetime(&naive).earliest().map(|t| t.timestamp())
    });
    candidates
        .min_by_key(|t| (t - now_unix).abs())
        .filter(|t| (t - now_unix).abs() <= 8 * 24 * 3600)
}

/// A window whose reset time has passed stays unknown until Claude Code reports again.
pub fn current_window(window: Option<&Window>, now: i64) -> Option<&Window> {
    window.filter(|w| w.reset_at_unix.is_none_or(|reset| reset > now))
}

/// A plan-less token sign-in is only trusted once quota rows are read. When they are not,
/// say so, but keep sign-in and rate-limit messages unchanged (the tray reacts to their wording).
fn label_unconfirmed(provisional: bool, error: String) -> String {
    if provisional && error.starts_with("Could not") { format!("Claude token not confirmed: {error}") } else { error }
}

/// Read-only refresh: account check plus one local `/usage` command. Never sends a model request.
pub fn fetch(exe: Option<&Path>) -> Result<Snapshot, String> {
    let exe = exe.ok_or("Claude Code not found. Set QUOTAHUB_CLAUDE_EXE to its full path.")?;
    let _probe = PROBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let auth = auth(exe)?;
    let now: DateTime<Local> = Local::now();
    let bytes = run_usage(exe)?;
    let usage = parse_usage_json(&bytes, now.timestamp()).map_err(|e| label_unconfirmed(auth.provisional, e))?;
    Ok(Snapshot {
        scope: Some(auth.scope),
        fetched_at_unix: now.timestamp(),
        plan: auth.plan,
        five_hour: usage.session,
        weekly: usage.weekly,
        available_reset_credits: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::Madrid;
    use serde_json::json;

    /// Real `/usage` output captured from the official binary (account data, no identifiers kept).
    const REAL_RESULT: &str = "You are currently using your subscription to power your Claude Code usage\n\n\
Current session: 8% used · resets Dec 7, 4:59am (Europe/Madrid)\n\
Current week (all models): 1% used · resets Dec 11, 2:59am (Europe/Madrid)\n\n\
What's contributing to your usage?";

    fn madrid(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> i64 {
        Madrid.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap().timestamp()
    }

    #[test]
    fn parses_real_usage_output_into_windows() {
        let bytes = json!({"is_error": false, "result": REAL_RESULT}).to_string();
        let now = madrid(2026, 12, 6, 20, 0);
        let u = parse_usage_json(bytes.as_bytes(), now).unwrap();
        let s = u.session.unwrap();
        assert_eq!((s.used_percent, s.remaining_percent, s.duration_minutes), (8, 92, 300));
        assert_eq!(s.reset_at_unix, Some(madrid(2026, 12, 7, 4, 59)));
        let w = u.weekly.unwrap();
        assert_eq!((w.used_percent, w.remaining_percent, w.duration_minutes), (1, 99, 10080));
        assert_eq!(w.reset_at_unix, Some(madrid(2026, 12, 11, 2, 59)));
    }

    /// Claude Code 2.1.x output: elapsed-time hints sit between the percentage and the reset.
    const ELAPSED_RESULT: &str = "You are currently using your subscription to power your Claude Code usage\n\n\
Current session: 14% used · 21m of 5h · resets Dec 22, 5:40am (Europe/Madrid)\n\
Current week (all models): 90% used · day 4 of 7 · resets Dec 25, 3am (Europe/Madrid)\n\n\
What's contributing to your usage?\nApproximate · sessions on this machine only";

    #[test]
    fn parses_output_with_elapsed_time_hints() {
        let bytes = json!({"is_error": false, "result": ELAPSED_RESULT}).to_string();
        let now = madrid(2026, 12, 22, 1, 0);
        let u = parse_usage_json(bytes.as_bytes(), now).unwrap();
        let s = u.session.unwrap();
        assert_eq!((s.used_percent, s.remaining_percent, s.duration_minutes), (14, 86, 300));
        assert_eq!(s.reset_at_unix, Some(madrid(2026, 12, 22, 5, 40)));
        let w = u.weekly.unwrap();
        assert_eq!((w.used_percent, w.remaining_percent, w.duration_minutes), (90, 10, 10080));
        assert_eq!(w.reset_at_unix, Some(madrid(2026, 12, 25, 3, 0)));
    }

    #[test]
    fn printed_zone_is_applied_with_daylight_saving() {
        // Madrid is CET in December and CEST in July: the same wall time maps to different UTC instants.
        let winter = parse_reset("Dec 7, 4:59am (Europe/Madrid)", madrid(2026, 12, 6, 20, 0)).unwrap();
        assert_eq!(winter, madrid(2026, 12, 7, 4, 59));
        let summer_now = madrid(2026, 7, 1, 10, 0);
        let summer = parse_reset("Jul 2, 5am (Europe/Madrid)", summer_now).unwrap();
        assert_eq!(summer, madrid(2026, 7, 2, 5, 0));
        assert_eq!(summer - madrid(2026, 7, 2, 3, 0), 2 * 3600);
    }

    #[test]
    fn unknown_zone_stays_unknown_and_pm_times_are_read() {
        let now = madrid(2026, 12, 6, 20, 0);
        assert_eq!(parse_reset("Dec 7, 4:59am (Mars/Base)", now), None);
        assert_eq!(parse_reset("Dec 7, 12am (Europe/Madrid)", now), Some(madrid(2026, 12, 7, 0, 0)));
        assert_eq!(parse_reset("Dec 7, 12pm (Europe/Madrid)", now), Some(madrid(2026, 12, 7, 12, 0)));
        assert_eq!(parse_reset("Someday soon", now), None);
        // A January reset read in late December resolves to the next year; the same text on Dec 6 is too far away.
        assert_eq!(parse_reset("Jan 2, 12:05pm (Europe/Madrid)", madrid(2026, 12, 31, 20, 0)), Some(madrid(2027, 1, 2, 12, 5)));
        assert_eq!(parse_reset("Jan 2, 12:05pm (Europe/Madrid)", now), None);
    }

    #[test]
    fn left_wording_is_read_as_remaining() {
        let now = madrid(2026, 12, 6, 20, 0);
        let line = "Current session: 40% left · resets Dec 7, 4:59am";
        assert_eq!(usage_line(line, "Current session", now, 300).unwrap().used_percent, 60);
    }

    #[test]
    fn errors_rate_limits_and_garbage_never_become_zero_percent() {
        let now = madrid(2026, 12, 6, 20, 0);
        let login = json!({"is_error": true, "result": "Please run /login"}).to_string();
        assert!(parse_usage_json(login.as_bytes(), now).unwrap_err().starts_with("Not signed in"));
        let limited = json!({"is_error": true, "result": "API Error: 429 rate_limit_error"}).to_string();
        assert_eq!(parse_usage_json(limited.as_bytes(), now).unwrap_err(), "Claude usage is rate limited. Retrying later.");
        assert!(parse_usage_json(b"not json", now).is_err());
        let no_rows = json!({"is_error": false, "result": "Loading usage data..."}).to_string();
        assert!(parse_usage_json(no_rows.as_bytes(), now).is_err());
    }

    #[test]
    fn expired_windows_are_unknown_not_zero() {
        let w = Window { used_percent: 90, remaining_percent: 10, duration_minutes: 300, reset_at_unix: Some(1000) };
        assert!(current_window(Some(&w), 1100).is_none());
        assert!(current_window(Some(&w), 900).is_some());
    }

    #[test]
    fn auth_keeps_plan_and_only_a_hashed_identity() {
        let v = json!({"loggedIn": true, "authMethod": "claude.ai", "subscriptionType": "pro",
            "email": "Person@Example.com", "orgId": "org-1"});
        let a = parse_auth(&v).unwrap();
        assert_eq!(a.plan.as_deref(), Some("pro"));
        assert_eq!(a.scope.len(), 64);
        assert!(!a.scope.contains("example"));
        let same = parse_auth(&json!({"loggedIn": true, "authMethod": "claude.ai", "subscriptionType": "pro",
            "email": "person@example.com", "orgId": "org-1"})).unwrap();
        assert_eq!(a, same);
    }

    #[test]
    fn auth_failures_are_explicit() {
        assert!(parse_auth(&json!({"loggedIn": false})).unwrap_err().starts_with("Not signed in"));
        assert!(parse_auth(&json!({"loggedIn": true, "authMethod": "api-key"})).is_err());
    }

    fn auth_json(method: &str, provider: Option<&str>, plan: Option<&str>) -> Value {
        let mut v = json!({"loggedIn": true, "authMethod": method, "email": "person@example.com", "orgId": "org-1"});
        if let Some(p) = provider { v["apiProvider"] = json!(p); }
        if let Some(p) = plan { v["subscriptionType"] = json!(p); }
        v
    }

    #[test]
    fn oauth_token_subscription_is_accepted_with_same_identity_scope() {
        let token = parse_auth(&auth_json("oauth_token", Some("firstParty"), Some("pro"))).unwrap();
        assert_eq!(token.plan.as_deref(), Some("pro"));
        let login = parse_auth(&auth_json("claude.ai", Some("firstParty"), Some("pro"))).unwrap();
        assert_eq!(token, login);
        assert!(!token.provisional);
        // Without apiProvider a token that reports a plan is still a subscription token.
        assert!(parse_auth(&auth_json("oauth_token", None, Some("max"))).is_ok());
    }

    #[test]
    fn api_keys_tokens_without_plan_and_external_providers_stay_rejected() {
        for method in ["api-key", "api_key", "apiKey", "none", ""] {
            assert!(parse_auth(&auth_json(method, Some("firstParty"), Some("pro"))).is_err(), "{method}");
        }
        // A token without a plan needs an explicit first-party provider.
        assert!(parse_auth(&auth_json("oauth_token", None, None)).is_err());
        assert!(parse_auth(&auth_json("oauth_token", None, Some(" "))).is_err());
        for provider in ["bedrock", "vertex", "foundry", "gateway"] {
            for method in ["claude.ai", "oauth_token"] {
                for plan in [Some("pro"), None] {
                    assert!(parse_auth(&auth_json(method, Some(provider), plan)).is_err(), "{provider}/{method}/{plan:?}");
                }
            }
        }
        for method in ["api-key", "api_key", "apiKey", "none", ""] {
            assert!(parse_auth(&auth_json(method, Some("firstParty"), None)).is_err(), "{method}");
        }
        assert!(parse_auth(&json!({"loggedIn": true})).is_err());
    }

    #[test]
    fn plan_less_oauth_token_is_provisional_and_kept_apart() {
        let token = parse_auth(&auth_json("oauth_token", Some("firstParty"), None)).unwrap();
        assert!(token.provisional);
        assert_eq!(token.plan, None);
        let login = parse_auth(&auth_json("claude.ai", Some("firstParty"), None)).unwrap();
        assert!(!login.provisional);
        assert_ne!(token.scope, login.scope);
        assert_eq!(token.scope.len(), 64);
    }

    #[test]
    fn provisional_token_needs_real_quota_rows() {
        let now = madrid(2026, 12, 22, 1, 0);
        // No quota rows: not confirmed, and the message says why.
        let none = json!({"is_error": false, "result": "You are using an API key."}).to_string();
        let err = parse_usage_json(none.as_bytes(), now).unwrap_err();
        assert_eq!(label_unconfirmed(true, err.clone()), format!("Claude token not confirmed: {err}"));
        assert_eq!(label_unconfirmed(false, err.clone()), err);
        // Sign-in and rate-limit wording stays untouched so the tray still reacts to it.
        let signin = "Not signed in to Claude. Run claude login in a terminal.".to_string();
        assert_eq!(label_unconfirmed(true, signin.clone()), signin);
        let limited = "Claude usage is rate limited. Retrying later.".to_string();
        assert_eq!(label_unconfirmed(true, limited.clone()), limited);
        // Real rows confirm it.
        let ok = json!({"is_error": false, "result": ELAPSED_RESULT}).to_string();
        assert!(parse_usage_json(ok.as_bytes(), now).unwrap().session.is_some());
    }

    /// Serializes the process tests so the live-reader counter is meaningful.
    #[cfg(windows)]
    static PROCESS_TESTS: Mutex<()> = Mutex::new(());

    #[cfg(windows)]
    fn cmd_line(script: &str) -> Command {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        cmd.raw_arg(format!("/S /C \"{script}\""))
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        cmd
    }

    /// Counts processes whose command line contains `ping -n <n> 127`, waiting up to 6 s for them to
    /// disappear (termination is asynchronous). The marker is assembled inside PowerShell so the
    /// checker's own command line does not contain it.
    #[cfg(windows)]
    fn pings_alive(n: u32) -> String {
        use std::os::windows::process::CommandExt;
        let script = format!(
            "$m='ping -n '+'{n} 127'; for($i=0;$i -lt 12;$i++){{ $c=@(Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like ('*'+$m+'*') }}).Count; if($c -eq 0){{break}}; Start-Sleep -Milliseconds 500 }}; $c"
        );
        let out = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[cfg(windows)]
    fn live_readers() -> usize {
        LIVE_READERS.load(std::sync::atomic::Ordering::SeqCst)
    }

    #[cfg(windows)]
    #[test]
    fn output_is_returned_when_a_descendant_keeps_the_pipe_open() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        // cmd exits at once; the background ping inherits stdout and holds the pipe for ~7 seconds.
        // Repeated runs must neither block on it nor leave reader threads behind.
        for _ in 0..6 {
            let mut cmd = cmd_line("echo {\"\"ok\"\":1}& start /b ping -n 8 127.0.0.1");
            let started = Instant::now();
            let bytes = run_bounded(&mut cmd, Duration::from_secs(20), Duration::from_millis(300)).unwrap();
            assert!(started.elapsed() < Duration::from_secs(4), "blocked on the inherited pipe: {:?}", started.elapsed());
            assert!(String::from_utf8_lossy(&bytes).contains("ok"));
            assert_eq!(live_readers(), 0, "reader thread left behind");
        }
    }

    #[cfg(windows)]
    #[test]
    fn timeout_ends_the_whole_process_tree_and_the_reader() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        // cmd waits on a long ping that holds the pipe; the timeout must end both.
        for _ in 0..5 {
            let mut cmd = cmd_line("ping -n 61 127.0.0.1");
            let started = Instant::now();
            let err = run_bounded(&mut cmd, Duration::from_millis(600), Duration::from_millis(300)).unwrap_err();
            assert_eq!(err, RunError::Timeout);
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
            assert_eq!(live_readers(), 0, "reader thread left behind");
        }
        // No ping from those runs may still be alive.
        assert_eq!(pings_alive(61), "0", "orphan process left behind");
    }

    #[cfg(windows)]
    #[test]
    fn cancel_never_leaves_the_reader_blocked_whatever_the_timing() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        // A zero grace fires the cancel at arbitrary points relative to the reader's first/next read,
        // including before it has entered ReadFile. Every run must still end with no reader alive.
        for i in 0..40u64 {
            let mut cmd = cmd_line("echo {\"\"ok\"\":1}& start /b ping -n 6 127.0.0.1");
            let grace = Duration::from_millis(i % 4);
            let started = Instant::now();
            let _ = run_bounded(&mut cmd, Duration::from_secs(20), grace).unwrap();
            assert!(started.elapsed() < Duration::from_secs(3), "run {i} blocked: {:?}", started.elapsed());
            assert_eq!(live_readers(), 0, "run {i}: reader still blocked after cancel");
        }
    }

    #[cfg(windows)]
    #[test]
    fn without_a_job_the_timeout_still_ends_the_tree() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        // AssignProcessToJobObject failing is simulated by adopting nothing.
        for _ in 0..3 {
            let mut cmd = cmd_line("ping -n 62 127.0.0.1");
            let err = run_bounded_with(&mut cmd, Duration::from_millis(800), Duration::from_millis(300), |_| None).unwrap_err();
            assert_eq!(err, RunError::Timeout);
            assert_eq!(live_readers(), 0, "reader thread left behind");
        }
        assert_eq!(pings_alive(62), "0", "orphan process left behind");
    }

    #[cfg(windows)]
    #[test]
    fn a_job_cannot_be_joined_twice_and_failure_is_reported_not_fatal() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        // A child that already exited cannot join a job: adopt must say so (None), not panic.
        let mut cmd = cmd_line("exit 0");
        let mut child = cmd.spawn().unwrap();
        let _ = child.wait();
        assert!(tree::Job::adopt(&child).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn a_stuck_child_is_reported_as_a_timeout() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let mut cmd = Command::new("ping");
        cmd.args(["-n", "30", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let err = run_bounded(&mut cmd, Duration::from_millis(300), Duration::from_millis(300)).unwrap_err();
        assert_eq!(err, RunError::Timeout);
    }

    #[cfg(windows)]
    #[test]
    fn missing_executable_is_a_start_error() {
        let mut cmd = Command::new("quotahub-no-such-claude.exe");
        cmd.stdout(Stdio::piped());
        assert_eq!(run_bounded(&mut cmd, Duration::from_secs(1), Duration::from_secs(1)), Err(RunError::Start));
    }

    #[test]
    fn auth_errors_are_cached_briefly_and_successes_longer() {
        let t0 = Instant::now();
        let ok = parse_auth(&auth_json("claude.ai", Some("firstParty"), Some("pro")));
        let mut cache = AuthCache(None);
        assert!(cache.get(t0).is_none());
        cache.put(t0, Err("Claude Code auth status timed out".into()));
        assert!(cache.get(t0 + Duration::from_secs(5)).is_some());
        assert!(cache.get(t0 + AUTH_ERROR_TTL).is_none(), "an error must not outlive its short TTL");
        cache.put(t0, ok.clone());
        assert_eq!(cache.get(t0 + Duration::from_secs(200)), Some(ok));
        assert!(cache.get(t0 + AUTH_TTL).is_none());
    }
}
