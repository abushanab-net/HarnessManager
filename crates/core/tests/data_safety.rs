//! Files Harness Manager shares with the user and with the tools: an unreadable or busy file is never
//! taken for an empty one, parallel writers lose nothing, and enabling a prompt keeps every file it replaces.

use hrm_core::harness::{self, Harness};
use hrm_core::registry::{Kind, Profile, ProjectAlias, Registry};
use hrm_core::{items, Ctx};

fn ctx() -> (tempfile::TempDir, Ctx) {
    // every test here has the tests' credential names: none reads this computer's own keys
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap();
    (dir, ctx)
}

fn profile(name: &str, harness: &str, main: bool) -> Profile {
    Profile { name: name.into(), label: None, harness: harness.into(), kind: Kind::Subscription, email: None, main, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
}

#[test]
fn an_unreadable_registry_is_an_error_not_an_empty_list() {
    let (dir, _ctx) = ctx();
    // a folder where the file should be: reading fails with something other than "not found"
    let path = dir.path().join("profiles.json");
    std::fs::create_dir_all(&path).unwrap();
    assert!(Registry::load(&path).is_err());
    assert!(Registry::load(&dir.path().join("missing.json")).unwrap().profiles.is_empty());
}

#[test]
fn an_account_list_from_a_newer_version_is_read_but_not_saved_over() {
    let (dir, _ctx) = ctx();
    let path = dir.path().join("profiles.json");
    let newer = r#"{"version": 3, "profiles": [], "groups": [{"name": "team"}]}"#;
    std::fs::write(&path, newer).unwrap();
    let mut reg = Registry::load(&path).unwrap();
    reg.projects.push(ProjectAlias { key: "k".into(), name: Some("n".into()), merge_into: None, merged_at: 0 });
    let err = reg.save(&path).unwrap_err();
    assert!(format!("{err:#}").contains("newer Harness Manager"), "{err:#}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), newer, "the fields this version does not know are still there");
}

#[test]
fn parallel_registry_writers_lose_nothing() {
    let (_dir, ctx) = ctx();
    std::thread::scope(|s| {
        for i in 0..8 {
            let ctx = &ctx;
            s.spawn(move || {
                let _lock = ctx.lock_registry();
                let mut reg = ctx.registry().unwrap();
                reg.projects.push(ProjectAlias { key: format!("k{i}"), name: Some(format!("n{i}")), merge_into: None, merged_at: 0 });
                ctx.save_registry(&reg).unwrap();
            });
        }
    });
    assert_eq!(ctx.registry().unwrap().projects.len(), 8);
}

#[test]
fn a_half_written_claude_json_is_left_alone() {
    let (dir, _ctx) = ctx();
    let main = dir.path().join("home").join(".claude");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::write(main.join("settings.json"), r#"{"model":"opus"}"#).unwrap();
    let prof = dir.path().join("home").join(".claude-work");
    std::fs::create_dir_all(&prof).unwrap();
    let broken = r#"{"oauthAccount":{"emailAddress":"me@x.com"}, "proj"#;
    std::fs::write(prof.join(".claude.json"), broken).unwrap();
    let err = hrm_core::shared::sync_claude(&main, &dir.path().join("home").join(".claude.json"), &prof).unwrap_err();
    assert!(format!("{err:#}").contains("left unchanged"), "{err:#}");
    assert_eq!(std::fs::read_to_string(prof.join(".claude.json")).unwrap(), broken);
}

#[test]
fn a_second_claude_account_starts_when_the_main_settings_cannot_be_mirrored() {
    let (_dir, ctx) = ctx();
    let work = profile("claude-work", "claude", false);
    let h = harness::of(&work);
    std::fs::create_dir_all(ctx.home.join(".claude")).unwrap();
    std::fs::write(ctx.home.join(".claude").join("settings.json"), r#"{"model": "opus", "#).unwrap();
    h.prepare(&ctx, &work).expect("the launch does not need the mirror");
    assert!(h.home(&ctx, &work).is_dir());
}

#[test]
fn an_accounts_own_claude_md_that_does_not_read_as_text_is_left_alone() {
    let (dir, _ctx) = ctx();
    let (main, prof) = (dir.path().join("home").join(".claude"), dir.path().join("home").join(".claude-work"));
    std::fs::create_dir_all(&main).unwrap();
    std::fs::create_dir_all(&prof).unwrap();
    std::fs::write(main.join("CLAUDE.md"), "main rules").unwrap();
    // saved as UTF-16 by an editor: there, and not text to this read
    let own: Vec<u8> = [0xFF, 0xFE].into_iter().chain("own rules".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(prof.join("CLAUDE.md"), &own).unwrap();
    hrm_core::shared::sync_claude(&main, &dir.path().join("home").join(".claude.json"), &prof).unwrap();
    assert_eq!(std::fs::read(prof.join("CLAUDE.md")).unwrap(), own);
}

#[test]
fn a_name_that_differs_only_in_letter_case_is_the_same_account() {
    let mut reg = Registry::default();
    reg.add_profile(profile("work", "claude", false)).unwrap();
    let err = reg.add_profile(profile("Work", "claude", false)).unwrap_err();
    assert!(err.to_string().contains("'work' already exists"), "{err}");
    assert_eq!(reg.profiles.len(), 1);
}

#[test]
fn removing_an_account_forgets_how_far_its_usage_was_read() {
    let (_dir, ctx) = ctx();
    ctx.db.kv_set("opencode:usage:oc-work", "1700000000000").unwrap();
    ctx.db.kv_set("opencode:usage:oc-other", "5").unwrap();
    ctx.db.forget_profile("oc-work").unwrap();
    assert_eq!(ctx.db.kv_get("opencode:usage:oc-work").unwrap(), None, "added again, its earlier usage is read from the start");
    assert_eq!(ctx.db.kv_get("opencode:usage:oc-other").unwrap().as_deref(), Some("5"), "another account's mark stays");
}

#[test]
fn enabling_a_prompt_keeps_every_accounts_own_file_and_app_edits_stick() {
    let (_dir, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("codex", "codex", true)).unwrap();
    reg.add_profile(profile("codex-work", "codex", false)).unwrap();
    let files: Vec<_> = reg.profiles.iter().map(|p| harness::of(p).item_paths(&ctx, p).prompt.unwrap()).collect();
    for (f, body) in files.iter().zip(["main rules", "work rules"]) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, body).unwrap();
    }
    let id = items::add_prompt(&mut reg, "codex", "Shared", "shared rules").unwrap();
    items::enable_prompt(&ctx, &mut reg, &id).unwrap();
    for f in &files { assert_eq!(std::fs::read_to_string(f).unwrap(), "shared rules"); }
    let bodies: Vec<&str> = reg.prompts.iter().map(|p| p.body.as_str()).collect();
    assert!(bodies.contains(&"main rules") && bodies.contains(&"work rules"), "both replaced files are in the library: {bodies:?}");

    // editing the enabled prompt in the app: the new text reaches the files, and no copy of the old one piles up
    let n = reg.prompts.len();
    reg.prompts.iter_mut().find(|p| p.id == id).unwrap().body = "better rules".into();
    items::enable_prompt(&ctx, &mut reg, &id).unwrap();
    for f in &files { assert_eq!(std::fs::read_to_string(f).unwrap(), "better rules"); }
    assert_eq!(reg.prompts.len(), n);
    assert_eq!(reg.prompts.iter().find(|p| p.id == id).unwrap().body, "better rules");
}

#[test]
fn an_open_claude_console_names_its_session() {
    let (dir, ctx) = ctx();
    let p = profile("claude", "claude", true);
    let sessions = dir.path().join("home").join(".claude").join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    // Claude Code 2.1 writes <pid>.json with the process start (FILETIME); our own pid is a live process
    let started = hrm_core::procs::start_ms(std::process::id()).unwrap();
    let filetime = (started + 11_644_473_600_000) * 10_000;
    let file = sessions.join(format!("{}.json", std::process::id()));
    std::fs::write(&file, format!(r#"{{"sessionId":"8a304efa","cwd":"D:\\work","startedAt":{started},"procStart":"{filetime}"}}"#)).unwrap();
    let open = harness::claude::Claude.running(&ctx, &p);
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].session_id.as_deref(), Some("8a304efa"));
    assert_eq!(open[0].started_at, Some(started));
    assert_eq!(open[0].cwd.as_deref(), Some(r"D:\work"));
    // elsewhere procStart is the system's own count of the process start (clock ticks since boot on Linux)
    #[cfg(not(windows))]
    {
        std::fs::write(&file, format!(r#"{{"sessionId":"8a304efa","startedAt":{started},"procStart":"1234567"}}"#)).unwrap();
        assert_eq!(harness::claude::Claude.running(&ctx, &p).len(), 1);
    }
    // a file left by a Claude Code that crashed, whose pid Windows has since given to another program
    std::fs::write(&file, r#"{"sessionId":"old","startedAt":1793485333513,"procStart":"134379589320629346"}"#).unwrap();
    assert!(harness::claude::Claude.running(&ctx, &p).is_empty());
}

// the swap of Antigravity's login between accounts is on Windows only (harness::agy::can_swap)
#[cfg(windows)]
#[test]
fn an_unfinished_antigravity_sign_in_never_lands_on_the_main_login() {
    let (dir, ctx) = ctx();
    let prefix = format!("HRMTEST-core-{}", std::process::id());
    let live = format!("{prefix}-agylive");
    // this test's own credential names, and an agy program that is never running
    std::env::set_var("HRM_CRED_PREFIX", &prefix);
    std::env::set_var("HRM_AGY_CRED", &live);
    std::env::set_var("HRM_BIN_AGY", dir.path().join("agy.exe"));
    let email = |t: &str| String::from_utf8(hrm_core::secrets::read(t).unwrap().1).unwrap();
    hrm_core::secrets::write(&live, "u", br#"{"email":"main@gmail.com"}"#).unwrap();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("agy-main", "agy", true)).unwrap();
    reg.add_profile(profile("agy-new", "agy", false)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let main = reg.get("agy-main").unwrap().clone();
    let agy = harness::agy::Agy;
    agy.prepare(&ctx, &main).unwrap();
    agy.prepare_login(&ctx).unwrap();
    // the sign-in wrote its login, then was cancelled before it could be filed under its account
    hrm_core::secrets::write(&live, "u", br#"{"email":"new@gmail.com"}"#).unwrap();
    agy.activate(&ctx, &main).unwrap();
    let saved = format!("{prefix}:agy:agy-main");
    let (m, l) = (email(&saved), email(&live));
    let _ = hrm_core::secrets::delete_prefix(&prefix);
    assert!(m.contains("main@gmail.com"), "main's saved login was overwritten: {m}");
    assert!(l.contains("main@gmail.com"), "{l}");
}

#[test]
fn router_stop_never_kills_a_process_that_is_not_the_router() {
    let (_dir, ctx) = ctx();
    // a saved router id that Windows has since given to another program: this test process
    ctx.db.kv_set("router:pid", &std::process::id().to_string()).unwrap();
    assert!(!hrm_core::service::router_stop(&ctx).unwrap());
    assert_eq!(ctx.db.kv_get("router:pid").unwrap().as_deref(), Some(""));
}

/// A program that runs for a while, standing in for a router.
fn sleeper() -> std::process::Child {
    let mut c = if cfg!(windows) { let mut c = std::process::Command::new("ping"); c.args(["-n", "60", "127.0.0.1"]); c } else { let mut c = std::process::Command::new("sleep"); c.arg("60"); c };
    c.stdout(std::process::Stdio::null()).spawn().unwrap()
}

#[test]
fn router_stop_ends_the_routers_of_every_port_and_no_process_that_got_an_old_id() {
    let (_dir, ctx) = ctx();
    let (mut now, mut before, mut other) = (sleeper(), sleeper(), sleeper());
    let started = |c: &std::process::Child| hrm_core::procs::start_ms(c.id()).unwrap();
    for (port, c, at) in [(15731, &now, started(&now)), (15800, &before, started(&before)), (15900, &other, started(&other) - 60_000)] {
        ctx.db.kv_set(&format!("router:pid:{port}"), &format!("{}:{at}", c.id())).unwrap();
    }
    ctx.db.kv_set("router:pid", &other.id().to_string()).unwrap();
    assert!(hrm_core::service::router_stop(&ctx).unwrap());
    now.wait().unwrap();
    before.wait().unwrap();
    assert!(other.try_wait().unwrap().is_none(), "its process id was a router's once, its start time was not");
    other.kill().unwrap();
    other.wait().unwrap();
    assert!(!hrm_core::service::router_stop(&ctx).unwrap(), "nothing is noted any more");
}

#[cfg(target_os = "linux")]
#[test]
fn a_router_is_stopped_after_the_clock_was_set() {
    use std::os::unix::process::CommandExt;
    let (dir, ctx) = ctx();
    // `hrm router serve` by its command line: a shell that runs the file "router"
    std::fs::write(dir.path().join("router"), "sleep 60\n").unwrap();
    let mut router = std::process::Command::new("/bin/sh").arg0("/opt/hm/hrm").args(["router", "serve"]).current_dir(dir.path()).spawn().unwrap();
    let started = hrm_core::procs::start_ms(router.id()).unwrap();
    ctx.db.kv_set("router:pid:15731", &format!("{}:{}", router.id(), started - 3_600_000)).unwrap();
    assert!(hrm_core::service::router_stop(&ctx).unwrap());
    router.wait().unwrap();
}

#[test]
fn a_list_at_a_chosen_place_that_is_missing_for_a_moment_is_not_made_anew() {
    let (dir, ctx) = ctx();
    let path = dir.path().join("cloud").join("profiles.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    hrm_core::import::first_run(&ctx).unwrap();
    let ctx = hrm_core::service::settings_set(&ctx, "registry_path", serde_json::json!(path)).unwrap();
    hrm_core::backup::create(&ctx, "Manual").unwrap();
    let away = path.with_extension("away");
    std::fs::rename(&path, &away).unwrap();
    for empty in [false, true] {
        if empty { std::fs::write(&path, "").unwrap(); }
        assert!(hrm_core::import::first_run(&ctx).unwrap_err().to_string().contains("not there"));
        assert!(hrm_core::service::add_profile(&ctx, serde_json::from_value(serde_json::json!({"name": "new", "harness": "claude", "kind": "subscription"})).unwrap()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), "", "nothing was written there");
    }
    // a backup puts it back
    let name = hrm_core::backup::list(&ctx).iter().find(|b| b.label == "Manual").unwrap().name.clone();
    hrm_core::backup::restore(&ctx, &name).unwrap();
    assert!(ctx.registry().is_ok());
}

#[test]
fn processes_that_ask_for_the_first_router_token_together_get_the_same_one() {
    let (dir, first) = ctx();
    let all: Vec<Ctx> = (0..4).map(|_| Ctx::open_at(&dir.path().join("data"), &dir.path().join("home")).unwrap()).collect();
    for _ in 0..20 {
        first.db.with(|c| Ok(c.execute("delete from kv where k = 'router:token'", [])?)).unwrap();
        let gate = std::sync::Barrier::new(all.len());
        let got: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = all.iter().map(|c| { let gate = &gate; s.spawn(move || { gate.wait(); hrm_core::service::router_token(c).unwrap() }) }).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        assert!(got.iter().all(|t| *t == got[0]), "{got:?}");
    }
}

#[test]
fn a_broken_settings_file_is_an_error_not_silent_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.json"), r#"{"registry_path": "D:\\OneDrive\\profiles.json",}"#).unwrap();
    let err = Ctx::open_at(&data, dir.path()).err().expect("a broken settings.json must not open");
    assert!(format!("{err:#}").contains("settings.json is not valid"), "{err:#}");
}

#[test]
fn an_account_of_an_unknown_tool_is_an_error_not_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    std::fs::write(&path, r#"{"version":1,"profiles":[{"name":"x","harness":"claud","kind":"subscription"}]}"#).unwrap();
    assert!(format!("{:#}", Registry::load(&path).unwrap_err()).contains("'claud'"));
}

#[test]
fn importing_mcp_never_claims_a_different_server_of_the_same_name() {
    let (dir, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude", "claude", true)).unwrap();
    items::add_mcp(&mut reg, hrm_core::registry::McpServer { name: "github".into(), transport: "stdio".into(), command: Some("library-cmd".into()), ..Default::default() }).unwrap();
    std::fs::create_dir_all(dir.path().join("home").join(".claude")).unwrap();
    std::fs::write(dir.path().join("home").join(".claude.json"), r#"{"mcpServers":{"github":{"type":"stdio","command":"my-own-cmd"},"docs":{"type":"http","url":"https://d.example/mcp"}}}"#).unwrap();
    let (added, kept) = items::import_mcp(&ctx, &mut reg, "claude").unwrap();
    assert_eq!((added, kept), (vec!["docs".to_string()], vec!["github".to_string()]));
    assert!(!reg.targets.iter().any(|t| t.item == "github"), "no target, so sync leaves the tool's own server alone");
    items::sync(&ctx, &reg).unwrap();
    let cj = std::fs::read_to_string(dir.path().join("home").join(".claude.json")).unwrap();
    assert!(cj.contains("my-own-cmd") && !cj.contains("library-cmd"), "{cj}");
}

#[test]
fn a_limit_window_whose_reset_time_passed_is_empty() {
    use hrm_core::model::{Quota, QuotaTier};
    let tier = |id: &str, used: f64, resets_at: Option<i64>| QuotaTier { id: id.into(), label: id.into(), used, resets_at };
    let q = Quota { tiers: vec![tier("session", 64.0, Some(1_000)), tier("week", 21.0, Some(9_000)), tier("week:opus", 5.0, None)], fetched_at: Some(500), source: "cache".into(), ..Default::default() };
    let q = q.as_of(2_000);
    assert_eq!((q.tiers[0].used, q.tiers[0].resets_at), (0.0, None), "the 5-hour window reset at 1000");
    assert_eq!((q.tiers[1].used, q.tiers[1].resets_at), (21.0, Some(9_000)), "the week is still open");
    assert_eq!(q.tiers[2].used, 5.0);
}

// a file held open without sharing is how Windows makes a file busy
#[cfg(windows)]
#[test]
fn a_server_removed_while_the_config_file_is_busy_is_removed_later() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, ctx) = ctx();
    let cj = dir.path().join("home").join(".claude.json");
    std::fs::create_dir_all(dir.path().join("home").join(".claude")).unwrap();
    std::fs::write(&cj, "{}").unwrap();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude", "claude", true)).unwrap();
    items::add_mcp(&mut reg, hrm_core::registry::McpServer { name: "docs".into(), transport: "http".into(), url: Some("https://d.example/mcp".into()), ..Default::default() }).unwrap();
    items::set_target(&mut reg, "mcp", "docs", "claude", None, true).unwrap();
    items::sync(&ctx, &reg).unwrap();
    assert!(std::fs::read_to_string(&cj).unwrap().contains("docs"));
    items::remove_item(&mut reg, "mcp", "docs").unwrap();
    {
        // Claude Code holds the file open: this sync cannot write it
        let _busy = std::fs::OpenOptions::new().read(true).share_mode(0).open(&cj).unwrap();
        let rep = items::sync(&ctx, &reg).unwrap();
        assert!(!rep.skipped.is_empty(), "the failed write is reported");
    }
    items::sync(&ctx, &reg).unwrap();
    assert!(!std::fs::read_to_string(&cj).unwrap().contains("docs"), "still ours, so the next sync removes it");
}

#[test]
fn another_program_on_the_router_port_is_not_the_router() {
    use std::io::{Read, Write};
    let (_dir, mut ctx) = ctx();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    ctx.settings.router_port = l.local_addr().unwrap().port();
    std::thread::spawn(move || for s in l.incoming().flatten().take(4) {
        let mut s = s;
        let mut buf = [0u8; 512];
        let _ = s.read(&mut buf);
        let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello");
    });
    assert!(!hrm_core::service::router_running(&ctx));
    let err = hrm_core::service::ensure_router(&ctx).unwrap_err();
    assert!(format!("{err:#}").contains("another program is using port"), "{err:#}");
}

#[test]
fn a_router_from_another_build_is_not_kept() {
    use std::io::{Read, Write};
    let (_dir, mut ctx) = ctx();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    ctx.settings.router_port = l.local_addr().unwrap().port();
    // a router answering from another program file, whose pid this data folder does not know (so it cannot be stopped)
    std::thread::spawn(move || for s in l.incoming().flatten().take(200) {
        let mut s = s;
        let mut buf = [0u8; 512];
        let _ = s.read(&mut buf);
        let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 26\r\n\r\nok\nC:\\elsewhere\\dev\\hrm.exe");
    });
    assert!(hrm_core::service::router_running(&ctx), "it is a router");
    let err = hrm_core::service::ensure_router(&ctx).unwrap_err();
    assert!(format!("{err:#}").contains("from another build"), "{err:#}");
}

#[test]
fn a_router_of_an_older_version_at_the_same_path_is_replaced_and_one_of_this_version_kept() {
    use std::io::{Read, Write};
    // the file only has to exist: both sides name it
    let exe = std::env::current_exe().unwrap();
    std::env::set_var("HRM_EXE", &exe);
    let serve = |version: Option<&'static str>| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let body = format!("ok\n{}", exe.display());
        std::thread::spawn(move || for mut s in l.incoming().flatten().take(200) {
            let mut buf = [0u8; 512];
            let _ = s.read(&mut buf);
            let named = version.map(|v| format!("x-hrm-version: {v}\r\n")).unwrap_or_default();
            // the bare "ok" first: only the token's holder is told the program
            let body = if String::from_utf8_lossy(&buf).contains("Bearer") { &body } else { "ok" };
            let _ = write!(s, "HTTP/1.1 200 OK\r\n{named}content-length: {}\r\n\r\n{body}", body.len());
        });
        port
    };
    let (_dir, mut ctx) = ctx();
    for (version, kept) in [(None, false), (Some("1.0.0"), false), (Some(env!("CARGO_PKG_VERSION")), true), (Some("999.0.0"), true)] {
        ctx.settings.router_port = serve(version);
        assert_eq!(hrm_core::service::ensure_router(&ctx).is_ok(), kept, "{version:?}");
    }
}

#[test]
fn windows_device_names_are_not_account_names() {
    use hrm_core::util::valid_name;
    for bad in ["nul", "CON", "com1", "LPT9", "aux"] { assert!(!valid_name(bad), "{bad}"); }
    for ok in ["console", "com", "com0", "nullable", "work-1"] { assert!(valid_name(ok), "{ok}"); }
}

#[test]
fn the_mirror_leaves_a_server_the_profile_changed() {
    let (dir, _ctx) = ctx();
    let home = dir.path().join("home");
    let main = home.join(".claude");
    let prof = home.join(".claude-work");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::create_dir_all(&prof).unwrap();
    let main_json = home.join(".claude.json");
    let cj = |p: &std::path::Path| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(p.join(".claude.json")).unwrap()).unwrap() };
    std::fs::write(&main_json, r#"{"mcpServers":{"docs":{"url":"https://a"},"wiki":{"url":"https://w"}}}"#).unwrap();
    hrm_core::shared::sync_claude(&main, &main_json, &prof).unwrap();
    assert_eq!(cj(&prof)["mcpServers"]["docs"]["url"], "https://a");
    // the profile edits its copy of docs; main changes docs and drops wiki
    let mut pj = cj(&prof);
    pj["mcpServers"]["docs"]["url"] = "https://mine".into();
    std::fs::write(prof.join(".claude.json"), pj.to_string()).unwrap();
    std::fs::write(&main_json, r#"{"mcpServers":{"docs":{"url":"https://b"}}}"#).unwrap();
    hrm_core::shared::sync_claude(&main, &main_json, &prof).unwrap();
    let pj = cj(&prof);
    assert_eq!(pj["mcpServers"]["docs"]["url"], "https://mine", "the profile's own edit wins");
    assert!(pj["mcpServers"].get("wiki").is_none(), "an unchanged mirrored server goes when main drops it");
}

#[test]
fn a_skill_whose_source_is_gone_is_not_reported_up_to_date() {
    let (dir, ctx) = ctx();
    let src = dir.path().join("src-skill");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
    let mut reg = ctx.registry().unwrap();
    items::install_skill(&ctx, &mut reg, &src.display().to_string(), Some("s")).unwrap();
    assert_eq!(items::check_skill_updates(&ctx, &reg), vec![("s".to_string(), Some(false))]);
    std::fs::remove_dir_all(&src).unwrap();
    assert_eq!(items::check_skill_updates(&ctx, &reg), vec![("s".to_string(), None)]);
}

#[cfg(windows)]
#[test]
fn the_program_given_to_windows_terminal_has_no_space() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("Harness Manager").join("hrm.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"").unwrap();
    let short = hrm_core::launch::short_path(&exe);
    assert_eq!(std::fs::canonicalize(&short).unwrap(), std::fs::canonicalize(&exe).unwrap(), "the same file");
    // this PC keeps 8.3 names (the Windows default for C:), so the short form has no space
    assert!(!short.to_string_lossy().contains(' '), "{}", short.display());
}

#[test]
fn rename_changes_only_the_shown_name() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("work", "claude", false)).unwrap();
    reg.add_profile(profile("home", "codex", false)).unwrap();
    ctx.save_registry(&reg).unwrap();
    hrm_core::service::set_label(&ctx, "work", "  Work account ").unwrap();
    let reg = ctx.registry().unwrap();
    let p = reg.get("work").unwrap();
    assert_eq!(p.label.as_deref(), Some("Work account"));
    assert_eq!(hrm_core::service::profile_view(&ctx, p).label, "Work account");
    assert!(hrm_core::service::set_label(&ctx, "home", "work account").is_err(), "another account's name is refused");
    assert!(hrm_core::service::set_label(&ctx, "home", "WORK").is_err(), "another account's id is refused");
    hrm_core::service::set_label(&ctx, "work", "").unwrap();
    assert_eq!(ctx.registry().unwrap().get("work").unwrap().label, None, "empty goes back to the id");
}

#[cfg(windows)]
#[test]
fn default_terminal_reads_the_windows_setting() {
    // must agree with the setting Windows itself shows; "reg" is the reference
    let out = std::process::Command::new("reg").args(["query", r"HKCU\Console\%%Startup", "/v", "DelegationTerminal"]).output().unwrap();
    let txt = String::from_utf8_lossy(&out.stdout).to_ascii_uppercase();
    let want = txt.contains("{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}") || txt.contains("{86633F1F-6454-40EC-89CE-DA4EBA977EE2}");
    assert_eq!(hrm_core::launch::wt_is_default_terminal(), want);
}

#[test]
fn a_reply_logged_in_parts_gets_its_first_token_time_and_speed() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let dir = ctx.home.join(".claude").join("projects").join("p");
    std::fs::create_dir_all(&dir).unwrap();
    // asked at :00, first part of the answer logged at :01.2 (partial count), last at :05.2
    let part = |t: &str, out: i64| format!(r#"{{"type":"assistant","timestamp":"2026-11-01T10:00:{t}Z","sessionId":"s","cwd":"C:/w","message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":3,"output_tokens":{out}}},"content":[]}}}}"#);
    let log = [r#"{"type":"user","timestamp":"2026-11-01T10:00:00.000Z","sessionId":"s","message":{"role":"user","content":"hi"}}"#.to_string(),
        part("01.200", 10), part("05.200", 400)].join("\n") + "\n";
    std::fs::write(dir.join("s.jsonl"), log).unwrap();
    hrm_core::service::import_usage(&ctx).unwrap();
    let rows = hrm_core::service::request_log(&ctx, None, None, 10, 0).unwrap().1;
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].output, rows[0].ttft_ms, rows[0].gen_ms), (400, Some(1200), Some(4000)));
}

#[test]
fn skill_front_matter_gives_name_and_description() {
    let (n, d) = items::skill_front("---
name: pdf
description: \"Read and write PDFs\"
---
# PDF");
    assert_eq!((n.as_deref(), d.as_deref()), (Some("pdf"), Some("Read and write PDFs")));
    let (_, d) = items::skill_front("---
name: x
description: >
  Folded over
  two lines
other: 1
---
");
    assert_eq!(d.as_deref(), Some("Folded over two lines"));
    assert_eq!(items::skill_front("# no front matter"), (None, None));
}

#[test]
fn discover_lists_each_skill_in_a_repository_from_one_download() {
    use std::io::{Read, Write};
    let (_d, ctx) = ctx();
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (p, body) in [("skills/hello/SKILL.md", "---\nname: hello\ndescription: Says hello\n---\n"), ("skills/review/SKILL.md", "---\nname: review\n---\n"), ("README.md", "x")] {
            z.start_file(format!("demo-main/{p}"), zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let body = buf.into_inner();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h2 = hits.clone();
    std::thread::spawn(move || for s in l.incoming() {
        let Ok(mut s) = s else { continue };
        let mut b = [0u8; 4096];
        let _ = s.read(&mut b);
        h2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/zip\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
        let _ = s.write_all(&body);
    });
    std::env::set_var("HRM_GITHUB_CODELOAD", &base);
    let mut repos = items::Repos::new(ctx.data.join("discover"));
    let r = hrm_core::registry::SkillRepo { owner: "o".into(), name: "demo".into(), branch: "HEAD".into() };
    let a = items::repo_skills(&mut repos, &r).unwrap();
    let b = items::repo_skills(&mut repos, &r).unwrap();
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1, "one download for the repository");
    assert_eq!(a, b);
    let names: Vec<_> = a.iter().map(|s| (s["folder"].as_str().unwrap().to_string(), s["description"].as_str().map(String::from))).collect();
    assert_eq!(names, vec![("hello".into(), Some("Says hello".into())), ("review".into(), None)]);
    assert_eq!(a[0]["url"], "https://github.com/o/demo/tree/HEAD/skills/hello");
}

#[test]
fn an_hrm_block_with_its_end_mark_gone_costs_the_owner_no_text() {
    let (_dir, mut ctx) = ctx();
    ctx.settings.agent_hint = true;
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("codex", "codex", true)).unwrap();
    let f = harness::of(&reg.profiles[0]).item_paths(&ctx, &reg.profiles[0]).prompt.unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let damaged = "above\n\n<!-- hrm:accounts:start -->\nold wording\n\nmy own rules\n";
    assert_eq!(items::strip_hint(&items::with_hint(damaged, "codex")), damaged);
    std::fs::write(&f, damaged).unwrap();
    for _ in 0..2 {
        assert!(items::apply_hint(&ctx, &reg).unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), damaged, "left alone");
    }
    // what an earlier version's sync made of it: a whole block after the stray mark. Turned off, only that block goes
    std::fs::write(&f, items::with_hint(damaged, "codex")).unwrap();
    ctx.settings.agent_hint = false;
    items::apply_hint(&ctx, &reg).unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), damaged);
}

#[test]
fn a_prompt_reaches_a_main_file_that_imports_another_and_an_account_that_imports_the_main_one_follows() {
    let (_dir, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    for (n, main) in [("claude", true), ("work", false), ("own", false)] { reg.add_profile(profile(n, "claude", main)).unwrap(); }
    let f = |n: &str| { let p = reg.get(n).unwrap(); harness::of(p).item_paths(&ctx, p).prompt.unwrap() };
    let (main, work, own) = (f("claude"), f("work"), f("own"));
    let import = format!("@{}\n", main.display());
    for (f, body) in [(&main, "@AGENTS.md\n"), (&work, import.as_str()), (&own, "@my-rules.md\n")] {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, body).unwrap();
    }
    let id = items::add_prompt(&mut reg, "claude", "Shared", "shared rules").unwrap();
    items::enable_prompt(&ctx, &mut reg, &id).unwrap();
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "shared rules");
    assert_eq!(std::fs::read_to_string(&work).unwrap(), import, "it follows the main file by its import");
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "shared rules");
    for was in ["@AGENTS.md\n", "@my-rules.md\n"] { assert!(reg.prompts.iter().any(|p| p.body == was), "{was:?} is kept in the library"); }
    // no account, so no file to write: said, not shown as enabled
    let id = items::add_prompt(&mut reg, "codex", "Rules", "rules").unwrap();
    assert!(items::enable_prompt(&ctx, &mut reg, &id).is_err());
    assert!(!reg.prompts.iter().find(|p| p.id == id).unwrap().enabled);
}

/// The main account's settings and servers as `sync_claude` reads them, and an account's folder.
fn mirrored(dir: &std::path::Path, settings: &str, servers: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let (main, main_json, prof) = (dir.join("home").join(".claude"), dir.join("home").join(".claude.json"), dir.join("prof"));
    std::fs::create_dir_all(&main).unwrap();
    std::fs::write(main.join("settings.json"), settings).unwrap();
    std::fs::write(&main_json, servers).unwrap();
    (main, main_json, prof)
}

#[test]
fn the_mirrors_own_state_holds_no_secret_and_an_older_one_is_moved_over() {
    let dir = tempfile::tempdir().unwrap();
    let (main, main_json, prof) = mirrored(dir.path(), r#"{"env": {"MY_KEY": "sk-setting", "B": "1"}, "theme": "dark"}"#, r#"{"mcpServers": {"gh": {"command": "gh", "env": {"TOKEN": "sk-server"}}, "old": {"command": "old"}}}"#);
    // the state as earlier versions kept it, with what they mirrored
    std::fs::create_dir_all(&prof).unwrap();
    std::fs::copy(main.join("settings.json"), prof.join("settings.json")).unwrap();
    std::fs::copy(&main_json, prof.join(".claude.json")).unwrap();
    let state = prof.join(".mirror-state.json");
    std::fs::write(&state, r#"{"settings": {"env": {"MY_KEY": "sk-setting", "B": "1"}, "theme": "dark"}, "mcp": ["gh", "old"], "mcp_cfg": {"gh": {"command": "gh", "env": {"TOKEN": "sk-server"}}, "old": {"command": "old"}}}"#).unwrap();
    let read = |f: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(prof.join(f)).unwrap()).unwrap();
    // the main account changes: what the account had from the mirror follows, by the older state
    std::fs::write(main.join("settings.json"), r#"{"env": {"MY_KEY": "sk-setting", "B": "2"}, "theme": "light"}"#).unwrap();
    std::fs::write(&main_json, r#"{"mcpServers": {"gh": {"command": "gh2", "env": {"TOKEN": "sk-server"}}}}"#).unwrap();
    hrm_core::shared::sync_claude(&main, &main_json, &prof).unwrap();
    assert_eq!((read("settings.json")["env"]["B"].clone(), read("settings.json")["theme"].clone()), ("2".into(), "light".into()));
    assert_eq!((read(".claude.json")["mcpServers"]["gh"]["command"].clone(), read(".claude.json")["mcpServers"]["old"].clone()), ("gh2".into(), serde_json::Value::Null));
    let kept = std::fs::read_to_string(&state).unwrap();
    assert!(!kept.contains("sk-setting") && !kept.contains("sk-server"), "{kept}");
    // and by the new one: the same keys in another order are no change of the account's, another value is
    std::fs::write(prof.join("settings.json"), r#"{"theme": "mine", "env": {"B": "2", "MY_KEY": "sk-setting"}}"#).unwrap();
    std::fs::write(main.join("settings.json"), r#"{"env": {"MY_KEY": "sk-setting", "B": "3"}, "theme": "dark"}"#).unwrap();
    hrm_core::shared::sync_claude(&main, &main_json, &prof).unwrap();
    assert_eq!((read("settings.json")["env"]["B"].clone(), read("settings.json")["theme"].clone()), ("3".into(), "mine".into()));
}

#[test]
fn an_account_does_not_get_the_main_ones_cloud_provider_or_model() {
    let dir = tempfile::tempdir().unwrap();
    let env = r#"{"env": {"CLAUDE_CODE_USE_BEDROCK": "1", "CLAUDE_CODE_USE_VERTEX": "1", "ANTHROPIC_MODEL": "m", "ANTHROPIC_BASE_URL": "u", "EDITOR": "vi"}}"#;
    let (main, main_json, prof) = mirrored(dir.path(), env, "{}");
    hrm_core::shared::sync_claude(&main, &main_json, &prof).unwrap();
    let own: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(prof.join("settings.json")).unwrap()).unwrap();
    assert_eq!(own["env"], serde_json::json!({"EDITOR": "vi"}));
}

#[test]
fn store_folders_not_in_the_list_are_shown_and_adopted_with_the_ticks_their_links_show() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let store = items::skill_store(&ctx);
    for n in ["linked", "loose"] { std::fs::create_dir_all(store.join(n)).unwrap(); std::fs::write(store.join(n).join("SKILL.md"), "---\nname: x\n---").unwrap(); }
    let claude_skills = ctx.home.join(".claude").join("skills");
    std::fs::create_dir_all(&claude_skills).unwrap();
    hrm_core::shared::link_dir(&store.join("linked"), &claude_skills.join("linked")).unwrap();
    let found = items::unmanaged_skills(&ctx, &reg);
    assert_eq!(found, vec![("linked".to_string(), vec!["claude".to_string()]), ("loose".to_string(), vec![])]);
    let done = items::adopt_skills(&ctx, &mut reg, &[]).unwrap();
    assert_eq!(done, vec!["linked", "loose"]);
    assert!(reg.targets.iter().any(|t| t.item == "linked" && t.harness == "claude"), "the link it had becomes its tick");
    assert!(!reg.targets.iter().any(|t| t.item == "loose"));
    assert!(items::unmanaged_skills(&ctx, &reg).is_empty());
}

#[test]
fn import_from_apps_reads_every_accounts_config_and_ticks_an_accounts_own_server_for_it_alone() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    reg.add_profile(profile("work", "claude", false)).unwrap();
    ctx.save_registry(&reg).unwrap();
    std::fs::create_dir_all(&ctx.home).unwrap();
    std::fs::write(ctx.home.join(".claude.json"), r#"{"mcpServers":{"shared":{"type":"stdio","command":"s"}}}"#).unwrap();
    let work = harness::of(reg.get("work").unwrap()).item_paths(&ctx, reg.get("work").unwrap()).mcp.unwrap().0;
    std::fs::create_dir_all(work.parent().unwrap()).unwrap();
    std::fs::write(&work, r#"{"mcpServers":{"own":{"type":"http","url":"https://own.example/mcp"}}}"#).unwrap();
    let report = items::import_mcp_all(&ctx, &mut reg);
    assert_eq!(report.len(), 2, "both files read: {report:?}");
    assert!(report[1]["label"].as_str().unwrap().contains("work"));
    assert!(reg.targets.iter().any(|t| t.item == "shared" && t.profile.is_none()), "the main profile's server is on for the tool");
    assert!(reg.targets.iter().any(|t| t.item == "own" && t.profile.as_deref() == Some("work")), "an account's own server is on for that account");
    assert!(!reg.targets.iter().any(|t| t.item == "own" && t.profile.is_none()));
}

#[test]
fn a_backup_brings_back_a_lost_skill_and_the_list_and_keeps_the_state_before() {
    use hrm_core::backup;
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    let store = items::skill_store(&ctx);
    std::fs::create_dir_all(store.join("mine").join("scripts")).unwrap();
    std::fs::write(store.join("mine").join("SKILL.md"), "---\nname: mine\n---").unwrap();
    std::fs::write(store.join("mine").join("scripts").join("x.py"), "print(1)").unwrap();
    reg.skills.push(hrm_core::registry::Skill { name: "mine".into(), source: "store".into() });
    ctx.save_registry(&reg).unwrap();
    ctx.db.ledger_set("C:/somewhere", "skill", "mine", true).unwrap();
    let b = backup::create(&ctx, "Manual").unwrap();
    // lost: the folder, the list's entry, the ledger
    std::fs::remove_dir_all(store.join("mine")).unwrap();
    let mut reg = ctx.registry().unwrap();
    reg.skills.clear();
    ctx.save_registry(&reg).unwrap();
    ctx.db.ledger_set("C:/somewhere", "skill", "mine", false).unwrap();
    backup::restore(&ctx, &b.name).unwrap();
    assert_eq!(ctx.registry().unwrap().skills.len(), 1, "the list is back");
    assert_eq!(std::fs::read_to_string(store.join("mine").join("scripts").join("x.py")).unwrap(), "print(1)", "the folder is back");
    assert_eq!(ctx.db.ledger("C:/somewhere", "skill").unwrap(), vec!["mine"], "the ledger is back");
    let all = backup::list(&ctx);
    assert!(all.iter().any(|x| x.label == "Before restore"), "the state before was kept: {all:?}");
    backup::prune(&ctx, 1).unwrap();
    assert_eq!(backup::list(&ctx).len(), all.len(), "none of them automatic: all stay");
    assert!(backup::restore(&ctx, "../evil.zip").is_err());
}

#[test]
fn an_account_list_whose_skills_carry_a_hash_still_loads() {
    // written by 1.9.16 and before: each skill had a "hash" that nothing compared
    let reg = Registry::from_text(r#"{"version": 2, "skills": [{"name": "mine", "source": "store", "hash": "00ff00ff00ff00ff"}]}"#).unwrap();
    assert_eq!(reg.skills.len(), 1);
    assert_eq!((reg.skills[0].name.as_str(), reg.skills[0].source.as_str()), ("mine", "store"));
}

#[test]
fn the_hrm_block_goes_in_and_out_of_a_prompt_file_and_the_owners_text_stays_to_the_byte() {
    let (_dir, mut ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    for (n, h, main) in [("codex", "codex", true), ("codex-work", "codex", false), ("claude", "claude", true), ("oc", "opencode", true)] { reg.add_profile(profile(n, h, main)).unwrap(); }
    let files: Vec<_> = reg.profiles.iter().map(|p| harness::of(p).item_paths(&ctx, p).prompt.unwrap()).collect();
    // a file ending in a line end, one that does not, one with Windows line ends, and an account with no file yet
    let own = ["main rules\n", "work rules", "# Mine\r\n\r\nline\r\n"];
    for f in &files { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); }
    for (f, body) in files.iter().zip(own) { std::fs::write(f, body).unwrap(); }

    // off: nothing is touched
    assert!(items::apply_hint(&ctx, &reg).unwrap().is_empty());
    assert!(!files[3].exists());

    ctx.settings.agent_hint = true;
    assert_eq!(items::apply_hint(&ctx, &reg).unwrap().len(), 4, "every account's file gets the block");
    for (f, body) in files.iter().zip(own) {
        let t = std::fs::read_to_string(f).unwrap();
        assert!(t.starts_with(body) && t.contains("hrm list --refresh --json") && t.ends_with("<!-- hrm:accounts:end -->\n"), "{t:?}");
        assert_eq!(t.matches("hrm:accounts:start").count(), 1);
        assert_eq!(items::strip_hint(&t), body);
    }
    assert!(std::fs::read_to_string(&files[3]).unwrap().starts_with("<!-- hrm:accounts:start -->"), "a file is made for the account that had none");
    assert!(items::apply_hint(&ctx, &reg).unwrap().is_empty(), "a second time changes nothing");

    // an older wording between the marks is replaced where it stands, and text written after the block stays
    let t = std::fs::read_to_string(&files[0]).unwrap();
    let (a, b) = (t.find("<!-- hrm:accounts:start -->").unwrap(), t.find("<!-- hrm:accounts:end -->").unwrap());
    std::fs::write(&files[0], format!("{}<!-- hrm:accounts:start -->\nold words\n{}", &t[..a], &t[b..])).unwrap();
    assert_eq!(items::apply_hint(&ctx, &reg).unwrap().len(), 1);
    assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), t);

    ctx.settings.agent_hint = false;
    assert_eq!(items::apply_hint(&ctx, &reg).unwrap().len(), 4);
    for (f, body) in files.iter().zip(own) { assert_eq!(std::fs::read_to_string(f).unwrap(), body, "the file is what its owner wrote"); }
    assert!(!files[3].exists(), "the file that held only the block is gone with it");
}

#[test]
fn a_prompt_enabled_with_the_hrm_block_on_is_written_with_it_and_never_saved_with_it() {
    let (_dir, mut ctx) = ctx();
    ctx.settings.agent_hint = true;
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("codex", "codex", true)).unwrap();
    let f = harness::of(&reg.profiles[0]).item_paths(&ctx, &reg.profiles[0]).prompt.unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, "my own rules").unwrap();
    items::apply_hint(&ctx, &reg).unwrap();

    let id = items::add_prompt(&mut reg, "codex", "Shared", "shared rules").unwrap();
    items::enable_prompt(&ctx, &mut reg, &id).unwrap();
    let t = std::fs::read_to_string(&f).unwrap();
    assert!(t.starts_with("shared rules\n") && t.contains("hrm:accounts:start"), "{t:?}");
    assert!(reg.prompts.iter().any(|p| p.body == "my own rules"), "the replaced file is in the library, without the block");
    assert!(reg.prompts.iter().all(|p| !p.body.contains("hrm:accounts")), "no saved prompt holds the block");

    // writing it again piles nothing up; an edit made in the file, above the block, updates the enabled prompt without the block
    let n = reg.prompts.len();
    items::enable_prompt(&ctx, &mut reg, &id).unwrap();
    assert_eq!(reg.prompts.len(), n);
    std::fs::write(&f, t.replace("shared rules", "edited outside")).unwrap();
    let other = items::add_prompt(&mut reg, "codex", "Other", "other rules").unwrap();
    items::enable_prompt(&ctx, &mut reg, &other).unwrap();
    assert_eq!(reg.prompts.iter().find(|p| p.id == id).unwrap().body, "edited outside");

    // the switch, as `hrm settings` and the window set it: the block leaves at once, the prompt stays
    ctx.save_registry(&reg).unwrap();
    let off = hrm_core::service::settings_set(&ctx, "agent_hint", serde_json::json!(false)).unwrap();
    assert!(!off.settings.agent_hint);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "other rules");
    hrm_core::service::settings_set(&off, "agent_hint", serde_json::json!(true)).unwrap();
    assert_eq!(items::strip_hint(&std::fs::read_to_string(&f).unwrap()), "other rules");
}

/// A skill of the store, with its text.
fn store_skill(ctx: &Ctx, name: &str, text: &str) -> std::path::PathBuf {
    let d = items::skill_store(ctx).join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("SKILL.md"), text).unwrap();
    d
}

#[test]
fn importing_from_a_tool_whose_skills_folder_is_the_store_keeps_every_skill() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let pdf = store_skill(&ctx, "pdf", "read PDFs");
    let own = ctx.home.join(".claude").join("skills");
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    hrm_core::shared::link_dir(&items::skill_store(&ctx), &own).unwrap();
    let kept = || assert_eq!(std::fs::read_to_string(pdf.join("SKILL.md")).ok().as_deref(), Some("read PDFs"), "the store's only copy stays");

    let (added, _, _) = hrm_core::service::skill_import(&ctx, "claude").unwrap();
    kept();
    assert!(added.is_empty(), "nothing in it is the tool's own: {added:?}");
    // listed and ticked, it is in the tool already: no conflict, nothing to replace, and unticked it stays in the store
    let mut reg = ctx.registry().unwrap();
    items::adopt_skills(&ctx, &mut reg, &[]).unwrap();
    items::set_target(&mut reg, "skill", "pdf", "claude", None, true).unwrap();
    assert!(items::sync(&ctx, &reg).unwrap().conflicts.is_empty());
    assert!(items::takeover_skills(&ctx, &reg, &[]).unwrap().is_empty());
    kept();
    items::set_target(&mut reg, "skill", "pdf", "claude", None, false).unwrap();
    items::sync(&ctx, &reg).unwrap();
    kept();
}

#[test]
fn turning_on_another_prompt_never_puts_an_accounts_own_file_in_the_place_of_the_one_that_was_on() {
    let (_dir, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("codex", "codex", true)).unwrap();
    let file = |reg: &Registry, n: &str| { let p = reg.get(n).unwrap(); let f = harness::of(p).item_paths(&ctx, p).prompt.unwrap(); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); f };
    file(&reg, "codex");
    let a = items::add_prompt(&mut reg, "codex", "A", "rules A").unwrap();
    items::enable_prompt(&ctx, &mut reg, &a).unwrap();
    // a second account comes with a file of its own
    reg.add_profile(profile("work", "codex", false)).unwrap();
    let work = file(&reg, "work");
    std::fs::write(&work, "work's own rules").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5)); // ids are made from the time
    let b = items::add_prompt(&mut reg, "codex", "B", "rules B").unwrap();
    items::enable_prompt(&ctx, &mut reg, &b).unwrap();
    let body = |reg: &Registry, id: &str| reg.prompts.iter().find(|p| p.id == id).unwrap().body.clone();
    assert_eq!(body(&reg, &a), "rules A");
    assert!(reg.prompts.iter().any(|p| p.body == "work's own rules" && p.title.starts_with("Saved ")), "the account's own text is kept beside it");
    // an edit of the file Harness Manager wrote still updates the prompt it holds
    std::fs::write(&work, "rules B, edited").unwrap();
    items::enable_prompt(&ctx, &mut reg, &a).unwrap();
    assert_eq!((body(&reg, &a), body(&reg, &b)), ("rules A".into(), "rules B, edited".into()));
}

#[test]
fn an_import_whose_list_was_not_saved_leaves_the_tools_servers_and_skills_theirs() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let conf = ctx.home.join(".claude.json");
    std::fs::create_dir_all(&ctx.home).unwrap();
    std::fs::write(&conf, r#"{"mcpServers":{"mine":{"type":"stdio","command":"x","args":["TOKEN"]}}}"#).unwrap();
    let store = store_skill(&ctx, "linked", "text");
    let link = ctx.home.join(".claude").join("skills").join("linked");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    hrm_core::shared::link_dir(&store, &link).unwrap();
    assert_eq!(items::import_mcp(&ctx, &mut reg, "claude").unwrap().0, ["mine"]);
    assert_eq!(items::adopt_skills(&ctx, &mut reg, &[]).unwrap(), ["linked"]);
    // the save failed: the next sync works from the list as it was
    items::sync(&ctx, &ctx.registry().unwrap()).unwrap();
    assert!(std::fs::read_to_string(&conf).unwrap().contains("TOKEN"));
    assert!(link.join("SKILL.md").exists());
    // saved, they are Harness Manager's: unticked, they leave the tool
    ctx.save_registry(&reg).unwrap();
    items::sync(&ctx, &reg).unwrap();
    reg.targets.clear();
    items::sync(&ctx, &reg).unwrap();
    assert!(!std::fs::read_to_string(&conf).unwrap().contains("TOKEN") && !link.exists());
}

#[test]
fn a_prompt_replaces_no_file_when_the_list_cannot_keep_its_text() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("codex", "codex", true)).unwrap();
    let f = harness::of(&reg.profiles[0]).item_paths(&ctx, &reg.profiles[0]).prompt.unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, "my own rules").unwrap();
    let id = items::add_prompt(&mut reg, "codex", "Shared", "shared rules").unwrap();
    // a folder where the list should be: the save fails
    std::fs::create_dir_all(ctx.registry_path()).unwrap();
    assert!(items::enable_prompt(&ctx, &mut reg, &id).is_err());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "my own rules");
}

#[test]
fn an_imported_skill_keeps_its_original_and_one_that_cannot_be_copied_whole_stays_as_it_is() {
    let (_d, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(profile("claude-main", "claude", true)).unwrap();
    ctx.save_registry(&reg).unwrap();
    let own = ctx.home.join(".claude").join("skills");
    std::fs::create_dir_all(own.join("pdf")).unwrap();
    std::fs::write(own.join("pdf").join("SKILL.md"), "read PDFs").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("nowhere", own.join("pdf").join("gone.txt")).unwrap();
    #[cfg(unix)]
    {
        assert!(items::import_skills(&ctx, &mut reg, "claude").is_err());
        assert!(!hrm_core::shared::is_link(&own.join("pdf")) && own.join("pdf").join("SKILL.md").exists());
        assert!(!items::skill_store(&ctx).join("pdf").exists(), "no half copy in the store");
        std::fs::remove_file(own.join("pdf").join("gone.txt")).unwrap();
    }
    assert_eq!(items::import_skills(&ctx, &mut reg, "claude").unwrap().0, ["pdf"]);
    assert!(hrm_core::shared::is_link(&own.join("pdf")));
    for d in [own.join("pdf"), own.join(".hrm-backup").join("pdf"), items::skill_store(&ctx).join("pdf")] { assert_eq!(std::fs::read_to_string(d.join("SKILL.md")).unwrap(), "read PDFs"); }
}

#[test]
fn installing_a_skill_over_a_different_one_keeps_that_one_aside() {
    let (dir, ctx) = ctx();
    let mut reg = ctx.registry().unwrap();
    store_skill(&ctx, "pdf", "written by hand");
    let src = dir.path().join("from").join("pdf");
    std::fs::create_dir_all(&src).unwrap();
    let backup = items::skill_store(&ctx).join(".hrm-backup");
    for text in ["first", "second"] {
        std::fs::write(src.join("SKILL.md"), text).unwrap();
        items::install_skill(&ctx, &mut reg, &src.display().to_string(), None).unwrap();
        assert_eq!(std::fs::read_to_string(items::skill_store(&ctx).join("pdf").join("SKILL.md")).unwrap(), text);
        assert_eq!(std::fs::read_to_string(backup.join("pdf").join("SKILL.md")).unwrap(), "written by hand");
        assert_eq!(std::fs::read_dir(&backup).unwrap().count(), 1, "an update from the same source keeps no copy");
    }
    // a newer version as another computer sends it: written to a folder of its own first
    let arriving = dir.path().join("data").join("skill-arriving").join("pdf");
    std::fs::create_dir_all(&arriving).unwrap();
    std::fs::write(arriving.join("SKILL.md"), "third").unwrap();
    items::install_skill(&ctx, &mut reg, &arriving.display().to_string(), Some("pdf")).unwrap();
    assert_eq!(std::fs::read_to_string(items::skill_store(&ctx).join("pdf").join("SKILL.md")).unwrap(), "third");
    assert_eq!(std::fs::read_dir(&backup).unwrap().count(), 1, "the skill the list manages is updated, not kept aside");
    assert!(ctx.db.events(5).unwrap().iter().any(|e| e["text"].as_str().unwrap().contains(".hrm-backup")), "it is told");
}
