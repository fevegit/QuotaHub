use quotahub::rpc;
fn main() {
    if std::env::args().any(|arg| arg == "--claude") {
        let exe = quotahub::claude::find_exe();
        match quotahub::claude::fetch(exe.as_deref()) {
            Ok(s) => println!("{}", serde_json::to_string_pretty(&s).expect("serialize snapshot")),
            Err(e) => { eprintln!("QuotaHub: {e}"); std::process::exit(1); }
        }
        return;
    }
    let Some(exe) = rpc::find_codex() else { eprintln!("Codex CLI not found. Set QUOTAHUB_CODEX_EXE to the full codex.exe path."); std::process::exit(2); };
    if std::env::args().any(|arg|arg=="--diagnose") {
        match rpc::fetch_diagnostic(&exe) {
            Ok((snapshot, fields)) => println!("{}",serde_json::to_string_pretty(&serde_json::json!({"snapshot":snapshot,"reportedQuotaFields":fields})).expect("serialize diagnostic")),
            Err(e) => { eprintln!("QuotaHub: {e}"); std::process::exit(1); }
        }
        return;
    }
    match rpc::fetch(&exe) {
        Ok(s) => println!("{}", serde_json::to_string_pretty(&s).expect("serialize snapshot")),
        Err(e) => { eprintln!("QuotaHub: {e}"); std::process::exit(1); }
    }
}
