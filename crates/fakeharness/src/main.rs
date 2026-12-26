//! Test stand-in for claude, codex, opencode, agy and grok: copied under each tool's name, it performs the
//! tool's login (writing the same files the real tool writes) and records how it was launched.
//!
//! FAKE_EMAIL      email the login signs in as (default fake@example.com)
//! FAKE_RUN_LOG    file that receives one JSON line per launch: tool, args, cwd and relevant variables
//! FAKE_WAIT_CODE  when set, `auth login` waits for a pasted code on stdin before finishing
//! FAKE_HOLD_MS    keep running this long first, like a console the user left open
//! FAKE_AGY_UNIFIED  agy: keep the login as Antigravity 1.6.4 and later do, under another name
//! FAKE_STAY_MS    agy: keep running this long after the sign-in, at its prompt
//! FAKE_HOOK       claude: a hook event (JSON) sent first, as Claude Code does, to each command the `--settings` file
//!                 has for that event (and whose matcher, if any, names its tool); each run is recorded in FAKE_RUN_LOG
//!                 with its exit code and output, which is the decision the tool receives. A JSON array: each event in
//!                 turn, FAKE_HOOK_GAP_MS apart (default 0), without waiting for the earlier hooks to finish, as a
//!                 terminal answer arrives while a hook still waits; all have finished before the tool goes on
//! FAKE_LOG        claude, codex, grok: `{"file": <path under the tool's folder>, "lines": [...]}`, the lines the tool writes
//!                 into a session's log while it runs (a turn refused at the account's limit, say), appended after
//!                 FAKE_HOOK and before FAKE_HOLD_MS, as a tool that stays open at its prompt has written them

use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde_json::json;

fn home() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap()) }

fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 }

fn b64url(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        let k = c.len() + 1;
        for i in 0..k { out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char); }
    }
    out
}

fn record(tool: &str, args: &[String]) {
    let Ok(log) = std::env::var("FAKE_RUN_LOG") else { return };
    let vars = ["CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "ANTHROPIC_MODEL", "CLAUDE_CODE_MAX_CONTEXT_TOKENS", "CODEX_HOME", "OPENAI_API_KEY", "HRM_CODEX_KEY", "GROK_HOME", "HRM_GROK_KEY", "XAI_API_KEY", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "CLAUDE_CODE_CHILD_SESSION", "CLAUDE_CODE_MESSAGING_TOKEN"];
    let env: serde_json::Map<String, serde_json::Value> = vars.iter().filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), json!(v)))).collect();
    let line = json!({"tool": tool, "args": args, "cwd": std::env::current_dir().unwrap().display().to_string(), "env": env});
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
    f.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn grok_home() -> PathBuf { std::env::var("GROK_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".grok")) }

fn fire_hook(name: &str, args: &[String]) {
    let Ok(ev) = std::env::var("FAKE_HOOK") else { return };
    let v: serde_json::Value = serde_json::from_str(&ev).unwrap();
    let events = if let Some(a) = v.as_array() { a.clone() } else { vec![v] };
    let gap = std::env::var("FAKE_HOOK_GAP_MS").ok().and_then(|g| g.parse().ok()).unwrap_or(0);
    let file = args.windows(2).find(|w| w[0] == "--settings").map(|w| PathBuf::from(&w[1]));
    // Grok reads its hooks from its own folder
    let file = if name == "grok" { Some(grok_home().join("hooks").join("harness-manager.json")) } else { file };
    let s: serde_json::Value = file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut running = vec![];
    for (i, v) in events.into_iter().enumerate() {
        if i > 0 { std::thread::sleep(std::time::Duration::from_millis(gap)); }
        let name = v["hook_event_name"].as_str().unwrap_or("").to_string();
        let groups = s["hooks"][&name].as_array().cloned().unwrap_or_default();
        let fits = |g: &serde_json::Value| g["matcher"].as_str().is_none_or(|m| m.is_empty() || m == "*" || v["tool_name"].as_str() == Some(m));
        for cmd in groups.iter().filter(|g| fits(g)).flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default()).filter_map(|h| h["command"].as_str().map(String::from)) {
            let (ev, name) = (v.to_string(), name.clone());
            running.push(std::thread::spawn(move || {
                let mut c = if cfg!(windows) { let mut c = std::process::Command::new("cmd"); c.args(["/C", &cmd]); c } else { let mut c = std::process::Command::new("sh"); c.args(["-c", &cmd]); c };
                let mut child = c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
                child.stdin.take().unwrap().write_all(ev.as_bytes()).unwrap();
                let out = child.wait_with_output().unwrap();
                if let Ok(log) = std::env::var("FAKE_RUN_LOG") {
                    let line = json!({"hook": name, "command": cmd, "code": out.status.code(), "stdout": String::from_utf8_lossy(&out.stdout), "stderr": String::from_utf8_lossy(&out.stderr)});
                    std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap().write_all(format!("{line}\n").as_bytes()).unwrap();
                }
            }));
        }
    }
    for h in running { h.join().unwrap(); }
}

fn write_log(name: &str) {
    let Ok(v) = std::env::var("FAKE_LOG") else { return };
    let v: serde_json::Value = serde_json::from_str(&v).unwrap();
    let dir = match name { "claude" => std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|_| home().join(".claude")), "grok" => grok_home(), _ => std::env::var("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".codex")) };
    let file = dir.join(v["file"].as_str().unwrap());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap();
    for l in v["lines"].as_array().unwrap() { f.write_all(format!("{l}\n").as_bytes()).unwrap(); }
}

fn email(args: &[String]) -> String {
    args.windows(2).find(|w| w[0] == "--email").map(|w| w[1].clone()).or_else(|| std::env::var("FAKE_EMAIL").ok()).unwrap_or_else(|| "fake@example.com".into())
}

fn wait_for_code() {
    if std::env::var("FAKE_WAIT_CODE").is_ok() {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line).unwrap();
        if line.trim() != "good-code" {
            eprintln!("invalid code");
            std::process::exit(2);
        }
    }
}

fn claude(args: &[String]) {
    if args.len() >= 2 && args[0] == "auth" && args[1] == "login" {
        println!("Opening browser to sign in…");
        println!("If the browser didn't open, visit: https://claude.ai/oauth/authorize?code=true&client_id=fake&state=xyz");
        std::io::stdout().flush().unwrap();
        wait_for_code();
        let dir = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|_| home().join(".claude"));
        let json_path = if std::env::var("CLAUDE_CONFIG_DIR").is_ok() { dir.join(".claude.json") } else { home().join(".claude.json") };
        std::fs::create_dir_all(&dir).unwrap();
        let mut cj: serde_json::Value = std::fs::read_to_string(&json_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        let uuid = format!("acct-{}", email(args));
        cj["oauthAccount"] = json!({"accountUuid": uuid, "emailAddress": email(args), "displayName": "Fake User", "organizationName": "Fake Org", "organizationType": "claude_max", "organizationRole": "admin"});
        cj["cachedUsageUtilization"] = json!({"fetchedAtMs": now_ms(), "accountUuid": uuid, "utilization": {
            "five_hour": {"utilization": 64, "resets_at": "2099-01-01T10:00:00+00:00"},
            "seven_day": {"utilization": 41, "resets_at": "2099-01-05T10:00:00+00:00"},
            "limits": [{"kind": "weekly_scoped", "percent": 12, "resets_at": "2099-01-05T10:00:00+00:00", "scope": {"model": {"display_name": "Fable"}}}]}});
        std::fs::write(&json_path, serde_json::to_string_pretty(&cj).unwrap()).unwrap();
        let creds = json!({"claudeAiOauth": {"accessToken": "fake-access", "refreshToken": "fake-refresh", "expiresAt": now_ms() + 3_600_000,
            "subscriptionType": "max", "rateLimitTier": "default_claude_max_20x"}});
        std::fs::write(dir.join(".credentials.json"), creds.to_string()).unwrap();
        println!("Login successful.");
        return;
    }
    if args.first().is_some_and(|a| a == "-p") {
        // like Claude Code: a start renews an expired access token with the saved refresh token (`auth status` does not)
        let f = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|_| home().join(".claude")).join(".credentials.json");
        if let Some(mut c) = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
            if c["claudeAiOauth"]["refreshToken"].is_string() {
                c["claudeAiOauth"]["expiresAt"] = json!(now_ms() + 3_600_000);
                std::fs::write(&f, c.to_string()).unwrap();
            }
        }
    }
    record("claude", args);
}

fn codex(args: &[String]) {
    if args.first().map(|a| a == "login").unwrap_or(false) {
        println!("Starting local login server on http://localhost:1455.");
        println!("If your browser did not open, navigate to this URL to authenticate: https://auth.openai.com/oauth/authorize?client_id=fake");
        std::io::stdout().flush().unwrap();
        let dir = std::env::var("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".codex"));
        std::fs::create_dir_all(&dir).unwrap();
        let claims = json!({"email": email(args), "name": "Fake User", "https://api.openai.com/auth": {"chatgpt_plan_type": "pro"}});
        let tok = format!("{}.{}.sig", b64url(br#"{"alg":"none"}"#), b64url(claims.to_string().as_bytes()));
        std::fs::write(dir.join("auth.json"), json!({"auth_mode": "chatgpt", "tokens": {"id_token": tok, "access_token": "x", "refresh_token": "y"}}).to_string()).unwrap();
        println!("Successfully logged in");
        return;
    }
    record("codex", args);
}

fn grok(args: &[String]) {
    if args.first().is_some_and(|a| a == "login") {
        println!("Sign in at https://accounts.x.ai/device?user_code=FAKE-CODE");
        std::io::stdout().flush().unwrap();
        std::fs::create_dir_all(grok_home()).unwrap();
        std::fs::write(grok_home().join("auth.json"), json!({"https://auth.x.ai::fake": {"key": "fake-access", "auth_mode": "oauth", "user_id": "u-1", "email": email(args), "first_name": "Fake", "last_name": "User",
            "refresh_token": "fake-refresh", "expires_at": "2099-01-01T00:00:00Z"}}).to_string()).unwrap();
        println!("Signed in");
        return;
    }
    record("grok", args);
}

fn opencode(args: &[String]) {
    // like OpenCode 2.x: without --standalone the shared background service stores the login in its own
    // (the main) folder, whatever XDG_DATA_HOME says
    let standalone = args.iter().any(|a| a == "--standalone");
    let rest: Vec<&String> = args.iter().filter(|a| *a != "--standalone").collect();
    if rest.len() >= 2 && rest[0] == "auth" && rest[1] == "login" {
        let base = match std::env::var("XDG_DATA_HOME") {
            Ok(x) if standalone => PathBuf::from(x),
            _ => home().join(".local").join("share"),
        };
        let dir = base.join("opencode");
        std::fs::create_dir_all(&dir).unwrap();
        let c = rusqlite::Connection::open(dir.join("opencode.db")).unwrap();
        c.execute_batch("create table if not exists credential(id text, integration_id text, label text, value text, connector_id text, method_id text, active int, time_created int, time_updated int);
            insert into credential values('c1', 'opencode-go', 'OpenCode Go', 'x', null, null, 1, 0, 0);").unwrap();
        println!("Login successful");
        return;
    }
    record("opencode", args);
}

#[cfg(windows)]
fn write_cred(target: &str, blob: &[u8]) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};
    let t: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let u: Vec<u16> = "antigravity".encode_utf16().chain([0]).collect();
    let c = CREDENTIALW {
        Flags: 0, Type: CRED_TYPE_GENERIC, TargetName: t.as_ptr() as *mut u16, Comment: std::ptr::null_mut(),
        LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }, CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8, Persist: CRED_PERSIST_LOCAL_MACHINE, AttributeCount: 0,
        Attributes: std::ptr::null_mut(), TargetAlias: std::ptr::null_mut(), UserName: u.as_ptr() as *mut u16,
    };
    // like Harness Manager: serialize with its mutex and confirm the value stuck
    use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
    let name: Vec<u16> = r"Local\HarnessManager-credentials".encode_utf16().chain([0]).collect();
    let m = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    unsafe { WaitForSingleObject(m, 10_000) };
    for _ in 0..5 {
        assert!(unsafe { CredWriteW(&c, 0) } != 0, "CredWriteW failed");
        if has_cred(target) { break; }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    unsafe { ReleaseMutex(m); windows_sys::Win32::Foundation::CloseHandle(m); }
}

#[cfg(windows)]
fn has_cred(target: &str) -> bool {
    use windows_sys::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
    let t: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    let ok = unsafe { CredReadW(t.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) } != 0;
    if ok { unsafe { CredFree(p as *const _) }; }
    ok
}

fn agy(args: &[String]) {
    // `-p /usage` answers with the limits and is not a run, as in the real agy
    if args.iter().any(|a| a == "/usage") {
        println!("{}", json!({"status": "SUCCESS", "command": {"name": "usage", "data": {"groups": [
            {"name": "Gemini Models", "buckets": [{"window": "weekly", "remaining_fraction": 0.8, "reset_time": "2099-01-01T00:00:00Z"}, {"window": "5h", "remaining_fraction": 0.5, "reset_time": "2099-01-01T00:00:00Z"}]}]}}}));
        return;
    }
    // a launch without a saved login is Antigravity's sign-in
    #[cfg(windows)]
    {
        // never the real Antigravity login: a test that forgets the variable fails instead
        let target = std::env::var("HRM_AGY_CRED").expect("HRM_AGY_CRED must name the test's login slot");
        let unified = format!("{target}-unified");
        if !has_cred(&target) && !has_cred(&unified) {
            println!("Sign in with Google: https://accounts.google.com/o/oauth2/auth?client_id=fake");
            if std::env::var("FAKE_AGY_UNIFIED").is_ok() { write_cred(&unified, json!({"token": {"access_token": "fake"}, "unified": true, "id_token_email": email(args)}).to_string().as_bytes()); }
            else { write_cred(&target, json!({"email": email(args), "token": "fake"}).to_string().as_bytes()); }
            println!("Signed in");
            if let Some(ms) = std::env::var("FAKE_STAY_MS").ok().and_then(|v| v.parse().ok()) { std::thread::sleep(std::time::Duration::from_millis(ms)); }
            return;
        }
    }
    record("agy", args);
}

fn main() {
    let me = std::env::current_exe().unwrap();
    let name = me.file_stem().unwrap().to_string_lossy().to_lowercase();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let drawn = std::env::var("FAKE_TERMINAL").is_ok_and(|m| m == "grok");
    if name == "claude" || (name == "grok" && !drawn && args != ["--version"]) { fire_hook(&name, &args); }
    if matches!(name.as_str(), "claude" | "codex" | "grok") { write_log(&name); }
    #[cfg(windows)]
    if let Ok(mode) = std::env::var("FAKE_TERMINAL") {
        terminal_fixture(&name, &args, &mode);
        return;
    }
    if let Some(ms) = std::env::var("FAKE_HOLD_MS").ok().and_then(|v| v.parse().ok()) { std::thread::sleep(std::time::Duration::from_millis(ms)); }
    // every real tool answers this, and it is not a run
    if args == ["--version"] { println!("1.0.0 (fake {name})"); return; }
    match name.as_str() {
        "claude" => claude(&args),
        "codex" => codex(&args),
        "opencode" => opencode(&args),
        "agy" => agy(&args),
        "grok" => grok(&args),
        other => { eprintln!("fakeharness: copy me as claude, codex, opencode, agy or grok (got {other})"); std::process::exit(2); }
    }
}

#[cfg(windows)]
fn terminal_fixture(name: &str, args: &[String], mode: &str) {
    use std::io::Read;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::*;

    record(name, args);
    let input = std::io::stdin();
    let output = std::io::stdout();
    let mut flags = 0;
    if mode == "inherit" {
        assert_eq!(unsafe { GetConsoleMode(input.as_raw_handle(), &mut flags) }, 0);
        assert_eq!(unsafe { GetConsoleMode(output.as_raw_handle(), &mut flags) }, 0);
        println!("fixture inherited");
        output.lock().flush().unwrap();
        let mut line = String::new();
        input.lock().read_line(&mut line).unwrap();
        print!("inherited line={line}");
        std::process::exit(19);
    }
    unsafe {
        assert_ne!(SetConsoleMode(input.as_raw_handle(), ENABLE_VIRTUAL_TERMINAL_INPUT), 0);
        assert_ne!(SetConsoleMode(output.as_raw_handle(), ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING | ENABLE_WRAP_AT_EOL_OUTPUT), 0);
    }
    if mode == "paste" {
        print!("\x1b[?2004h");
    }
    if mode == "win32" {
        print!("\x1b[?9001h");
        assert_ne!(unsafe { SetConsoleMode(input.as_raw_handle(), 0) }, 0);
    }
    // Grok: the permission prompt as it draws it, with the hooks beside it as it runs them; the key typed there is
    // written down, and then the prompt for the next message, which takes a line
    if mode == "grok" {
        print!("\x1b[2J\x1b[H  \u{2502}  >  say hello\r\n  \u{2502}  \u{2502} New-Item made-by-grok.txt\r\n  \u{2502}\r\n  \u{2502}  1 (\u{25cb}) Always allow: New-Item made-by-grok.txt\r\n  \u{2502}  3 (\u{2022}) Yes, proceed\r\n  \u{2502}  4 (\u{25cb}) No, reject (type to add feedback)\r\n");
        output.lock().flush().unwrap();
        fire_hook(name, args);
        let mut key = [0u8; 1];
        input.lock().read_exact(&mut key).unwrap();
        print!("\x1b[2J\x1b[H  fixture key={}\r\n  \u{2502} >    \u{2502}\r\n  Shift+Tab:mode", key[0] as char);
        output.lock().flush().unwrap();
    }
    println!("fixture ready");
    output.lock().flush().unwrap();
    if mode == "win32" {
        let mut release_count = 0;
        let mut text = Vec::new();
        loop {
            let mut event = INPUT_RECORD::default();
            let mut read = 0;
            assert_ne!(unsafe { ReadConsoleInputW(input.as_raw_handle(), &mut event, 1, &mut read) }, 0);
            if read == 0 || event.EventType != KEY_EVENT as u16 { continue; }
            let key = unsafe { event.Event.KeyEvent };
            let ch = unsafe { key.uChar.UnicodeChar };
            match ch {
                13 | 3 => {
                    println!("fixture key={:?}", (key.wVirtualKeyCode, key.wVirtualScanCode, ch,
                        key.bKeyDown, key.dwControlKeyState, key.wRepeatCount));
                    if ch == 13 && key.bKeyDown != 0 {
                        println!("fixture line={}", json!(String::from_utf16(&text).unwrap()));
                        text.clear();
                    }
                    output.lock().flush().unwrap();
                    if ch == 3 && key.bKeyDown == 0 {
                        release_count += 1;
                        if release_count == 2 {
                            println!("fixture interrupt");
                            std::process::exit(37);
                        }
                    }
                }
                _ if key.bKeyDown != 0 && ch != 0 => text.push(ch),
                _ => {}
            }
        }
    }
    let mut line = Vec::new();
    for byte in input.lock().bytes().map(Result::unwrap) {
        match byte {
            3 => {
                if mode == "paste" { print!("\x1b[?2004l"); }
                println!("fixture interrupt");
                std::process::exit(37);
            }
            b'\r' => {
                println!("fixture line={}", json!(String::from_utf8(line).unwrap()));
                output.lock().flush().unwrap();
                line = Vec::new();
            }
            byte => line.push(byte),
        }
    }
    panic!("terminal fixture lost its input");
}
