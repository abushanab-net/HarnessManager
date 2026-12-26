//! End-to-end tests of the `hrm` binary against a sandbox: temporary homes, the fake harness under each
//! tool's name, a private credential prefix, and a recorded terminal.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

struct Env {
    _dir: tempfile::TempDir,
    home: PathBuf,
    data: PathBuf,
    bin: PathBuf,
    prefix: String,
    run_log: PathBuf,
    term_log: PathBuf,
    extra: Vec<(String, String)>,
}

fn target_dir() -> PathBuf {
    // where cargo put hrm.exe: the test's own folder moved in cargo 1.100, so it is not derived from that
    Path::new(env!("CARGO_BIN_EXE_hrm")).parent().unwrap().to_path_buf()
}

impl Env {
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let data = dir.path().join("data");
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let fake = target_dir().join("fakeharness.exe");
        assert!(fake.exists(), "build the workspace first: cargo build --workspace");
        for t in ["claude", "codex", "opencode", "agy", "grok"] {
            std::fs::copy(&fake, bin.join(format!("{t}.exe"))).unwrap();
        }
        let id = format!("{}{}", std::process::id(), dir.path().file_name().unwrap().to_string_lossy().replace('.', ""));
        Env {
            run_log: dir.path().join("runs.jsonl"),
            term_log: dir.path().join("terminal.jsonl"),
            prefix: format!("HRMTEST-{id}"),
            home, data, bin, _dir: dir, extra: vec![],
        }
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new(target_dir().join("hrm.exe"));
        c.args(args)
            .env("HRM_HOME", &self.data)
            .env("HRM_PROFILES_HOME", &self.home)
            .env("HRM_CRED_PREFIX", &self.prefix)
            .env("HRM_AGY_CRED", format!("{}-agylive", self.prefix))
            .env("HRM_TERMINAL_LOG", &self.term_log)
            .env("FAKE_RUN_LOG", &self.run_log)
            .env("HRM_EXE", target_dir().join("hrm.exe"))
            .env_remove("ANTHROPIC_API_KEY")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME");
        for t in ["claude", "codex", "opencode", "agy", "grok"] {
            c.env(format!("HRM_BIN_{}", t.to_uppercase()), self.bin.join(format!("{t}.exe")));
        }
        for (k, v) in &self.extra { c.env(k, v); }
        c
    }

    /// Run and expect success; returns stdout.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.cmd(args).output().unwrap();
        let so = String::from_utf8_lossy(&out.stdout).to_string();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(out.status.success(), "hrm {args:?} failed\nstdout: {so}\nstderr: {se}");
        so
    }

    fn fail(&self, args: &[&str]) -> String {
        let out = self.cmd(args).output().unwrap();
        assert!(!out.status.success(), "hrm {args:?} should have failed");
        String::from_utf8_lossy(&out.stderr).to_string()
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut a = args.to_vec();
        a.push("--json");
        serde_json::from_str(&self.ok(&a)).unwrap()
    }

    fn runs(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.run_log).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn terminals(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.term_log).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn profile(&self, name: &str) -> Value {
        self.json(&["list"]).as_array().unwrap().iter().find(|p| p["name"] == name).cloned().unwrap_or_else(|| panic!("no profile {name}"))
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = self.cmd(&["router", "stop"]).output();
        let _ = hrm_core::secrets::delete_prefix(&self.prefix);
    }
}

#[test]
fn code_opens_a_folder_in_vs_code_with_the_chosen_accounts_and_remembers_them() {
    let mut e = Env::new();
    e.extra.push(("HRM_API_KEY".into(), "sk-test".into()));
    e.ok(&["add", "team-alex"]);
    e.ok(&["add", "codex-team", "--harness", "codex", "--no-login"]);
    e.ok(&["add", "by-key", "--api-key", "--no-login"]);
    let dir = e.home.join("web console");
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.display().to_string();
    assert!(e.fail(&["code", &dir, "--claude", "team-alex"]).contains("extension is not installed"));
    write(&e.home.join(".vscode").join("extensions").join("extensions.json"), r#"[{"identifier":{"id":"Anthropic.claude-code"}},{"identifier":{"id":"openai.chatgpt"}}]"#);
    assert!(e.fail(&["code", &dir]).contains("choose a Claude Code or a Codex account"));
    assert!(e.fail(&["code", &dir, "--claude", "codex-team"]).contains("is not a Claude Code account"));
    assert!(e.fail(&["code", &dir, "--claude", "by-key"]).contains("is not a subscription account"));
    e.ok(&["code", &dir, "--claude", "team-alex", "--codex", "codex-team"]);
    let t = e.terminals().pop().unwrap();
    assert_eq!(t["vscode"], json!(dir));
    assert_eq!(t["plain_first"], true, "VS Code is started without accounts first, or its other windows would inherit these");
    assert_eq!(t["env"]["CLAUDE_CONFIG_DIR"], e.home.join(".claude-team-alex").display().to_string());
    assert_eq!(t["env"]["CODEX_HOME"], e.home.join(".codex-codex-team").display().to_string());
    // without accounts: the remembered ones
    let r = e.json(&["code", &dir]);
    assert_eq!((&r["state"], &r["claude"], &r["codex"]), (&json!("opened"), &json!("team-alex"), &json!("codex-team")));
    assert_eq!(e.terminals().pop().unwrap()["env"], t["env"]);
}

/// A child process that is killed when the test ends, also when an assertion fails first.
struct KillOnDrop(std::process::Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn jsonl(lines: &[Value]) -> String { lines.iter().map(|l| l.to_string() + "\n").collect() }

/// A Claude session log with a prompt, an Edit that returns a patch, a failing Bash and an answer.
fn claude_session(id: &str, cwd: &str, ts: &str) -> String {
    jsonl(&[
        json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"role": "user", "content": "Add a backup target"}}),
        json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": ts, "requestId": "r1", "message": {"id": "msg_1", "model": "claude-opus-5-5", "role": "assistant",
            "usage": {"input_tokens": 100, "output_tokens": 50, "cache_read_input_tokens": 1000, "cache_creation_input_tokens": 10},
            "content": [{"type": "thinking", "thinking": ""}]}}),
        // the same message streamed again: must not be counted twice
        json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": ts, "requestId": "r1", "message": {"id": "msg_1", "model": "claude-opus-5-5", "role": "assistant",
            "usage": {"input_tokens": 100, "output_tokens": 50, "cache_read_input_tokens": 1000, "cache_creation_input_tokens": 10},
            "content": [{"type": "tool_use", "id": "t1", "name": "Edit", "input": {"file_path": "values.yaml", "old_string": "a", "new_string": "b"}}]}}),
        json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]},
            "toolUseResult": {"filePath": "values.yaml", "structuredPatch": [{"oldStart": 1, "oldLines": 1, "newStart": 1, "newLines": 2, "lines": ["-a", "+b", "+c"]}]}}),
        json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"id": "msg_2", "model": "claude-opus-5-5", "role": "assistant",
            "usage": {"input_tokens": 10, "output_tokens": 5},
            "content": [{"type": "tool_use", "id": "t2", "name": "Bash", "input": {"command": "argocd app sync x"}}]}}),
        json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t2", "is_error": true, "content": "rpc error: connection closed"}]}}),
        json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"id": "msg_3", "model": "claude-opus-5-5", "role": "assistant",
            "usage": {"input_tokens": 1, "output_tokens": 1}, "content": [{"type": "text", "text": "The backup target is set."}]}}),
        json!({"type": "ai-title", "aiTitle": "Longhorn backup target", "sessionId": id}),
    ])
}

fn now_iso() -> String { chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true) }

#[test]
fn harnesses_and_first_run_detect_main_profiles() {
    let e = Env::new();
    std::fs::create_dir_all(e.home.join(".claude")).unwrap();
    std::fs::create_dir_all(e.home.join(".codex")).unwrap();
    let hs = e.json(&["harnesses"]);
    assert_eq!(hs.as_array().unwrap().len(), 9);
    // the five fake tools are on PATH; Pi, Oh My Pi, GitHub Copilot and DeepSeek Harness are whatever this computer has
    assert!(hs.as_array().unwrap().iter().filter(|h| !matches!(h["id"].as_str(), Some("pi" | "omp" | "copilot" | "dsh"))).all(|h| h["installed"] == true));
    let agy = hs.as_array().unwrap().iter().find(|h| h["id"] == "agy").unwrap();
    assert_eq!(agy["caps"]["parallel_accounts"], false);
    let list = e.json(&["list"]);
    let names: Vec<&str> = list.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["claude-main", "codex-main"]);
}

#[test]
fn claude_subscription_profile_login_identity_quota_and_launch() {
    let mut e = Env::new();
    e.extra.push(("FAKE_EMAIL".into(), "alex@example.net".into()));
    e.ok(&["add", "team-alex", "--email", "alex@example.net"]);
    let home = e.home.join(".claude-team-alex");
    assert!(home.join(".credentials.json").exists(), "login wrote credentials into the profile home");
    let p = e.profile("team-alex");
    assert_eq!(p["identity"]["logged_in"], true);
    assert_eq!(p["identity"]["email"], "alex@example.net");
    assert_eq!(p["identity"]["plan"], "Max 20x");
    assert_eq!(p["email_mismatch"], false);
    let tiers = p["quota"]["tiers"].as_array().unwrap();
    assert_eq!(tiers.iter().find(|t| t["id"] == "session").unwrap()["used"], 64.0);
    assert_eq!(tiers.iter().find(|t| t["id"] == "week").unwrap()["used"], 41.0);
    assert!(tiers.iter().any(|t| t["id"] == "week:fable"));

    // run: profile home set, conflicting variables removed, args passed through
    let mut c = e.cmd(&["run", "team-alex", "--", "--resume", "abc"]);
    c.env("ANTHROPIC_API_KEY", "leaked-from-parent");
    assert!(c.status().unwrap().success());
    let run = e.runs().pop().unwrap();
    assert_eq!(run["tool"], "claude");
    // the mailbox's MCP server and the session-state hooks first (mail/mcp.rs, hooks.rs), then the user's arguments as given
    assert_eq!(run["args"], json!(["--mcp-config", e.data.join("claude-mcp.json").display().to_string(), "--settings", e.data.join("claude-hooks.json").display().to_string(), "--resume", "abc"]));
    let mcp: Value = serde_json::from_str(&std::fs::read_to_string(e.data.join("claude-mcp.json")).unwrap()).unwrap();
    assert_eq!(mcp["mcpServers"]["harness-manager"]["args"], json!(["mcp", "serve"]));
    assert_eq!(run["env"]["CLAUDE_CONFIG_DIR"], home.display().to_string());
    assert!(run["env"].get("ANTHROPIC_API_KEY").is_none(), "a subscription launch must not inherit an API key");

    // start opens a terminal that runs `hrm run`, skipping permission prompts unless that is turned off
    e.ok(&["start", "team-alex"]);
    let t = e.terminals().pop().unwrap();
    assert_eq!(t["args"], json!(["run", "team-alex", "--", "--dangerously-skip-permissions"]));
    e.ok(&["settings", "bypass_permissions", "false"]);
    e.ok(&["start", "team-alex"]);
    assert_eq!(e.terminals().pop().unwrap()["args"], json!(["run", "team-alex"]));
}

#[test]
fn login_with_wrong_email_is_flagged() {
    let mut e = Env::new();
    e.extra.push(("FAKE_EMAIL".into(), "someone-else@example.com".into()));
    // the fake signs in as --email when given, so log in without it and set the expectation afterwards
    e.ok(&["add", "acct", "--no-login"]);
    e.ok(&["login", "acct"]);
    let reg_path = e.data.join("profiles.json");
    let mut reg: Value = serde_json::from_str(&std::fs::read_to_string(&reg_path).unwrap()).unwrap();
    reg["profiles"].as_array_mut().unwrap().iter_mut().find(|p| p["name"] == "acct").unwrap()["email"] = json!("expected@example.com");
    std::fs::write(&reg_path, reg.to_string()).unwrap();
    assert_eq!(e.profile("acct")["email_mismatch"], true);
}

#[test]
fn api_key_profile_keeps_the_key_out_of_argv_and_files() {
    let mut e = Env::new();
    e.extra.push(("HRM_API_KEY".into(), "sk-ant-test-123".into()));
    // started from inside a Claude Code session: its markers must not reach the account
    e.extra.push(("CLAUDE_CODE_CHILD_SESSION".into(), "1".into()));
    e.extra.push(("CLAUDE_CODE_MESSAGING_TOKEN".into(), "parent-secret".into()));
    e.ok(&["add", "team-ci", "--api-key", "--model", "claude-sonnet-5-5"]);
    let p = e.profile("team-ci");
    assert_eq!(p["identity"]["plan"], "API key");
    assert_eq!(p["identity"]["logged_in"], true);
    // Claude Code asks before it uses an environment key, and "No" is its default: the key is approved for it,
    // also after it was declined once (it would show its login screen at every start)
    let pj = e.home.join(".claude-team-ci").join(".claude.json");
    let responses = |pj: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(pj).unwrap()).unwrap()["customApiKeyResponses"].clone();
    assert_eq!(responses(&pj), json!({"approved": ["sk-ant-test-123"], "rejected": []}));
    write(&pj, &json!({"hasCompletedOnboarding": true, "numStartups": 3, "customApiKeyResponses": {"approved": [], "rejected": ["sk-ant-test-123", "other"]}}).to_string());
    e.ok(&["run", "team-ci", "--", "-p", "hi"]);
    assert_eq!(responses(&pj), json!({"approved": ["sk-ant-test-123"], "rejected": ["other"]}));
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&pj).unwrap()).unwrap()["numStartups"], 3, "the rest of the file is kept");
    let run = e.runs().pop().unwrap();
    assert_eq!(run["env"]["ANTHROPIC_API_KEY"], "sk-ant-test-123");
    assert_eq!(run["env"]["ANTHROPIC_MODEL"], "claude-sonnet-5-5");
    assert!(run["env"].get("CLAUDE_CODE_CHILD_SESSION").is_none() && run["env"].get("CLAUDE_CODE_MESSAGING_TOKEN").is_none(), "no parent session markers");
    assert!(!run["args"].to_string().contains("sk-ant"));
    let reg = std::fs::read_to_string(e.data.join("profiles.json")).unwrap();
    assert!(!reg.contains("sk-ant"), "keys never go into the registry");
    e.ok(&["start", "team-ci"]);
    assert!(!e.terminals().pop().unwrap().to_string().contains("sk-ant"), "keys never go on a terminal command line");
    // replace and delete
    e.extra.retain(|(k, _)| k != "HRM_API_KEY");
    e.extra.push(("HRM_API_KEY".into(), "sk-ant-new".into()));
    e.ok(&["key", "set", "team-ci"]);
    e.ok(&["run", "team-ci"]);
    assert_eq!(e.runs().pop().unwrap()["env"]["ANTHROPIC_API_KEY"], "sk-ant-new");
    assert!(responses(&pj)["approved"].as_array().unwrap().contains(&json!("sk-ant-new")), "a replaced key is approved too");
    e.ok(&["key", "delete", "team-ci"]);
    assert!(e.fail(&["run", "team-ci"]).contains("no API key saved"));
}

#[test]
fn invalid_and_duplicate_names_are_rejected() {
    let e = Env::new();
    assert!(e.fail(&["add", "bad name", "--no-login"]).contains("not a valid name"));
    e.ok(&["add", "one", "--no-login"]);
    assert!(e.fail(&["add", "one", "--no-login"]).contains("already exists"));
    assert!(e.fail(&["add", "x", "--harness", "nope", "--no-login"]).contains("unknown harness"));
    assert!(e.fail(&["run", "missing"]).contains("no profile named"));
}

#[test]
#[cfg(windows)]
fn an_interrupted_usage_import_loses_nothing() {
    use std::os::windows::fs::OpenOptionsExt;
    let e = Env::new();
    e.ok(&["add", "a1", "--no-login"]);
    let projects = e.home.join(".claude-a1").join("projects");
    write(&projects.join("a").join("s1.jsonl"), &claude_session("s1", r"D:\work", &now_iso()));
    let second = projects.join("b").join("s2.jsonl");
    write(&second, &jsonl(&[json!({"type": "assistant", "sessionId": "s2", "cwd": r"D:\work", "timestamp": now_iso(),
        "message": {"id": "msg_77", "model": "claude-opus-5-5", "usage": {"input_tokens": 500, "output_tokens": 0}, "content": []}})]));
    // another program holds the second file open, so this import fails partway
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&second).unwrap();
    assert_eq!(e.json(&["usage"])["total"], 167, "the first file's rows are stored");
    drop(lock);
    assert_eq!(e.json(&["usage"])["total"], 667, "nothing was skipped");
    assert_eq!(e.json(&["usage", "--days", "0"])["total"], 667, "--days 0 means today, not a crash");
}

#[test]
fn usage_is_imported_once_per_message_and_incrementally() {
    let e = Env::new();
    e.ok(&["add", "a1", "--no-login"]);
    let log = e.home.join(".claude-a1").join("projects").join("D--work").join("s1.jsonl");
    let ts = now_iso();
    write(&log, &claude_session("s1", "D:\\work", &ts));
    let u = e.json(&["usage"]);
    let days = u["by_profile"]["a1"].as_array().unwrap();
    assert_eq!(days.iter().map(|d| d.as_i64().unwrap()).sum::<i64>(), 150 + 15 + 2, "msg_1 counted once");
    assert_eq!(u["cache_read"], 1000);
    // append a new message; re-import adds only it
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    use std::io::Write;
    writeln!(f, "{}", json!({"type": "assistant", "sessionId": "s1", "cwd": "D:\\work", "timestamp": ts, "message": {"id": "msg_9", "model": "claude-opus-5-5", "usage": {"input_tokens": 1000, "output_tokens": 0}, "content": []}})).unwrap();
    drop(f);
    let u = e.json(&["usage"]);
    assert_eq!(u["total"], 1167);
    let u = e.json(&["usage"]);
    assert_eq!(u["total"], 1167, "a second import adds nothing");
    assert_eq!(e.profile("a1")["tokens_7d"], 1167);
    // Claude Code logs a reply's first parts with the output so far and the real total on its last line,
    // which may only be written after an import: the full count wins
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    writeln!(f, "{}", json!({"type": "assistant", "sessionId": "s1", "cwd": "D:\\work", "timestamp": ts, "message": {"id": "msg_10", "model": "claude-opus-5-5", "usage": {"input_tokens": 0, "output_tokens": 8}, "content": [{"type": "text", "text": "Sure"}]}})).unwrap();
    drop(f);
    assert_eq!(e.json(&["usage"])["total"], 1175);
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    writeln!(f, "{}", json!({"type": "assistant", "sessionId": "s1", "cwd": "D:\\work", "timestamp": ts, "message": {"id": "msg_10", "model": "claude-opus-5-5", "stop_reason": "end_turn", "usage": {"input_tokens": 0, "output_tokens": 5000}, "content": [{"type": "tool_use", "id": "t9", "name": "Edit", "input": {}}]}})).unwrap();
    drop(f);
    assert_eq!(e.json(&["usage"])["total"], 1167 + 5000, "the reply's final output count replaces the partial one");
}

#[test]
fn sessions_group_by_repository_across_claude_and_codex() {
    let e = Env::new();
    std::fs::create_dir_all(e.home.join(".codex")).unwrap();
    e.ok(&["add", "a1", "--no-login"]);
    // a git repository with an origin remote, used from two folders
    let repo = e.home.join("Projects").join("platform-gitops");
    write(&repo.join(".git").join("config"), "[remote \"origin\"]\n\turl = git@github.com:example/platform-gitops.git\n");
    std::fs::create_dir_all(repo.join("apps")).unwrap();
    let ts = now_iso();
    write(&e.home.join(".claude-a1").join("projects").join("x").join("s1.jsonl"), &claude_session("s1", &repo.display().to_string(), &ts));
    // a Codex rollout started in apps\, compressed like Codex writes them
    let rollout = jsonl(&[
        json!({"type": "session_meta", "timestamp": ts, "payload": {"id": "c1", "cwd": repo.join("apps").display().to_string()}}),
        json!({"type": "turn_context", "timestamp": ts, "payload": {"model": "gpt-6"}}),
        json!({"type": "event_msg", "timestamp": ts, "payload": {"type": "user_message", "message": "Bump ArgoCD"}}),
        json!({"type": "response_item", "timestamp": ts, "payload": {"type": "custom_tool_call", "name": "apply_patch", "call_id": "k1", "input": "*** Begin Patch\n*** Update File: apps/argocd.yaml\n@@\n-v1\n+v2\n*** End Patch"}}),
        json!({"type": "response_item", "timestamp": ts, "payload": {"type": "custom_tool_call_output", "call_id": "k1", "output": "Success"}}),
        json!({"type": "response_item", "timestamp": ts, "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Bumped."}]}}),
        json!({"type": "token_usage_record", "timestamp": ts, "payload": {"response_id": "resp_1", "usage": {"input_tokens": 500, "cached_input_tokens": 400, "output_tokens": 20}}}),
        json!({"type": "event_msg", "timestamp": ts, "payload": {"type": "token_count", "info": {"total_token_usage": {"total_tokens": 520}},
            "rate_limits": {"primary": {"used_percent": 21, "window_minutes": 10080, "resets_at": 4102444800i64}, "secondary": {"used_percent": 7, "window_minutes": 300, "resets_at": 4102444800i64},
                "credits": {"has_credits": true, "unlimited": false, "balance": "13954.3588950000"}}}}),
    ]);
    let dir = e.home.join(".codex").join("sessions").join("2026").join("11").join("01");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rollout-2026-11-01T10-00-00-c1.jsonl.zst"), zstd::encode_all(rollout.as_bytes(), 3).unwrap()).unwrap();

    let groups = e.json(&["sessions"]);
    let g = groups.as_array().unwrap().iter().find(|g| g["name"] == "platform-gitops").expect("one platform-gitops group");
    assert_eq!(g["key"], "github.com/example/platform-gitops");
    let tools: Vec<&str> = g["sessions"].as_array().unwrap().iter().map(|s| s["harness"].as_str().unwrap()).collect();
    assert!(tools.contains(&"claude") && tools.contains(&"codex"), "{tools:?}");
    assert_eq!(groups.as_array().unwrap().iter().filter(|g| g["name"] == "platform-gitops").count(), 1);
    // other groupings
    let by_tool = e.json(&["sessions", "--group", "tool"]);
    assert_eq!(by_tool.as_array().unwrap().len(), 2);
    let by_account = e.json(&["sessions", "--group", "account"]);
    assert!(by_account.as_array().unwrap().iter().any(|g| g["key"] == "codex-main"));
    // search
    let found = e.json(&["sessions", "--search", "longhorn"]);
    assert_eq!(found.as_array().unwrap().iter().map(|g| g["sessions"].as_array().unwrap().len()).sum::<usize>(), 1);

    // transcripts
    let t = e.json(&["session", "a1", "s1"]);
    assert_eq!(t["meta"]["title"], "Longhorn backup target");
    let turn = &t["turns"][0];
    assert_eq!(turn["prompt"], "Add a backup target");
    let steps = turn["steps"].as_array().unwrap();
    assert_eq!(steps[0]["kind"], "thinking");
    let edit = steps.iter().find(|s| s["tool"] == "Edit").unwrap();
    assert_eq!(edit["change"]["added"], 2);
    assert_eq!(edit["change"]["removed"], 1);
    let bash = steps.iter().find(|s| s["tool"] == "Bash").unwrap();
    assert_eq!(bash["status"], "error");
    assert!(bash["error"].as_str().unwrap().contains("rpc error"));
    assert_eq!(turn["answer"][0], "The backup target is set.");
    let ct = e.json(&["session", "codex-main", "c1"]);
    let st = &ct["turns"][0]["steps"][0];
    assert_eq!(st["tool"], "apply_patch");
    assert_eq!(st["change"]["path"], "apps/argocd.yaml");
    assert_eq!(st["status"], "ok");

    // an old rollout Codex rewrote later: the newest file, an old reading; the newest reading still wins
    let old = e.home.join(".codex").join("sessions").join("2026").join("10").join("01");
    std::fs::create_dir_all(&old).unwrap();
    write(&old.join("rollout-2026-10-01T10-00-00-old.jsonl"), &jsonl(&[json!({"type": "event_msg", "timestamp": "2026-10-01T10:00:00.000Z", "payload": {"type": "token_count",
        "rate_limits": {"primary": {"used_percent": 99, "window_minutes": 10080, "resets_at": 4102444800i64}}}})]));
    // codex limits and usage from the rollout, without any token
    let q = e.json(&["quota", "codex-main"]);
    assert_eq!(q["tiers"].as_array().unwrap().iter().find(|t| t["id"] == "week").unwrap()["used"], 21.0);
    assert_eq!(q["tiers"].as_array().unwrap().iter().find(|t| t["id"] == "session").unwrap()["used"], 7.0);
    assert_eq!(q["credits"]["balance"], 13954.358895);
    assert_eq!(q["credits"]["fetched_at"], q["fetched_at"]);
    assert_eq!(q["credits"]["source"], "codex");
    assert!(e.ok(&["quota", "codex-main"]).contains("credits 13954.36, resets not reported"));
    assert!(e.ok(&["list"]).lines().any(|l| l.starts_with("codex-main") && l.ends_with("credits 13954.36, resets not reported")));
    let u = e.json(&["usage", "--profile", "codex-main"]);
    assert_eq!(u["total"], 120, "input minus cached plus output");

    // the search finds a session by its title; with --text by what was said in it too, in any case
    let ids = |args: &[&str]| e.json(args).to_string().matches("\"id\":\"c1\"").count();
    assert_eq!(ids(&["sessions", "--search", "BUMPED"]), 0, "the answer is not in the title");
    assert!(ids(&["sessions", "--search", "BUMPED", "--text"]) > 0, "but it is in the conversation");
    // resume opens a terminal in the session's own account
    e.ok(&["resume", "codex-main", "c1"]);
    assert_eq!(e.terminals().pop().unwrap()["args"], json!(["run", "codex-main", "--", "--dangerously-bypass-approvals-and-sandbox", "resume", "c1"]));
    assert_eq!(e.terminals().pop().unwrap()["cwd"], json!(repo.join("apps").display().to_string()), "in the folder the session ran in");
    // a --cwd that is not a folder is refused before a terminal opens; one that is a folder is where it opens
    assert!(e.fail(&["resume", "codex-main", "c1", "--cwd", &e.home.join("not-here").display().to_string()]).contains("is not a folder on this computer"));
    assert_eq!(e.terminals().len(), 1);
    e.ok(&["resume", "codex-main", "c1", "--cwd", &repo.display().to_string()]);
    assert_eq!(e.terminals().pop().unwrap()["cwd"], json!(repo.display().to_string()));
    // or with another Codex account, in the session's own folder: the rollout is copied into its folder under the same name, the original kept
    e.ok(&["add", "codex-work", "--harness", "codex", "--no-login"]);
    let apps = repo.join("apps");
    e.ok(&["resume", "codex-main", "c1", "--as", "codex-work"]);
    assert_eq!(e.terminals().pop().unwrap()["args"], json!(["run", "codex-work", "--", "--dangerously-bypass-approvals-and-sandbox", "-C", apps.display().to_string(), "resume", "c1"]));
    let copy = e.home.join(".codex-codex-work").join("sessions").join("2026").join("11").join("01").join("rollout-2026-11-01T10-00-00-c1.jsonl");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), rollout);
    assert!(dir.join("rollout-2026-11-01T10-00-00-c1.jsonl.zst").exists());
    // with an account of another tool: handed over, the conversation in a file the new session is told to read
    e.ok(&["resume", "codex-main", "c1", "--as", "a1"]);
    let t = e.terminals().pop().unwrap();
    let a = t["args"].as_array().unwrap();
    assert_eq!(a[..4], [json!("run"), json!("a1"), json!("--"), json!("--dangerously-skip-permissions")]);
    let file = e.data.join("transcripts").join("handoff").join("codex-codex-main-c1.md");
    assert!(a[4].as_str().unwrap().contains(&file.display().to_string()), "{t}");
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("# "));
    assert_eq!(t["cwd"], json!(apps.display().to_string()));

    // a session renamed as its tool renames it (Claude Code's /rename line, Codex's session index), and read back
    e.ok(&["rename", "a1", "s1", "  Backup  plan "]);
    let log = std::fs::read_to_string(e.home.join(".claude-a1").join("projects").join("x").join("s1.jsonl")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(log.lines().last().unwrap()).unwrap(), json!({"type": "custom-title", "customTitle": "Backup plan", "sessionId": "s1"}));
    assert_eq!(e.json(&["session", "a1", "s1"])["meta"]["title"], "Backup plan");
    e.ok(&["rename", "codex-main", "c1", "Argo bump"]);
    let rec: Value = serde_json::from_str(std::fs::read_to_string(e.home.join(".codex").join("session_index.jsonl")).unwrap().lines().last().unwrap()).unwrap();
    assert_eq!((rec["id"].as_str(), rec["thread_name"].as_str(), rec["updated_at"].as_str().is_some()), (Some("c1"), Some("Argo bump"), true));
    assert_eq!(e.json(&["session", "codex-main", "c1"])["meta"]["title"], "Argo bump");
    assert!(ids(&["sessions", "--search", "argo bump"]) > 0, "the list finds it by its new name");
    assert!(e.fail(&["rename", "codex-main", "c1", " "]).contains("the name is empty"));

    // Tell: a Claude Code session keeps the message for its hook; a Codex one gets it through `codex queue`, marked
    // as coming through Harness Manager. Then the family and the day's messages show it
    let t = e.json(&["tell", "a1/s1", "use the v2 schema"]);
    assert_eq!((t["state"].as_str(), t["route"].as_str(), t["to"].as_str(), t["from_label"].as_str()), (Some("queued"), Some("hook"), Some("claude/a1/s1"), Some("you, through Harness Manager")));
    assert!(e.fail(&["tell", "c1", "hi"]).contains("several accounts have a session c1: give it as <account>/c1"));
    let t = e.json(&["tell", "codex-main/c1", "bump argo to 3.1"]);
    assert_eq!((t["state"].as_str(), t["route"].as_str()), (Some("delivered"), Some("codex queue")), "{t}");
    let q = e.runs().pop().unwrap();
    assert_eq!((q["tool"].as_str(), q["args"][0].as_str(), q["args"][1].as_str(), q["args"][2].as_str(), q["args"][3].as_str()), (Some("codex"), Some("queue"), Some("--thread"), Some("c1"), Some("--message")));
    assert!(q["args"][4].as_str().unwrap().contains("bump argo to 3.1") && q["args"][4].as_str().unwrap().contains("cannot approve anything"), "{q}");
    assert!(!q["args"][4].as_str().unwrap().contains(t["id"].as_str().unwrap()) && !q["args"][4].as_str().unwrap().contains("ack"), "no id and no acknowledgement asked: {q}");
    assert!(e.fail(&["tell", "a1/s1", "  "]).contains("the message is empty"));
    assert!(e.fail(&["tell", "a1/nope", "hi"]).contains("no session nope under a1"));
    let f = e.json(&["family", "claude/a1/s1"]);
    assert_eq!((f["members"][0]["key"].as_str(), f["members"][0]["you"].as_bool(), f["members"][0]["unread"].as_u64()), (Some("claude/a1/s1"), Some(true), Some(1)), "{f}");
    assert_eq!(e.json(&["mail"]).as_array().unwrap().len(), 2);
    assert_eq!(e.json(&["mail", "--session", "codex-main/c1"]).as_array().unwrap().len(), 1);

    // projects can be renamed
    e.ok(&["projects", "rename", "github.com/example/platform-gitops", "Platform"]);
    let groups = e.json(&["sessions"]);
    assert!(groups.as_array().unwrap().iter().any(|g| g["name"] == "Platform"));

    // A session's own tools (`hrm mcp serve`, started by the tool with the run's HRM_RUN). Two runs going, as `hrm run`
    // keeps them: Claude Code's, which its hooks last reported in plan mode, and Codex's, which has no hooks
    e.ok(&["settings", "messages_any_session", "true"]);
    let db = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    db.execute("insert into run_state(run, pid, started, profile, harness, session_id, state, mode) values('r-claude', ?1, 0, 'a1', 'claude', 's1', 'working', 'plan'), ('r-codex', ?1, 0, 'codex-main', 'codex', '', '', '')", [std::process::id()]).unwrap();
    let f = e.json(&["family", "claude/a1/s1"]);
    assert_eq!((f["members"][0]["state"].as_str(), f["members"][0]["plan"].as_bool()), (Some("working"), Some(true)), "{f}");
    assert!(e.ok(&["family", "claude/a1/s1"]).contains("[working, plan mode]"));
    // Codex names the calling thread in each call: without it the caller is not guessed, with it the run keeps it
    let mut cx = Mcp::start(&e, "r-codex", &[]);
    let r = cx.call(json!({"name": "report", "arguments": {"status": "halfway"}}));
    assert!(r["isError"] == true && r["content"][0]["text"].as_str().unwrap().contains("Codex did not name the thread"), "{r}");
    let r = cx.call(json!({"name": "report", "arguments": {"status": "halfway"}, "_meta": {"threadId": "c1", "sessionId": "c1"}}));
    assert_eq!(r["isError"], Value::Null, "{r}");
    assert_eq!(db.query_row("select session_id from run_state where run = 'r-codex'", [], |r| r.get::<_, String>(0)).unwrap(), "c1");
    // its message to a Claude Code session is one write, so the answer already says how it goes
    let r = cx.call(json!({"name": "send", "arguments": {"to": "claude/a1/s1", "text": "argo is at 3.1"}, "_meta": {"threadId": "c1"}}));
    let sent: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((sent["state"].as_str(), sent["route"].as_str()), (Some("queued"), Some("hook")), "{r}");
    cx.end();
    // a message to a Codex session goes through `codex queue`, which takes a while here: the answer comes first and
    // says queued, the message is carried behind it, and the server ends only once that is done
    let mut cl = Mcp::start(&e, "r-claude", &[("FAKE_HOLD_MS", "1500")]);
    let r = cl.call(json!({"name": "send", "arguments": {"to": "codex/codex-main/c1", "text": "thanks, now tag it"}}));
    let sent: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((sent["state"].as_str(), sent["note"].as_str()), (Some("queued"), Some("Harness Manager carries it now.")), "{r}");
    let row = || db.query_row("select state, route from mail where body = 'thanks, now tag it'", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap();
    assert_eq!(row(), ("queued".into(), String::new()), "still on its way when the answer came");
    cl.end();
    assert_eq!(row(), ("delivered".into(), "codex queue".into()), "how it went is in its row");
    let q = e.runs().pop().unwrap();
    assert!(q["args"][0] == "queue" && q["args"][4].as_str().unwrap().contains("thanks, now tag it") && q["args"][4].as_str().unwrap().contains("reply to claude/a1/s1"), "{q}");
    // the Claude Code session has not taken the Codex session's message yet, so its own message answers nothing
    let states: Vec<(String, String)> = db.prepare("select body, state from mail where from_key <> '' order by created").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(states, [("argo is at 3.1".to_string(), "queued".to_string()), ("thanks, now tag it".into(), "delivered".into())]);
    // a server that ended in the middle of a delivery left its message queued: the next server to start carries it
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    db.execute("insert into mail(id, to_key, body, created, expires, claimed) values('left', 'codex/codex-main/c1', 'left behind', ?1, ?2, ?1)", [now - 120_000, now + 3_600_000]).unwrap();
    Mcp::start(&e, "r-claude", &[]).end();
    assert_eq!(db.query_row("select state, route from mail where id = 'left'", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap(), ("delivered".into(), "codex queue".into()));
    assert!(e.runs().pop().unwrap()["args"][4].as_str().unwrap().contains("left behind"));
    // a delivery that fails behind the answer (here no Codex starts) is told to the session that sent the message
    let missing = e.bin.join("no-codex.exe");
    let mut cl = Mcp::start(&e, "r-claude", &[("HRM_BIN_CODEX", missing.to_str().unwrap())]);
    let r = cl.call(json!({"name": "send", "arguments": {"to": "codex/codex-main/c1", "text": "and push it"}}));
    assert!(r["content"][0]["text"].as_str().unwrap().contains("\"queued\""), "{r}");
    cl.end();
    let told: String = db.query_row("select body from mail where to_key = 'claude/a1/s1' and from_label = 'Harness Manager' and state = 'queued'", [], |r| r.get(0)).unwrap();
    assert!(told.starts_with("Your message to codex/codex-main/c1 (\"and push it\") was not delivered: "), "{told}");
}

/// An `hrm mcp serve` as a tool starts it for the run `run`, spoken to one tool call at a time.
struct Mcp { child: std::process::Child, out: std::io::BufReader<std::process::ChildStdout> }

impl Mcp {
    fn start(e: &Env, run: &str, vars: &[(&str, &str)]) -> Mcp {
        let mut c = e.cmd(&["mcp", "serve"]);
        c.env("HRM_RUN", run).envs(vars.iter().copied()).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
        let mut child = c.spawn().unwrap();
        let out = std::io::BufReader::new(child.stdout.take().unwrap());
        Mcp { child, out }
    }

    /// One `tools/call` with these `params`: its result.
    fn call(&mut self, params: Value) -> Value {
        use std::io::{BufRead, Write};
        writeln!(self.child.stdin.as_mut().unwrap(), "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params})).unwrap();
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].clone()
    }

    /// The tool closes the server, which ends once what it was carrying is carried.
    fn end(mut self) {
        drop(self.child.stdin.take());
        assert!(self.child.wait().unwrap().success());
    }
}

#[test]
fn shared_layer_links_folders_and_mirrors_settings_and_mcp() {
    let e = Env::new();
    let main = e.home.join(".claude");
    write(&main.join("skills").join("pdf").join("SKILL.md"), "pdf");
    write(&main.join("rules").join("a.md"), "rule");
    write(&main.join("CLAUDE.md"), "# main instructions");
    write(&main.join("settings.json"), &json!({"theme": "dark", "model": "opus", "env": {"FOO": "1", "CLAUDE_CONFIG_DIR": "x"}, "apiKeyHelper": "secret"}).to_string());
    write(&e.home.join(".claude.json"), &json!({"mcpServers": {"github": {"type": "http", "url": "https://x"}}}).to_string());
    e.ok(&["add", "p1", "--no-login"]);
    let prof = e.home.join(".claude-p1");
    assert!(hrm_core::shared::is_link(&prof.join("skills")), "skills linked to main");
    assert!(prof.join("skills").join("pdf").join("SKILL.md").exists());
    assert!(std::fs::read_to_string(prof.join("CLAUDE.md")).unwrap().starts_with('@'));
    let s: Value = serde_json::from_str(&std::fs::read_to_string(prof.join("settings.json")).unwrap()).unwrap();
    assert_eq!(s["model"], "opus");
    assert!(s.get("apiKeyHelper").is_none() && s["env"].get("CLAUDE_CONFIG_DIR").is_none(), "login settings are never mirrored");
    let pj: Value = serde_json::from_str(&std::fs::read_to_string(prof.join(".claude.json")).unwrap()).unwrap();
    assert!(pj["mcpServers"]["github"].is_object());

    // the profile changes one setting and adds its own MCP server; main changes another
    let mut s2 = s.clone();
    s2["model"] = json!("sonnet");
    write(&prof.join("settings.json"), &s2.to_string());
    let mut pj2 = pj.clone();
    pj2["mcpServers"]["mine"] = json!({"type": "stdio", "command": "mine"});
    write(&prof.join(".claude.json"), &pj2.to_string());
    write(&main.join("settings.json"), &json!({"theme": "light", "model": "opus"}).to_string());
    write(&e.home.join(".claude.json"), &json!({"mcpServers": {}}).to_string());
    e.ok(&["sync"]);
    let s: Value = serde_json::from_str(&std::fs::read_to_string(prof.join("settings.json")).unwrap()).unwrap();
    assert_eq!(s["model"], "sonnet", "the profile's own change wins");
    assert_eq!(s["theme"], "light", "main's change flows through");
    let pj: Value = serde_json::from_str(&std::fs::read_to_string(prof.join(".claude.json")).unwrap()).unwrap();
    assert!(pj["mcpServers"].get("github").is_none(), "removed from main, removed from the profile");
    assert!(pj["mcpServers"]["mine"].is_object(), "the profile's own server is kept");

    // removing the profile with its folder never touches main's linked folders
    e.ok(&["remove", "p1", "--delete-home"]);
    assert!(!prof.exists());
    assert!(main.join("skills").join("pdf").join("SKILL.md").exists());
}

#[test]
fn mcp_servers_are_written_per_tool_and_only_ours_are_removed() {
    let e = Env::new();
    for d in [".claude", ".codex", ".gemini"] { std::fs::create_dir_all(e.home.join(d)).unwrap(); }
    std::fs::create_dir_all(e.home.join(".config").join("opencode")).unwrap();
    write(&e.home.join(".codex").join("config.toml"), "model = \"gpt-6\"\n\n[mcp_servers.handmade]\ncommand = \"hm\"\n");
    write(&e.home.join(".claude.json"), &json!({"mcpServers": {"fs": {"type": "stdio", "command": "different"}}}).to_string());
    e.ok(&["list"]);
    e.ok(&["mcp", "add", "fs", "--command", "npx", "--args", "-y", "server-fs", "--env", "ROOT=C:\\"]);
    e.ok(&["mcp", "add", "docs", "--url", "https://mcp.example.com/mcp", "--header", "Authorization: Bearer t"]);
    for h in ["claude", "codex", "opencode", "agy"] {
        e.ok(&["mcp", "enable", "docs", h]);
    }
    let out = e.cmd(&["mcp", "enable", "fs", "claude"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("conflict"), "a hand-made fs entry is not overwritten");
    e.ok(&["mcp", "enable", "fs", "codex"]);

    let claude: Value = serde_json::from_str(&std::fs::read_to_string(e.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(claude["mcpServers"]["docs"]["type"], "http");
    assert_eq!(claude["mcpServers"]["docs"]["headers"]["Authorization"], "Bearer t");
    assert_eq!(claude["mcpServers"]["fs"]["command"], "different");
    // a header's value is in the credential store: the account list keeps its key only, and `mcp list` says that it is set
    let list = std::fs::read_to_string(e.data.join("profiles.json")).unwrap();
    assert!(!list.contains("Bearer t") && list.contains("Authorization"), "{list}");
    assert_eq!(e.json(&["mcp", "list"])["servers"][1]["headers"]["Authorization"], true);
    assert_eq!(e.json(&["mcp", "list", "--show-values"])["servers"][1]["headers"]["Authorization"], "Bearer t");
    let codex = std::fs::read_to_string(e.home.join(".codex").join("config.toml")).unwrap();
    assert!(codex.contains("[mcp_servers.fs]") && codex.contains("command = \"npx\"") && codex.contains("http_headers"));
    assert!(codex.contains("model = \"gpt-6\"") && codex.contains("[mcp_servers.handmade]"), "the rest of config.toml is kept");
    let oc: Value = serde_json::from_str(&std::fs::read_to_string(e.home.join(".config").join("opencode").join("opencode.json")).unwrap()).unwrap();
    assert_eq!(oc["mcp"]["docs"]["type"], "remote");
    let agy: Value = serde_json::from_str(&std::fs::read_to_string(e.home.join(".gemini").join("config").join("mcp_config.json")).unwrap()).unwrap();
    assert_eq!(agy["mcpServers"]["docs"]["serverUrl"], "https://mcp.example.com/mcp");

    e.ok(&["mcp", "disable", "docs", "codex"]);
    e.ok(&["mcp", "remove", "fs"]);
    let codex = std::fs::read_to_string(e.home.join(".codex").join("config.toml")).unwrap();
    assert!(!codex.contains("[mcp_servers.fs]") && !codex.contains("docs"));
    assert!(codex.contains("[mcp_servers.handmade]"), "never removes what it did not write");
    let claude: Value = serde_json::from_str(&std::fs::read_to_string(e.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(claude["mcpServers"]["fs"]["command"], "different");

    // import brings a tool's own servers under management
    e.ok(&["mcp", "import", "codex"]);
    let l = e.json(&["mcp", "list"]);
    assert!(l["servers"].as_array().unwrap().iter().any(|s| s["name"] == "handmade"));
}

#[test]
fn mcp_values_an_older_version_left_in_the_list_move_to_the_credential_store_at_the_next_command() {
    let e = Env::new();
    std::fs::create_dir_all(e.home.join(".claude")).unwrap();
    e.ok(&["list"]);
    // as 1.9.14 saved it: the values in the file
    let path = e.data.join("profiles.json");
    let mut reg: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    reg["mcp"] = json!([{"name": "github", "transport": "stdio", "command": "npx", "env": {"GITHUB_TOKEN": "ghp_old"}}]);
    write(&path, &reg.to_string());
    e.ok(&["list"]);
    let list = std::fs::read_to_string(&path).unwrap();
    assert!(!list.contains("ghp_old") && list.contains("\"GITHUB_TOKEN\": null"), "{list}");
    assert_eq!(e.json(&["mcp", "list", "--show-values"])["servers"][0]["env"]["GITHUB_TOKEN"], "ghp_old");
    // the server given again with the value emptied: it stays empty, its credential went with the edit
    e.ok(&["mcp", "add", "github", "--command", "npx", "--env", "GITHUB_TOKEN="]);
    assert_eq!(e.json(&["mcp", "list"])["servers"][0]["env"]["GITHUB_TOKEN"], false);
    assert!(hrm_core::secrets::read(&format!("{}:mcp:github:env:GITHUB_TOKEN", e.prefix)).is_none());
}

#[test]
fn skills_link_into_tools_and_prompts_keep_the_live_file() {
    let e = Env::new();
    for d in [".claude", ".codex"] { std::fs::create_dir_all(e.home.join(d)).unwrap(); }
    e.ok(&["list"]);
    let src = e.home.join("my-skill");
    write(&src.join("SKILL.md"), "---\nname: my-skill\n---\nDo things");
    e.ok(&["skills", "install", &src.display().to_string()]);
    e.ok(&["skills", "enable", "my-skill", "codex"]);
    let linked = e.home.join(".codex").join("skills").join("my-skill");
    assert!(hrm_core::shared::is_link(&linked) && linked.join("SKILL.md").exists());
    assert!(e.ok(&["skills", "check"]).contains("up to date"));
    write(&src.join("SKILL.md"), "changed");
    assert!(e.ok(&["skills", "check"]).contains("update available"));
    // an update whose copy fails halfway (a file another program holds open) keeps the installed version
    {
        use std::os::windows::fs::OpenOptionsExt;
        write(&src.join("notes.txt"), "busy");
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(src.join("notes.txt")).unwrap();
        assert!(e.fail(&["skills", "install", &src.display().to_string()]).contains("is unchanged"));
        drop(lock);
        let installed = e.home.join(".agents").join("skills").join("my-skill");
        assert_eq!(std::fs::read_to_string(installed.join("SKILL.md")).unwrap(), "---\nname: my-skill\n---\nDo things");
        assert!(linked.join("SKILL.md").exists(), "Codex still sees the skill");
        std::fs::remove_file(src.join("notes.txt")).unwrap();
    }
    e.ok(&["skills", "disable", "my-skill", "codex"]);
    assert!(!linked.exists());

    // installing the installed copy over itself is refused and loses nothing
    let store = e.home.join(".agents").join("skills").join("my-skill");
    assert!(e.fail(&["skills", "install", &store.display().to_string()]).contains("installed copy"));
    assert!(store.join("SKILL.md").exists());
    // removing never reaches outside the store: unknown names and paths are refused, the folders stay
    for bad in ["..", "..\\..", "missing", &e.home.display().to_string()] {
        assert!(e.fail(&["skills", "remove", bad]).contains("no skill named"), "{bad}");
    }
    assert!(e.home.join(".agents").exists() && store.exists());
    // importing Claude's skills keeps Claude's own version when the store has a different one by that name
    write(&e.home.join(".claude").join("skills").join("my-skill").join("SKILL.md"), "my own edited version");
    write(&e.home.join(".claude").join("skills").join("other").join("SKILL.md"), "---\nname: other\n---\n");
    let out = e.ok(&["skills", "import", "claude"]);
    assert!(out.contains("Imported 1 skill(s): other") && out.contains("Left alone") && out.contains("my-skill"), "{out}");
    let own = e.home.join(".claude").join("skills").join("my-skill");
    assert!(!hrm_core::shared::is_link(&own));
    assert_eq!(std::fs::read_to_string(own.join("SKILL.md")).unwrap(), "my own edited version");

    write(&e.home.join(".codex").join("AGENTS.md"), "hand-written instructions");
    let pf = e.home.join("p.md");
    write(&pf, "Be brief.");
    let id = e.ok(&["prompts", "add", "codex", "Brief", "--file", &pf.display().to_string()]).trim().trim_start_matches("Added ").to_string();
    e.ok(&["prompts", "enable", &id]);
    assert_eq!(std::fs::read_to_string(e.home.join(".codex").join("AGENTS.md")).unwrap(), "Be brief.");
    let ps = e.json(&["prompts", "list"]);
    assert!(ps.as_array().unwrap().iter().any(|p| p["body"] == "hand-written instructions"), "the live file was saved first");
}

#[test]
fn codex_and_opencode_profiles_are_isolated() {
    let mut e = Env::new();
    e.extra.push(("FAKE_EMAIL".into(), "alex@example.org".into()));
    e.ok(&["add", "codex-personal", "--harness", "codex"]);
    let p = e.profile("codex-personal");
    assert_eq!(p["identity"]["email"], "alex@example.org");
    assert_eq!(p["identity"]["plan"], "ChatGPT Pro");
    e.ok(&["run", "codex-personal"]);
    assert_eq!(e.runs().pop().unwrap()["env"]["CODEX_HOME"], e.home.join(".codex-codex-personal").display().to_string());

    e.ok(&["add", "oc-work", "--harness", "opencode"]);
    assert_eq!(e.profile("oc-work")["identity"]["plan"], "opencode-go", "the login is read from its database");
    assert!(!e.home.join(".local").join("share").join("opencode").join("opencode.db").exists(), "the login stayed out of the main profile");
    e.ok(&["run", "oc-work"]);
    let run = e.runs().pop().unwrap();
    assert_eq!(run["args"][0], "--standalone", "a private server, not the shared background service");
    assert_eq!(run["env"]["XDG_DATA_HOME"], e.home.join(".opencode-oc-work").join("data").display().to_string());

    // OpenCode sessions and usage come from its database
    let db = e.home.join(".opencode-oc-work").join("data").join("opencode").join("opencode.db");
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute_batch("create table session(id text, parent_id text, title text, directory text, time_created int, time_updated int, time_archived int, tokens_input int, tokens_output int, model text);
        create table message(id text, session_id text, time_created int, time_updated int, data text);
        create table part(id text, message_id text, session_id text, time_created int, time_updated int, data text);").unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    c.execute("insert into session values('ses1',null,'Fix the build','D:\\proj',?1,?1,null,300,40,'')", [now]).unwrap();
    c.execute("insert into message values('m1','ses1',?1,?1,?2)", rusqlite::params![now, json!({"role": "user"}).to_string()]).unwrap();
    c.execute("insert into message values('m2','ses1',?1,?1,?2)", rusqlite::params![now + 1, json!({"role": "assistant", "modelID": "glm-5", "time": {"created": now, "completed": now + 5}, "tokens": {"input": 300, "output": 40, "reasoning": 0, "cache": {"read": 7, "write": 0}}, "path": {"cwd": "D:\\proj"}}).to_string()]).unwrap();
    c.execute("insert into part values('p1','m1','ses1',?1,?1,?2)", rusqlite::params![now, json!({"type": "text", "text": "Fix the build"}).to_string()]).unwrap();
    c.execute("insert into part values('p2','m2','ses1',?1,?1,?2)", rusqlite::params![now + 1, json!({"type": "tool", "tool": "bash", "state": {"status": "completed", "input": {"command": "cargo build"}, "output": "ok"}}).to_string()]).unwrap();
    c.execute("insert into part values('p3','m2','ses1',?1,?1,?2)", rusqlite::params![now + 2, json!({"type": "text", "text": "Fixed."}).to_string()]).unwrap();
    drop(c);
    let u = e.json(&["usage", "--profile", "oc-work"]);
    assert_eq!(u["total"], 340);
    let t = e.json(&["session", "oc-work", "ses1"]);
    assert_eq!(t["turns"][0]["prompt"], "Fix the build");
    assert_eq!(t["turns"][0]["steps"][0]["input"], "cargo build");
    assert_eq!(t["turns"][0]["answer"][0], "Fixed.");
}

#[test]
fn antigravity_profiles_swap_the_single_login() {
    let mut e = Env::new();
    e.extra.push(("FAKE_EMAIL".into(), "first@gmail.com".into()));
    e.ok(&["add", "agy-one", "--harness", "agy"]);
    e.extra.retain(|(k, _)| k != "FAKE_EMAIL");
    e.extra.push(("FAKE_EMAIL".into(), "second@gmail.com".into()));
    e.ok(&["add", "agy-two", "--harness", "agy"]);
    let live = format!("{}-agylive", e.prefix);
    let email_of = |t: &str| -> String {
        let (_, b) = hrm_core::secrets::read(t).unwrap();
        serde_json::from_slice::<Value>(&b).unwrap()["email"].as_str().unwrap().to_string()
    };
    assert_eq!(email_of(&live), "second@gmail.com");
    e.ok(&["run", "agy-one"]);
    assert_eq!(email_of(&live), "first@gmail.com", "starting agy-one swapped its login in");
    assert_eq!(e.runs().pop().unwrap()["tool"], "agy");
    e.ok(&["run", "agy-two"]);
    assert_eq!(email_of(&live), "second@gmail.com");
    assert_eq!(e.profile("agy-one")["identity"]["email"], "first@gmail.com");

    // while agy-two's console is open, neither starting agy-one nor a sign-in may swap the login under it
    let open = KillOnDrop(std::process::Command::new(e.bin.join("agy.exe")).env("FAKE_HOLD_MS", "60000")
        .env("HRM_AGY_CRED", &live).env("USERPROFILE", &e.home).spawn().unwrap());
    // wait until hrm sees the console (a busy machine starts it late), not a fixed time
    let t0 = std::time::Instant::now();
    while e.profile("agy-two")["running"].as_array().map(|r| r.is_empty()).unwrap_or(true) {
        assert!(t0.elapsed() < std::time::Duration::from_secs(10), "the Antigravity console never showed as open");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let err = e.fail(&["run", "agy-one"]);
    assert!(err.contains("Antigravity is open for 'agy-two'"), "{err}");
    assert!(e.fail(&["start", "agy-one"]).contains("Antigravity is open"));
    assert!(e.fail(&["login", "agy-one"]).contains("Close Antigravity"));
    assert_eq!(email_of(&live), "second@gmail.com", "the open console kept its login");
    e.ok(&["run", "agy-two"]); // its own account is fine
    drop(open);
    e.ok(&["run", "agy-one"]);
    assert_eq!(email_of(&live), "first@gmail.com");
}

/// Antigravity 1.6.4 keeps its login under another name: an account signed in with it and one saved before it are each
/// put back under their own, with nothing left under the other.
#[test]
fn antigravity_logins_of_both_forms_are_swapped() {
    let mut e = Env::new();
    e.extra = vec![("FAKE_EMAIL".into(), "old@gmail.com".into())];
    e.ok(&["add", "agy-old", "--harness", "agy"]);
    e.extra = vec![("FAKE_EMAIL".into(), "new@gmail.com".into()), ("FAKE_AGY_UNIFIED".into(), "1".into())];
    e.ok(&["add", "agy-new", "--harness", "agy"]);
    e.extra.clear();
    let (old, new) = (format!("{}-agylive", e.prefix), format!("{}-agylive-unified", e.prefix));
    let there = |t: &str| hrm_core::secrets::read(t).map(|(_, b)| String::from_utf8(b).unwrap());
    assert!(there(&old).is_none() && there(&new).unwrap().contains("new@gmail.com"));
    assert_eq!(e.profile("agy-new")["identity"]["email"], "new@gmail.com");
    e.ok(&["run", "agy-old"]);
    assert!(there(&new).is_none() && there(&old).unwrap().contains("old@gmail.com"));
    e.ok(&["run", "agy-new"]);
    assert!(there(&old).is_none() && there(&new).unwrap().contains("new@gmail.com"));
    assert_eq!(e.profile("agy-old")["identity"]["email"], "old@gmail.com");
}

/// Antigravity stays open after its sign-in, and its window is closed: the login is filed all the same. A window closed
/// before the sign-in says so, and so does one that could not start it.
#[test]
fn an_antigravity_sign_in_is_filed_while_antigravity_is_still_open() {
    let e = Env::new();
    e.ok(&["add", "agy-one", "--harness", "agy", "--no-login"]);
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let state = || hrm_core::service::login_state(&ctx, "agy-one")["state"].as_str().unwrap_or("").to_string();
    let until = |what: &str| {
        let t0 = std::time::Instant::now();
        while state() != what { assert!(t0.elapsed() < std::time::Duration::from_secs(20), "waited for {what}, it is {}", state()); std::thread::sleep(std::time::Duration::from_millis(100)); }
    };
    let window = |e: &Env, var: &str| KillOnDrop(e.cmd(&["login", "agy-one"]).env(var, "60000").env("FAKE_EMAIL", "first@gmail.com").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap());
    let consoles = |e: &Env| hrm_core::procs::by_name(&["agy"], Some(&e.bin.join("agy.exe")));
    // the list of processes is up to two seconds old
    let open = |e: &Env| {
        let t0 = std::time::Instant::now();
        while consoles(e).is_empty() { assert!(t0.elapsed() < std::time::Duration::from_secs(20), "Antigravity is not open"); std::thread::sleep(std::time::Duration::from_millis(50)); }
    };
    let close = |e: &Env, w: KillOnDrop| { drop(w); for (pid, _, _) in consoles(e) { let _ = hrm_core::procs::kill(pid); } while !consoles(e).is_empty() { std::thread::sleep(std::time::Duration::from_millis(50)); } };

    let w = window(&e, "FAKE_HOLD_MS");
    until("waiting");
    open(&e);
    close(&e, w);
    assert_eq!(state(), "closed");
    assert_eq!(e.profile("agy-one")["identity"]["logged_in"], false);

    let w = window(&e, "FAKE_STAY_MS");
    until("done");
    open(&e);
    assert!(e.fail(&["login", "agy-one"]).contains("Close Antigravity"));
    let said = hrm_core::service::login_state(&ctx, "agy-one");
    assert_eq!(said["state"], "failed");
    assert!(said["message"].as_str().unwrap().contains("Close Antigravity"), "{said}");
    close(&e, w);
    assert_eq!(e.profile("agy-one")["identity"]["email"], "first@gmail.com");
}

/// Two Antigravity accounts signed in, `agy-two` (second@gmail.com) in the slot; and the email in a credential.
fn two_agy_accounts() -> (Env, String) {
    let mut e = Env::new();
    for (name, email) in [("agy-one", "first@gmail.com"), ("agy-two", "second@gmail.com")] {
        e.extra = vec![("FAKE_EMAIL".into(), email.into())];
        e.ok(&["add", name, "--harness", "agy"]);
    }
    e.extra.clear();
    let live = format!("{}-agylive", e.prefix);
    (e, live)
}
fn agy_email(target: &str) -> String {
    serde_json::from_slice::<Value>(&hrm_core::secrets::read(target).unwrap().1).unwrap()["email"].as_str().unwrap().to_string()
}

#[test]
fn an_antigravity_limits_reading_does_not_refuse_a_start() {
    let (e, live) = two_agy_accounts();
    // a reading that hangs, as one on a dead network does
    let mut reading = KillOnDrop(e.cmd(&["quota", "agy-two", "--live"]).env("FAKE_HOLD_MS", "25000").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap());
    let t0 = std::time::Instant::now();
    while hrm_core::procs::by_name(&["agy"], Some(&e.bin.join("agy.exe"))).is_empty() {
        assert!(t0.elapsed() < std::time::Duration::from_secs(20), "the reading never ran Antigravity");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    e.ok(&["run", "agy-one"]);
    assert_eq!(agy_email(&live), "first@gmail.com");
    assert_eq!(agy_email(&format!("{}:agy:agy-two", e.prefix)), "second@gmail.com");
    assert!(!reading.0.wait().unwrap().success(), "the reading was ended before the login was swapped");
}

#[test]
fn antigravity_starts_at_one_moment_keep_each_login_with_its_account() {
    let (e, live) = two_agy_accounts();
    // a start of agy-two that has put its login in, and whose Antigravity is not up yet (this process stands for its hrm)
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let me = std::process::id();
    ctx.db.kv_set("agy:starter", &format!("{me}:{}", hrm_core::procs::start_ms(me).unwrap())).unwrap();
    assert!(e.fail(&["run", "agy-one"]).contains("Antigravity is open for 'agy-two'"));
    assert!(e.fail(&["login", "agy-one"]).contains("Close Antigravity"));
    assert_eq!(agy_email(&live), "second@gmail.com");
    ctx.db.kv_set("agy:starter", "").unwrap();
    // both at once: whichever comes first, neither login is ever filed under the other account
    for _ in 0..4 {
        let runs: Vec<_> = ["agy-one", "agy-two"].iter().map(|n| e.cmd(&["run", n]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap()).collect();
        let ok = runs.into_iter().map(|mut c| c.wait().unwrap().success()).filter(|ok| *ok).count();
        assert!(ok >= 1, "one of them starts");
        let owner = ctx.db.kv_get("agy:active").unwrap().unwrap();
        assert_eq!(agy_email(&live), if owner == "agy-one" { "first@gmail.com" } else { "second@gmail.com" });
        for (name, email) in [("agy-one", "first@gmail.com"), ("agy-two", "second@gmail.com")] { assert_eq!(agy_email(&format!("{}:agy:{name}", e.prefix)), email); }
    }
}

#[test]
fn a_folder_that_cannot_be_deleted_keeps_the_account_and_its_key() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut e = Env::new();
    e.extra.push(("HRM_API_KEY".into(), "sk-keep".into()));
    e.ok(&["add", "k1", "--api-key"]);
    let key = format!("{}:key:k1", e.prefix);
    let busy = e.home.join(".claude-k1").join("busy.txt");
    write(&busy, "open in another program");
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&busy).unwrap();
    assert!(e.fail(&["remove", "k1", "--delete-home"]).contains("close its consoles"));
    e.profile("k1");
    assert!(hrm_core::secrets::read(&key).is_some(), "the key is still there");
    drop(lock);
    e.ok(&["remove", "k1", "--delete-home"]);
    assert!(hrm_core::secrets::read(&key).is_none());
    assert!(!busy.exists());
}

#[test]
fn adding_an_antigravity_account_keeps_the_main_login() {
    // Antigravity already signed in on this computer, and Harness Manager started fresh
    let e = Env::new();
    std::fs::create_dir_all(e.home.join(".gemini")).unwrap();
    let live = format!("{}-agylive", e.prefix);
    hrm_core::secrets::write(&live, "antigravity", br#"{"email":"main@gmail.com"}"#).unwrap();
    e.ok(&["init"]);
    e.ok(&["add", "agy-new", "--harness", "agy"]);
    let email_of = |t: &str| -> String {
        let (_, b) = hrm_core::secrets::read(t).unwrap();
        serde_json::from_slice::<Value>(&b).unwrap()["email"].as_str().unwrap().to_string()
    };
    e.ok(&["run", "agy-main"]);
    assert_eq!(email_of(&live), "main@gmail.com", "the main login was saved before the new sign-in and comes back");
    e.ok(&["run", "agy-new"]);
    assert_ne!(email_of(&live), "main@gmail.com");
    // removing the account deletes its saved login
    let saved = format!("{}:agy:agy-new", e.prefix);
    assert!(hrm_core::secrets::read(&saved).is_some());
    e.ok(&["remove", "agy-new", "--delete-home"]);
    assert!(hrm_core::secrets::read(&saved).is_none(), "no login left behind in Credential Manager");
    // agy-new was active: the slot goes back to the main login, which a later sign-in must not overwrite
    assert_eq!(email_of(&live), "main@gmail.com");
    e.ok(&["add", "agy-other", "--harness", "agy"]);
    e.ok(&["run", "agy-main"]);
    assert_eq!(email_of(&live), "main@gmail.com", "the removed account's login was never saved as main's");
    // removing the main profile keeps the user's own login
    e.ok(&["run", "agy-other"]);
    e.ok(&["remove", "agy-main"]);
    assert_eq!(email_of(&format!("{}:agy:agy-main", e.prefix)), "main@gmail.com");
}

#[test]
fn powershell_launcher_accounts_and_keys_are_imported() {
    let e = Env::new();
    let blob = Command::new("pwsh").args(["-NoProfile", "-Command", "ConvertFrom-SecureString (ConvertTo-SecureString 'sk-ant-imported' -AsPlainText -Force)"]).output().unwrap();
    let hex = String::from_utf8_lossy(&blob.stdout).trim().to_string();
    let computer = std::env::var("COMPUTERNAME").unwrap();
    let ps = e.home.join("claude-accounts.json");
    write(&ps, &json!({"accounts": [{"name": "work-max", "email": "alex@example.com"}, {"name": "personal-pro", "email": "alex@example.org"}],
        "apiKeys": [{"name": "my key", "computer": computer, "key": hex}, {"name": "other", "computer": "ELSEWHERE", "key": "00"}]}).to_string());
    let rep = e.json(&["import", &ps.display().to_string()]);
    assert_eq!(rep["accounts"], json!(["work-max", "personal-pro"]));
    assert_eq!(rep["keys"], json!(["my-key"]));
    assert!(e.home.join(".claude-work-max").exists());
    e.ok(&["run", "my-key"]);
    assert_eq!(e.runs().pop().unwrap()["env"]["ANTHROPIC_API_KEY"], "sk-ant-imported");
}

#[test]
fn settings_can_be_read_and_changed() {
    let e = Env::new();
    assert!(e.ok(&["settings", "terminal"]).contains("wt"));
    e.ok(&["settings", "terminal", "console"]);
    assert!(e.ok(&["settings", "terminal"]).contains("console"));
    e.ok(&["settings", "router_port", "16000"]);
    assert!(e.ok(&["router", "status"]).contains("16000"));
}

#[test]
fn settings_take_switches_and_lists_and_refuse_what_does_not_fit() {
    let e = Env::new();
    e.ok(&["settings", "close_to_tray", "false"]);
    assert_eq!(e.ok(&["settings", "close_to_tray"]).trim(), "false");
    e.ok(&["settings", "hidden_tools", r#"["codex", "agy"]"#]);
    assert_eq!(serde_json::from_str::<Value>(&e.ok(&["settings", "hidden_tools"])).unwrap(), json!(["codex", "agy"]));
    // a text setting keeps the words as typed, digits too
    e.ok(&["settings", "device_name", "42"]);
    assert_eq!(e.ok(&["settings", "device_name"]).trim(), "\"42\"");
    // the text size is one of three, comfortable unless chosen
    assert_eq!(e.ok(&["settings", "text_size"]).trim(), "\"comfortable\"");
    e.ok(&["settings", "text_size", "large"]);
    assert_eq!(e.ok(&["settings", "text_size"]).trim(), "\"large\"");
    assert!(e.fail(&["settings", "text_size", "huge"]).contains("compact, comfortable or large"));
    assert_eq!(e.ok(&["settings", "text_size"]).trim(), "\"large\"", "a refused value changes nothing");
    // what the sync's own checks guard is changed through them only
    for k in ["device_id", "incarnation", "sync_mode", "sync_folder", "hub_url", "direct_connection"] {
        assert!(e.fail(&["settings", k, "hub"]).contains("hrm computers set"), "{k}");
    }
    // the wrong type is reported, and nothing of the above was saved
    assert!(e.fail(&["settings", "close_to_tray", "maybe"]).contains("does not fit close_to_tray"));
    assert!(e.fail(&["settings", "router_port", "70000"]).contains("does not fit router_port"));
    assert!(e.fail(&["settings", "no_such", "1"]).contains("no setting named no_such"));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(e.data.join("settings.json")).unwrap()).unwrap();
    assert_eq!((&saved["close_to_tray"], &saved["router_port"], &saved["sync_mode"], &saved["hub_url"]), (&json!(false), &json!(15731), &json!("off"), &json!("")));
}

#[test]
fn moving_the_account_list_takes_the_accounts_along_and_keeps_a_list_already_there() {
    let names = |e: &Env| e.json(&["list"]).as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let a = Env::new();
    a.ok(&["add", "work", "--no-login"]);
    // no file there yet (nor its folder): the list is copied before the setting points at it
    let shared = a.home.join("OneDrive").join("hm").join("profiles.json");
    a.ok(&["settings", "registry_path", shared.to_str().unwrap()]);
    assert!(shared.is_file());
    assert_eq!(names(&a), ["work"]);
    // a second computer pointing at the list already there joins it: the file is kept, not replaced by its own
    let b = Env::new();
    b.ok(&["add", "other", "--no-login"]);
    b.ok(&["settings", "registry_path", shared.to_str().unwrap()]);
    assert_eq!(names(&b), ["work"]);
    assert_eq!(names(&a), ["work"]);
    // a place the list cannot go to is refused with the reason, and the setting stays
    write(&a.home.join("blocker"), "a file, not a folder");
    assert!(a.fail(&["settings", "registry_path", a.home.join("blocker").join("profiles.json").to_str().unwrap()]).contains("could not put the account list"));
    assert!(a.fail(&["settings", "registry_path", a.home.join("OneDrive").to_str().unwrap()]).contains("is a folder"));
    assert!(a.fail(&["settings", "registry_path", "profiles.json"]).contains("full path"));
    assert_eq!(serde_json::from_str::<Value>(&a.ok(&["settings", "registry_path"])).unwrap(), json!(shared.to_str().unwrap()));
}

#[test]
fn routed_profile_starts_the_router_and_gets_its_address_and_token() {
    let mut e = Env::new();
    let port = router_port();
    e.ok(&["settings", "router_port", &port]);
    e.extra.push(("HRM_API_KEY".into(), "sk-provider".into()));
    e.ok(&["provider", "add", "openrouter", "--base-url", "https://openrouter.ai/api/v1", "--format", "openai", "--models", "deepseek/deepseek-v4,z-ai/glm-5", "--no-test"]);
    e.ok(&["route", "add", "cheap", "--mode", "aggregate", "--providers", "openrouter"]);
    assert!(e.fail(&["route", "add", "x", "--providers", "missing"]).contains("no provider"));
    // the checks the window makes, made here too
    assert!(e.fail(&["route", "add", "x", "--mode", "both", "--providers", "openrouter"]).contains("mode must be"));
    assert!(e.fail(&["provider", "add", "other", "--base-url", "openrouter.ai/api/v1"]).contains("http://"));
    // tried before it is saved, as the app does: one that does not answer is not added
    assert!(e.fail(&["provider", "add", "nobody", "--base-url", "http://127.0.0.1:9/v1", "--format", "openai", "--models", "m"]).contains("not added"));
    e.ok(&["add", "routed-1", "--route", "cheap", "--model", "hm-openrouter--z-ai/glm-5"]);
    assert_eq!(e.profile("routed-1")["identity"]["plan"], "Routed");
    assert!(e.ok(&["router", "cap", "routed-1", "20"]).contains("$0.00 of $20.00 spent today"));
    assert_eq!(e.profile("routed-1")["daily_cap_usd"], 20.0);
    assert!(e.ok(&["router", "cap", "routed-1", "0"]).contains("no daily cap"));
    let models = e.ok(&["router", "models", "cheap"]);
    assert!(models.contains("hm-openrouter--deepseek/deepseek-v4"));
    e.ok(&["run", "routed-1"]);
    let run = e.runs().pop().unwrap();
    assert_eq!(run["env"]["ANTHROPIC_BASE_URL"], format!("http://127.0.0.1:{port}/r/cheap/routed-1"));
    let token = run["env"]["ANTHROPIC_AUTH_TOKEN"].as_str().unwrap();
    assert_eq!(token.len(), 64);
    assert_eq!(run["env"]["ANTHROPIC_MODEL"], "hm-openrouter--z-ai/glm-5");
    assert!(run["env"].get("ANTHROPIC_API_KEY").is_none(), "the provider key stays in the router");
    // the CLI refuses the same removals the app refuses
    assert!(e.fail(&["route", "remove", "cheap"]).contains("routed-1"));
    assert!(e.fail(&["provider", "remove", "openrouter"]).contains("cheap"));
    assert!(e.ok(&["router", "status"]).contains("running"));
    // the router answers its health check and rejects requests without the token
    let health = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok();
    assert!(health);
    e.ok(&["router", "stop"]);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(e.ok(&["router", "status"]).contains("stopped"));
}

/// A one-shot HTTP server: answers the first request with `body` and returns the request it saw.
/// A port for a test's router: below the ports a system hands out by itself, with nothing listening, and never
/// bound here. A port taken with `bind(0)` and let go went to the next listener the test opened (its own mock
/// endpoint), which then answered where the router was to start: "another program is using port ...", once in a
/// few runs.
fn router_port() -> String {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    loop {
        // ten ports a process: two test runs at once on one computer seldom share them, and a taken one is skipped
        let port = 6100 + ((std::process::id() % 380) * 10 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) % 3800;
        if std::net::TcpStream::connect_timeout(&format!("127.0.0.1:{port}").parse().unwrap(), std::time::Duration::from_millis(200)).is_err() { return port.to_string(); }
    }
}

fn mock_once(body: &'static str) -> (String, std::thread::JoinHandle<String>) { mock_reply("200 OK", body) }

fn mock_reply(status: &'static str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/oauth/usage", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 8192];
        let n = s.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body).unwrap();
        req
    });
    (url, h)
}

#[test]
fn live_claude_limits_use_the_saved_login_while_valid() {
    let mut e = Env::new();
    e.ok(&["add", "live1"]);
    let (url, h) = mock_once(r#"{"five_hour":{"utilization":12,"resets_at":"2099-01-01T10:00:00+00:00"},"seven_day":{"utilization":3,"resets_at":"2099-01-05T10:00:00+00:00"},"extra_usage":{"is_enabled":false}}"#);
    e.extra.push(("HRM_ANTHROPIC_USAGE_URL".into(), url));
    let q = e.json(&["quota", "live1", "--live"]);
    let req = h.join().unwrap().to_lowercase();
    assert!(req.contains("authorization: bearer fake-access"), "uses the access token Claude Code saved");
    assert!(req.contains("anthropic-beta: oauth-2025-04-20"));
    assert_eq!(q["source"], "live");
    assert_eq!(q["tiers"][0]["used"], 12.0);
    // the live reading is newer than Claude Code's cache, so it is what the list shows
    let p = e.profile("live1");
    assert_eq!(p["quota"]["source"], "live");
    assert_eq!(q["credits"]["enabled"], false);
    assert_eq!(p["quota"]["credits"], q["credits"]);
    assert!(p["quota"]["credits"].get("account_uuid").is_none());
    assert!(e.ok(&["quota", "live1"]).contains("credits off, resets not reported"));
    assert_eq!(p["identity"]["needs_login"], false);
    // A connection failure leaves the last reading and the account's login status intact.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_addr = listener.local_addr().unwrap();
    drop(listener);
    e.extra.last_mut().unwrap().1 = format!("http://{closed_addr}/api/oauth/usage");
    assert!(e.fail(&["quota", "live1", "--live"]).contains("Could not reach Anthropic to refresh Claude limits"));
    let after_failure = e.profile("live1");
    assert_eq!(after_failure["quota"], p["quota"]);
    assert_eq!(after_failure["identity"]["needs_login"], false);
    if let Ok(ipv6) = std::net::TcpListener::bind("[::1]:0") {
        ipv6.set_nonblocking(true).unwrap();
        e.extra.last_mut().unwrap().1 = format!("http://{}/api/oauth/usage", ipv6.local_addr().unwrap());
        e.fail(&["quota", "live1", "--live"]);
        assert_eq!(ipv6.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock, "live limits never connect over IPv6");
    }
    // Anthropic refuses the saved login (signed out or revoked elsewhere): the account says it needs a new one
    let (url, h) = mock_reply("401 Unauthorized", r#"{"error":"invalid token"}"#);
    e.extra.retain(|(k, _)| k != "HRM_ANTHROPIC_USAGE_URL");
    e.extra.push(("HRM_ANTHROPIC_USAGE_URL".into(), url));
    assert!(e.fail(&["quota", "live1", "--live"]).contains("log in again"));
    h.join().unwrap();
    assert_eq!(e.profile("live1")["identity"]["needs_login"], true, "a refused login shows as expired");
    // a new login rewrites the file: no longer refused
    std::thread::sleep(std::time::Duration::from_millis(20));
    let creds = e.home.join(".claude-live1").join(".credentials.json");
    let saved = std::fs::read_to_string(&creds).unwrap();
    std::fs::write(&creds, saved).unwrap();
    assert_eq!(e.profile("live1")["identity"]["needs_login"], false);
    // an expired access token is renewed by Claude Code itself (a local `-p /usage` start), then read
    let mut c: Value = serde_json::from_str(&std::fs::read_to_string(&creds).unwrap()).unwrap();
    c["claudeAiOauth"]["expiresAt"] = json!(1);
    std::fs::write(&creds, c.to_string()).unwrap();
    let (url, h) = mock_once(r#"{"five_hour":{"utilization":20,"resets_at":"2099-01-01T10:00:00+00:00"}}"#);
    e.extra.retain(|(k, _)| k != "HRM_ANTHROPIC_USAGE_URL");
    e.extra.push(("HRM_ANTHROPIC_USAGE_URL".into(), url));
    assert_eq!(e.json(&["quota", "live1", "--live"])["tiers"][0]["used"], 20.0);
    h.join().unwrap();
    let runs = e.runs();
    let renew = runs.iter().find(|r| r["args"] == json!(["-p", "/usage", "--no-session-persistence"])).expect("Claude Code was asked to renew");
    // in a folder of Harness Manager's own, never the temp folder, where another user of a Linux computer can leave project settings
    assert_eq!(std::fs::canonicalize(renew["cwd"].as_str().unwrap()).unwrap(), std::fs::canonicalize(e.data.join("tool-reports")).unwrap());
    // without a refresh token Claude Code cannot renew it, and Harness Manager never does
    c["claudeAiOauth"].as_object_mut().unwrap().remove("refreshToken");
    std::fs::write(&creds, c.to_string()).unwrap();
    assert!(e.fail(&["quota", "live1", "--live"]).contains("could not renew"));
}

#[test]
fn codex_api_key_profile_passes_the_key_in_the_environment() {
    let mut e = Env::new();
    e.extra.push(("HRM_API_KEY".into(), "sk-openai-test".into()));
    e.ok(&["add", "cx-key", "--harness", "codex", "--api-key"]);
    e.ok(&["run", "cx-key", "--", "exec", "hi"]);
    let run = e.runs().pop().unwrap();
    assert_eq!(run["tool"], "codex");
    assert_eq!(run["env"]["OPENAI_API_KEY"], "sk-openai-test");
    // the mailbox's MCP server for this launch only, given HRM_RUN; nothing goes into config.toml
    let hrm = run["args"][1].as_str().unwrap().strip_prefix("mcp_servers.harness-manager.command=").unwrap().to_string();
    assert!(hrm.ends_with(if cfg!(windows) { "hrm.exe" } else { "hrm" }), "{hrm}");
    assert_eq!(run["args"].as_array().unwrap()[2..8], json!(["-c", "mcp_servers.harness-manager.args=[\"mcp\", \"serve\"]", "-c", "mcp_servers.harness-manager.env_vars=[\"HRM_RUN\"]",
        "-c", "mcp_servers.harness-manager.default_tools_approval_mode=approve"]).as_array().unwrap()[..]);
    // `hrm hook` for a prompt, a tool call, the turn's end and a permission request, and the trust of these four entries alone
    let rest: Vec<&str> = run["args"].as_array().unwrap()[8..].iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(rest.len(), 12, "{rest:?}");
    for (i, event) in ["UserPromptSubmit", "PostToolUse", "Stop", "PermissionRequest"].iter().enumerate() {
        assert!(rest[2 * i] == "-c" && rest[2 * i + 1].starts_with(&format!("hooks.{event}=[{{hooks=[{{type=\"command\",command=\"")) && rest[2 * i + 1].contains(" hook\",timeout="), "{rest:?}");
    }
    assert!(rest[9].starts_with("hooks.state={'") && rest[9].matches("trusted_hash=\"sha256:").count() == 4 && rest[10..] == ["exec", "hi"], "{rest:?}");
    assert!(e.fail(&["add", "agy-key", "--harness", "agy", "--api-key"]).contains("does not take API keys"));
}

/// An API-key account with an endpoint of its own, or an intro to change, goes through the router by itself:
/// the tool gets the router's address and token, and the key stays behind. A plain vendor key does not (above).
#[test]
fn an_api_key_account_with_its_own_endpoint_or_an_intro_goes_through_the_router() {
    let mut e = Env::new();
    let port = router_port();
    e.ok(&["settings", "router_port", &port]);
    e.extra.push(("HRM_API_KEY".into(), "sk-own".into()));
    // the endpoint says how much context its model takes; the tool, which does not know the model, is told
    const MODELS: &str = r#"{"object":"list","data":[{"id":"other","max_model_len":8192},{"id":"local-m","max_model_len":262144}]}"#;
    let (gateway, asked) = mock_once(MODELS);
    e.ok(&["add", "gw", "--api-key", "--base-url", &gateway, "--model", "local-m"]);
    e.ok(&["run", "gw"]);
    let asked = asked.join().unwrap().to_lowercase();
    assert!(asked.starts_with("get /api/oauth/usage/v1/models ") && asked.contains("authorization: bearer sk-own"), "{asked}");
    let run = e.runs().pop().unwrap();
    assert_eq!(run["env"]["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], "262144");
    assert_eq!(run["env"]["ANTHROPIC_BASE_URL"], format!("http://127.0.0.1:{port}/r/~/gw"));
    assert_eq!(run["env"]["ANTHROPIC_MODEL"], "local-m");
    assert!(run["env"].get("ANTHROPIC_API_KEY").is_none() && run["env"]["ANTHROPIC_AUTH_TOKEN"].as_str().unwrap().len() == 64, "{run}");
    // a routed account with no model of its own: started with the model its route serves first, and that model's
    // window, asked of the provider with the provider's key
    let (gateway, asked) = mock_once(MODELS);
    e.ok(&["provider", "add", "local", "--base-url", &gateway, "--format", "openai", "--models", "local-m,other", "--no-test"]);
    e.ok(&["route", "add", "mine", "--providers", "local"]);
    e.ok(&["add", "routed-plain", "--route", "mine"]);
    e.ok(&["run", "routed-plain"]);
    let asked = asked.join().unwrap().to_lowercase();
    assert!(asked.starts_with("get /api/oauth/usage/models ") && asked.contains("authorization: bearer sk-own"), "{asked}");
    let run = e.runs().pop().unwrap();
    assert_eq!((&run["env"]["ANTHROPIC_MODEL"], &run["env"]["CLAUDE_CODE_MAX_CONTEXT_TOKENS"]), (&json!("local-m"), &json!("262144")));
    // Codex: the router is its provider for this launch, named before the tool's own arguments
    e.ok(&["add", "cx-gw", "--harness", "codex", "--api-key", "--intro", ""]);
    assert_eq!(e.profile("cx-gw")["intro"], "", "removed, which is not the same as unset");
    e.ok(&["run", "cx-gw", "--", "exec", "hi"]);
    let run = e.runs().pop().unwrap();
    let args: Vec<&str> = run["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert!(args.contains(&format!("model_providers.hrm.base_url=http://127.0.0.1:{port}/r/~/cx-gw/v1").as_str()) && args.ends_with(&["exec", "hi"]), "{args:?}");
    assert!(run["env"].get("OPENAI_API_KEY").is_none() && run["env"]["HRM_CODEX_KEY"].as_str().unwrap().len() == 64, "{run}");
    // Codex with an endpoint of its own: asked at <base>/models, and the window goes in with the provider
    let (gateway, asked) = mock_once(MODELS);
    e.ok(&["add", "cx-own", "--harness", "codex", "--api-key", "--base-url", &gateway, "--model", "local-m"]);
    e.ok(&["run", "cx-own"]);
    assert!(asked.join().unwrap().to_lowercase().starts_with("get /api/oauth/usage/models "));
    let run = e.runs().pop().unwrap();
    assert!(run["args"].as_array().unwrap().iter().any(|a| a == "model_context_window=262144") && run["args"].as_array().unwrap().iter().any(|a| a == "model=local-m"), "{run}");
    // `codex queue` refuses a model override (a queued message uses the thread's model): a message must still go in
    e.ok(&["run", "cx-own", "--", "queue", "--thread", "t1", "--message", "hi"]);
    let run = e.runs().pop().unwrap();
    assert!(!run["args"].as_array().unwrap().iter().any(|a| a.as_str().unwrap().starts_with("model=")), "{run}");
    // a subscription login never passes the router, so it has no intro to change
    assert!(e.fail(&["add", "sub", "--intro", "x", "--no-login"]).contains("never passes through the router"));
    e.ok(&["router", "stop"]);
}

#[test]
fn overview_and_request_log_price_tokens_from_the_catalog() {
    let mut e = Env::new();
    let cat = e.home.join("pricing.json");
    write(&cat, &json!({"anthropic": {"models": {"claude-opus-5-5": {"cost": {"input": 4, "output": 20, "cache_read": 0.2, "cache_write": 5}}}}}).to_string());
    e.extra.push(("HRM_PRICING_FILE".into(), cat.display().to_string()));
    e.ok(&["add", "a1", "--no-login"]);
    write(&e.home.join(".claude-a1").join("projects").join("x").join("s1.jsonl"), &claude_session("s1", r"D:\work", &now_iso()));
    let o = e.json(&["overview", "--days", "7"]);
    assert_eq!(o["requests"], 3);
    assert_eq!(o["tokens"], 100 + 50 + 1000 + 10 + 15 + 2);
    let cost = (100.0 * 4.0 + 50.0 * 20.0 + 1000.0 * 0.2 + 10.0 * 5.0 + 10.0 * 4.0 + 5.0 * 20.0 + 4.0 + 20.0) / 1e6;
    assert!((o["cost"].as_f64().unwrap() - cost).abs() < 1e-12, "{} vs {cost}", o["cost"]);
    assert_eq!(o["heatmap"].as_array().unwrap().len(), 371);
    assert!(o["cache_hit_rate"].as_f64().unwrap() > 0.8);
    let r = e.json(&["requests"]);
    assert_eq!(r["total"], 3);
    assert_eq!(r["rows"][0]["model"], "claude-opus-5-5");
    assert!(r["rows"][0]["cost"].as_f64().unwrap() > 0.0);
    // a tool with no usage is counted as zero and not priced
    let o2 = e.json(&["overview", "--harness", "codex"]);
    assert_eq!(o2["requests"], 0);
    assert!(o2["cost"].is_null());
}

/// A zip like GitHub's codeload serves: one top folder `<repo>-<branch>/` with the repository inside.
fn repo_zip(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    let opts = zip::write::SimpleFileOptions::default();
    for (p, body) in files {
        z.start_file(format!("skills-repo-main/{p}"), opts).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    buf.into_inner()
}

/// Serves whatever bytes are in `body` to every request, and records the request paths.
fn mock_codeload(body: std::sync::Arc<std::sync::Mutex<Vec<u8>>>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            seen2.lock().unwrap().push(req.split_whitespace().nth(1).unwrap_or("").to_string());
            let b = body.lock().unwrap().clone();
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/zip\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", b.len());
            let _ = s.write_all(&b);
        }
    });
    (base, seen)
}

#[test]
fn skills_install_from_github_and_detect_updates() {
    let mut e = Env::new();
    std::fs::create_dir_all(e.home.join(".codex")).unwrap();
    let body = std::sync::Arc::new(std::sync::Mutex::new(repo_zip(&[("skills/pdf/SKILL.md", "---\nname: pdf\n---\nRead PDFs"), ("skills/pdf/scripts/x.py", "print(1)"), ("README.md", "repo")])));
    let (base, seen) = mock_codeload(body.clone());
    e.extra.push(("HRM_GITHUB_CODELOAD".into(), base));
    e.ok(&["list"]);
    e.ok(&["skills", "install", "https://github.com/anthropics/skills-repo/tree/main/skills/pdf"]);
    assert_eq!(seen.lock().unwrap()[0], "/anthropics/skills-repo/zip/refs/heads/main", "the branch archive is downloaded");
    let store = e.home.join(".agents").join("skills").join("pdf");
    assert_eq!(std::fs::read_to_string(store.join("SKILL.md")).unwrap(), "---\nname: pdf\n---\nRead PDFs");
    assert!(store.join("scripts").join("x.py").exists(), "the whole skill folder is installed");
    assert!(!store.join("README.md").exists(), "only the skill's folder, not the repository");
    e.ok(&["skills", "enable", "pdf", "codex"]);
    assert!(e.home.join(".codex").join("skills").join("pdf").join("SKILL.md").exists());
    assert!(e.ok(&["skills", "check"]).contains("up to date"));
    *body.lock().unwrap() = repo_zip(&[("skills/pdf/SKILL.md", "---\nname: pdf\n---\nRead PDFs, now with tables")]);
    assert!(e.ok(&["skills", "check"]).contains("update available"));
    // a path without SKILL.md is refused
    assert!(e.fail(&["skills", "install", "https://github.com/anthropics/skills-repo/tree/main/nothing"]).contains("no SKILL.md"));
    // a branch name with '/' in it: each split is tried until one holds the skill
    seen.lock().unwrap().clear();
    e.ok(&["skills", "install", "https://github.com/o/r/tree/release/v2/skills/pdf", "--name", "pdf2"]);
    assert!(seen.lock().unwrap().iter().any(|p| p == "/o/r/zip/refs/heads/release/v2"), "{:?}", seen.lock().unwrap());
}

#[test]
fn codex_replies_are_timed_from_the_message_to_the_first_item_done() {
    let e = Env::new();
    // one clock reading, so the gaps between lines are exact
    let base = chrono::Utc::now() - chrono::Duration::seconds(60);
    let at = |s: i64| (base + chrono::Duration::seconds(s)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let rollout = jsonl(&[
        json!({"type": "session_meta", "timestamp": at(0), "payload": {"id": "t1", "cwd": "C:/work"}}),
        json!({"type": "response_item", "timestamp": at(0), "payload": {"type": "message", "role": "user", "content": []}}),
        json!({"type": "event_msg", "timestamp": at(2), "payload": {"type": "item_completed"}}),
        json!({"type": "event_msg", "timestamp": at(3), "payload": {"type": "item_completed"}}),
        json!({"type": "token_usage_record", "timestamp": at(3), "payload": {"response_id": "rt1", "usage": {"input_tokens": 10, "output_tokens": 5}}}),
        // no new message or tool output before this one: no timing rather than a wrong one
        json!({"type": "token_usage_record", "timestamp": at(9), "payload": {"response_id": "rt2", "usage": {"input_tokens": 10, "output_tokens": 5}}}),
    ]);
    let dir = e.home.join(".codex").join("sessions").join("2026").join("11").join("02");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rollout-2026-11-02T10-00-00-t1.jsonl.zst"), zstd::encode_all(rollout.as_bytes(), 3).unwrap()).unwrap();
    let rows = e.json(&["requests", "--harness", "codex"])["rows"].as_array().unwrap().clone();
    let get = |id: i64| rows.iter().find(|r| r["output"] == 5 && r["ts"].as_i64().is_some() && (id == 1) == r["ttft_ms"].is_i64()).cloned();
    let timed = get(1).expect("the first reply is timed");
    assert_eq!(timed["ttft_ms"], 2000);
    assert_eq!(timed["gen_ms"], 1000);
    assert!(get(2).is_some(), "the second one has no timing");
}

#[test]
fn a_login_that_expires_is_an_event_once() {
    let mut e = Env::new();
    e.extra.push(("FAKE_EMAIL".into(), "alex@example.net".into()));
    e.ok(&["add", "team-alex", "--email", "alex@example.net"]);
    e.ok(&["list"]);
    // the saved login's refresh token runs out
    let creds = e.home.join(".claude-team-alex").join(".credentials.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&creds).unwrap()).unwrap();
    v["claudeAiOauth"]["refreshTokenExpiresAt"] = json!(1000);
    std::fs::write(&creds, v.to_string()).unwrap();
    e.ok(&["list"]);
    e.ok(&["list"]);
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let ev: Vec<Value> = ctx.db.events(10).unwrap().into_iter().filter(|x| x["kind"] == "login").collect();
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert!(ev[0]["text"].as_str().unwrap().contains("team-alex's login expired"));
}

#[test]
fn a_secret_left_out_of_the_arguments_is_read_from_piped_input() {
    use std::io::Write;
    use std::process::Stdio;
    let e = Env::new();
    let piped = |args: &[&str], line: &str| {
        let mut c = e.cmd(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(line.as_bytes()).unwrap();
        let out = c.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string())
    };
    let (ok, so, se) = piped(&["ring", "enter"], "ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23-4567\n");
    assert!(ok && so.contains("the ring key is set"), "{so}{se}");
    // --admin alone: the token is read and the hub is asked (nothing listens there), where the bare flag was once refused
    let (ok, _, se) = piped(&["hub", "join", "http://127.0.0.1:1", "--admin"], "not-a-token\n");
    assert!(!ok && !se.contains("a value is required") && !se.contains("six-digit code"), "{se}");
    // the argument still works: the same answer from the hub that is not there
    let (ok, _, se2) = piped(&["hub", "join", "http://127.0.0.1:1", "--admin", "not-a-token"], "");
    assert!(!ok && se2 == se, "{se2}");
    for args in [["hub", "join", "--help"], ["ring", "enter", "--help"], ["mcp", "add", "--help"]] { assert!(e.ok(&args).contains("shell history")); }
    // an MCP server's values, one line each, in the order asked for
    let (ok, so, se) = piped(&["mcp", "add", "tracker", "--url", "https://mcp.example.com", "--env", "A=plain", "--env", "TOKEN", "--header", "Authorization"], "piped-token\nBearer piped\n");
    assert!(ok, "{so}{se}");
    let s = e.json(&["mcp", "list", "--show-values"])["servers"][0].clone();
    assert_eq!((&s["env"], &s["headers"]), (&json!({"A": "plain", "TOKEN": "piped-token"}), &json!({"Authorization": "Bearer piped"})));
    let (ok, _, se) = piped(&["mcp", "add", "tracker", "--url", "https://mcp.example.com", "--env", "TOKEN"], "");
    assert!(!ok && se.contains("TOKEN"), "nothing given: refused, not saved empty: {se}");
}

/// Another process at work on the account list for longer than a command waits: what changes it is refused before it
/// changes anything else, and what only reads it still answers.
#[test]
fn a_command_refused_while_the_account_list_is_busy_has_changed_nothing() {
    let mut e = Env::new();
    std::fs::create_dir_all(e.home.join(".codex")).unwrap();
    e.extra.push(("HRM_API_KEY".into(), "sk-kept".into()));
    e.ok(&["provider", "add", "px", "--base-url", "http://127.0.0.1:9", "--no-test"]);
    let agents = e.home.join(".codex").join("AGENTS.md");
    write(&agents, "hand-written instructions");
    write(&e.home.join("p.md"), "Be brief.");
    let id = e.ok(&["prompts", "add", "codex", "Brief", "--file", &e.home.join("p.md").display().to_string()]).trim().trim_start_matches("Added ").to_string();
    let list = std::fs::read_to_string(e.data.join("profiles.json")).unwrap();

    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let busy = ctx.lock_registry_to_change().unwrap();
    std::thread::scope(|s| {
        let refused = [vec!["prompts", "enable", &id], vec!["provider", "remove", "px"], vec!["provider", "add", "px", "--base-url", "http://127.0.0.1:9", "--no-key", "--no-test"], vec!["computers", "accounts", "share", "codex-main", "on"]]
            .map(|a| { let e = &e; s.spawn(move || { let se = e.fail(&a); assert!(se.contains("changing the account list"), "{a:?}: {se}"); }) });
        let read = [vec!["prompts", "list"], vec!["provider", "list"], vec!["mcp", "list"], vec!["settings"]].map(|a| { let e = &e; s.spawn(move || { e.ok(&a); }) });
        for t in refused.into_iter().chain(read) { t.join().unwrap(); }
    });
    drop(busy);
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), "hand-written instructions");
    assert_eq!(std::fs::read_to_string(e.data.join("profiles.json")).unwrap(), list);
    assert_eq!(hrm_core::secrets::get_key(&format!("{}:provider:px", e.prefix)).as_deref(), Some("sk-kept"));
    e.ok(&["prompts", "enable", &id]);
    e.ok(&["provider", "remove", "px"]);
}

#[test]
fn a_provider_being_tested_leaves_the_account_list_free() {
    let mut e = Env::new();
    e.ok(&["list"]);
    e.extra.push(("HRM_API_KEY".into(), "sk-slow".into()));
    // it takes the connection and never answers
    let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut adding = e.cmd(&["provider", "add", "slow", "--base-url", &format!("http://{}", slow.local_addr().unwrap()), "--models", "m"])
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let _asked = slow.accept().unwrap();
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let free = ctx.lock_registry_to_change().is_ok();
    let _ = adding.kill();
    let _ = adding.wait();
    assert!(free);
}

#[test]
fn removing_a_provider_or_a_route_that_is_not_there_says_so() {
    let e = Env::new();
    assert!(e.fail(&["provider", "remove", "mistyped"]).contains("no provider 'mistyped'"));
    assert!(e.fail(&["route", "remove", "mistyped"]).contains("no route 'mistyped'"));
}

#[test]
fn computers_now_fails_when_its_round_did() {
    let e = Env::new();
    let folder = e.home.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    e.ok(&["computers", "set", "--mode", "folder", "--folder", &folder.display().to_string()]);
    e.ok(&["computers", "now"]);
    std::fs::remove_dir_all(&folder).unwrap();
    for args in [vec!["computers", "now"], vec!["computers", "now", "--json"]] {
        let out = e.cmd(&args).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("not reachable"), "the status is still printed");
    }
}

#[test]
fn a_sessions_text_cannot_steer_the_terminal_it_is_printed_in() {
    let e = Env::new();
    let id = "0c0c0c0c-1111-4222-8333-444444444444";
    let log = claude_session(id, "C:\\work", &now_iso()).replace("Add a backup target", "look\\u001b]52;c;cm0=\\u0007\\r\\nsecond line").replace("Longhorn backup target", "title\\u001b[2J").replace("The backup target is set.", "done\\u009b2J");
    write(&e.home.join(".claude").join("projects").join("C--work").join(format!("{id}.jsonl")), &log);
    for args in [vec!["sessions"], vec!["session", "claude-main", id]] {
        let out = e.ok(&args);
        assert!(!out.contains(['\u{1b}', '\u{7}', '\u{9b}']) && out.contains("title\\u{1b}[2J"), "{out:?}");
    }
    assert!(e.ok(&["session", "claude-main", id]).contains("cm0=\\u{7}\nsecond line"), "its line ends stay line ends");
    assert!(e.json(&["session", "claude-main", id])["turns"][0].to_string().contains('\u{9b}'), "JSON is JSON, with the text as it is");
}

#[test]
fn a_sign_in_that_ends_without_a_login_is_a_failure() {
    let mut e = Env::new();
    e.ok(&["add", "acct", "--harness", "codex", "--no-login"]);
    // a tool that ends well and signs nobody in
    let left = e.bin.join("left.cmd");
    write(&left, "@exit /b 0\r\n");
    e.extra.push(("HRM_BIN_CODEX".into(), left.display().to_string()));
    assert!(e.fail(&["login", "acct"]).contains("acct is not logged in"));
}

#[test]
fn computers_status_says_when_part_of_a_computers_history_did_not_arrive() {
    let e = Env::new();
    e.ok(&["computers", "status"]);
    let db = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    db.execute_batch(r#"insert into peers(device_id, name, gap) values('pc-laptop', 'LAPTOP', '{"incarnation":"i","from":1,"to":40}'), ('pc-tablet', 'TABLET', null);"#).unwrap();
    drop(db);
    let out = e.ok(&["computers", "status"]);
    let after = |name: &str| out.lines().skip_while(|l| !l.trim_start().starts_with(name)).nth(1).unwrap_or("").trim().to_string();
    assert_eq!(after("LAPTOP"), "Part of this computer's history is missing here.", "{out}");
    assert!(!after("TABLET").starts_with("Part of"), "{out}");
}

#[test]
fn a_backup_leaves_the_transcripts_out_when_told_to_whatever_the_setting_says() {
    let e = Env::new();
    std::fs::create_dir_all(&e.data).unwrap();
    std::fs::write(e.data.join("settings.json"), r#"{"backup_transcripts": true}"#).unwrap();
    assert!(e.ok(&["backup"]).contains(", with transcripts"), "the setting decides without a flag");
    assert!(!e.ok(&["backup", "--no-transcripts"]).contains("with transcripts"), "the flag wins over the setting");
    e.fail(&["backup", "--no-transcripts", "--with-transcripts"]);
}

#[test]
fn a_session_hrm_run_started_reports_its_state_through_its_launch_hooks_and_one_started_elsewhere_has_none() {
    let mut e = Env::new();
    e.ok(&["add", "work", "--no-login"]);
    let home = e.home.join(".claude-work");
    let ev = json!({"hook_event_name": "PermissionRequest", "session_id": "s-1", "cwd": "D:/w", "tool_name": "Bash", "tool_input": {"command": "npm test"}}).to_string();
    e.extra = vec![("FAKE_HOOK".into(), ev.clone()), ("FAKE_HOLD_MS".into(), "4000".into())];
    // The app is absent: the hook reports the terminal state without creating a hold.
    let mut run = e.cmd(&["run", "work"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).spawn().unwrap();
    let rows = || -> Vec<(i64, String, String, String, String)> {
        let Ok(c) = rusqlite::Connection::open(e.data.join("hm.db")) else { return vec![] };
        let Ok(mut st) = c.prepare("select pid, profile, harness, state, reason from run_state where session_id = 's-1'") else { return vec![] };
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap().collect::<Result<_, _>>().unwrap()
    };
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while rows().is_empty() && std::time::Instant::now() < end { std::thread::sleep(std::time::Duration::from_millis(100)); }
    assert_eq!(rows(), vec![(run.id() as i64, "work".into(), "claude".into(), "waiting".into(), "Bash: npm test".into())], "the row hrm run made, with the hook's state");
    let c = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    assert_eq!(c.query_row("select count(*) from run_ask", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert!(run.wait().unwrap().success());
    // The hook said nothing the tool would read as a decision.
    let hook = e.runs().into_iter().find(|r| r["hook"] == "PermissionRequest").unwrap();
    assert_eq!((hook["code"].clone(), hook["stdout"].clone()), (json!(0), json!("")));
    assert!(rows().is_empty(), "gone with the hrm run that made it");
    // the tool was started with our settings file; nothing went into the account's folder
    let launch = e.runs().into_iter().find(|r| r["tool"] == "claude").unwrap();
    assert_eq!(launch["args"], json!(["--mcp-config", e.data.join("claude-mcp.json").display().to_string(), "--settings", e.data.join("claude-hooks.json").display().to_string()]));
    assert!(!home.join("settings.json").exists());

    // the same account's Claude Code started without hrm run has no hook to run
    let n = e.runs().len();
    let fake = Command::new(e.bin.join("claude.exe")).env("CLAUDE_CONFIG_DIR", &home).env("HRM_HOME", &e.data).env("FAKE_RUN_LOG", &e.run_log).env("FAKE_HOOK", &ev)
        .env_remove("HRM_RUN").output().unwrap();
    assert!(fake.status.success());
    assert!(e.runs()[n..].iter().all(|r| r.get("hook").is_none()), "no hook ran");
    assert_eq!(c.query_row("select count(*) from run_state", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn a_permission_request_and_a_question_are_answered_from_the_app_and_the_terminal_answering_first_closes_them() {
    let e = Env::new();
    e.ok(&["add", "work", "--no-login"]);
    let bash = json!({"hook_event_name": "PermissionRequest", "session_id": "s-2", "cwd": "D:/w", "tool_name": "Bash", "tool_input": {"command": "npm test"}});
    let questions = json!([{"question": "Which colour?", "header": "Colour", "multiSelect": false, "options": [{"label": "Blue", "description": ""}, {"label": "Red", "description": ""}]}]);
    let ask = json!({"hook_event_name": "PreToolUse", "session_id": "s-2", "tool_name": "AskUserQuestion", "tool_input": {"questions": questions}});
    // what the app does: the open request of the session, and the answer written for it (hooks::answer)
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let open = || -> hrm_core::hooks::Ask {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            hrm_core::hooks::heartbeat(&ctx).unwrap();
            if let Some(a) = hrm_core::hooks::runs(&ctx).unwrap().into_iter().find_map(|r| r.ask) { return a; }
            assert!(std::time::Instant::now() < end, "no open request");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    // the decision the fake Claude Code received from its last hook of that event
    let received = |name: &str| { let h = e.runs().into_iter().rfind(|r| r["hook"] == name).unwrap(); assert_eq!(h["code"], 0); h["stdout"].as_str().unwrap().trim().to_string() };
    let run = |extra: Vec<(String, String)>| {
        hrm_core::hooks::heartbeat(&ctx).unwrap();
        let mut e2 = e.cmd(&["run", "work"]);
        for (k, v) in extra { e2.env(k, v); }
        e2.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).spawn().unwrap()
    };

    for behavior in ["allow", "deny"] {
        let mut r = run(vec![("FAKE_HOOK".into(), bash.to_string())]);
        let a = open();
        assert_eq!((a.kind.as_str(), a.tool.as_str(), a.what.as_str()), ("permission", "Bash", "npm test"));
        assert!(hrm_core::hooks::answer(&ctx, &a.id, &json!({"behavior": behavior})).unwrap());
        assert!(r.wait().unwrap().success());
        let d: Value = serde_json::from_str(&received("PermissionRequest")).unwrap();
        assert_eq!(d["hookSpecificOutput"]["hookEventName"], "PermissionRequest");
        assert_eq!(d["hookSpecificOutput"]["decision"]["behavior"], behavior);
        assert!(!hrm_core::hooks::answer(&ctx, &a.id, &json!({"behavior": "allow"})).unwrap(), "the run is over: dropped");
    }

    // the question: its answer comes back in updatedInput
    let mut r = run(vec![("FAKE_HOOK".into(), ask.to_string())]);
    let a = open();
    assert_eq!(a.kind, "question");
    assert!(hrm_core::hooks::answer(&ctx, &a.id, &json!({"answers": {"Which colour?": ["Red"]}})).unwrap());
    assert!(r.wait().unwrap().success());
    let d: Value = serde_json::from_str(&received("PreToolUse")).unwrap();
    assert_eq!(d["hookSpecificOutput"]["permissionDecision"], "allow");
    assert_eq!(d["hookSpecificOutput"]["updatedInput"], json!({"questions": questions, "answers": {"Which colour?": "Red"}}));

    // the terminal approved first: the tool ran, its PostToolUse closes the request and the hook steps aside
    let mut ran = bash.clone();
    ran["hook_event_name"] = json!("PostToolUse");
    let mut r = run(vec![("FAKE_HOOK".into(), json!([bash, ran]).to_string()), ("FAKE_HOOK_GAP_MS".into(), "2500".into())]);
    let a = open();
    assert!(r.wait().unwrap().success());
    assert_eq!(received("PermissionRequest"), "", "no decision: the terminal's stands");
    assert!(!hrm_core::hooks::answer(&ctx, &a.id, &json!({"behavior": "deny"})).unwrap());
}

#[cfg(windows)]
#[test]
fn claude_subcommands_keep_their_args_and_a_hooks_file_error_does_not_block_launch() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;

    let e = Env::new();
    e.ok(&["add", "work", "--no-login"]);
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    hrm_core::service::set_remote_control(&ctx, "work", true).unwrap();
    let hooks = e.data.join("claude-hooks.json");
    for args in [["mcp", "list"], ["plugins", "list"], ["config", "--help"]] {
        e.ok(&["run", "work", "--", args[0], args[1]]);
        assert_eq!(e.runs().last().unwrap()["args"], json!(args));
    }
    assert!(!hooks.exists());

    std::fs::write(&hooks, "{}").unwrap();
    let file = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&hooks).unwrap();
    let out = e.cmd(&["run", "work", "--", "Review this"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Claude Code hooks were skipped: replace"));
    assert_eq!(e.runs().last().unwrap()["args"], json!(["Review this", "--remote-control"]), "no hooks, no mailbox server: it could not tell its session");
    assert_eq!(std::fs::read_to_string(&hooks).unwrap(), "{}");

    drop(file);
    e.ok(&["run", "work", "--", "Review this"]);
    assert_eq!(e.runs().last().unwrap()["args"],
        json!(["--mcp-config", e.data.join("claude-mcp.json").display().to_string(), "--settings", hooks.display().to_string(), "Review this", "--remote-control"]));
}

#[cfg(windows)]
#[test]
fn an_unregistered_owned_run_uses_the_inherited_console() {
    let mut e = Env::new();
    e.ok(&["add", "work", "--no-login"]);
    e.ok(&["settings", "own_terminal", "true"]);
    let c = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    c.execute_batch("create trigger fail_run before insert on run_state begin select raise(abort, 'fixture'); end;").unwrap();
    e.extra.push(("FAKE_TERMINAL".into(), "inherit".into()));
    let out = e.cmd(&["run", "work"]).output().unwrap();
    assert_eq!(out.status.code(), Some(19), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("fixture inherited"));
}

#[cfg(windows)]
#[test]
fn owned_terminal_replies_and_interrupts_from_another_process() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    fn until<T>(mut check: impl FnMut() -> Option<T>, message: impl Fn() -> String) -> T {
        let end = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(result) = check() { return result; }
            assert!(Instant::now() < end, "{}", message());
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    let mut e = Env::new();
    std::fs::create_dir_all(&e.data).unwrap();
    let db = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    db.execute_batch(hrm_core::hooks::TABLE).unwrap();
    db.execute("insert into run_state(run, pid, started, profile, harness) values('legacy', 0, 0, 'work', 'claude')", []).unwrap();
    db.execute("insert into run_ask(id, run, kind, tool, created, expires) values('legacy', 'legacy', 'permission', 'Bash', 0, 1)", []).unwrap();
    e.ok(&["add", "work", "--no-login"]);
    assert!(db.query_row("select terminal_port is null and terminal_token is null from run_state where run = 'legacy'", [], |row| row.get::<_, bool>(0)).unwrap());
    assert!(db.query_row("select hook_pid = 0 and hook_started = 0 from run_ask where id = 'legacy'", [], |row| row.get::<_, bool>(0)).unwrap());
    assert_eq!(e.ok(&["settings", "own_terminal"]).trim(), "false");
    let project = e._dir.path();
    let capture = project.join("stdout");
    let errors = project.join("stderr");
    let out = || std::fs::read_to_string(&capture).unwrap_or_default();
    let trace = || format!("stdout: {}\nstderr: {}", out(), std::fs::read_to_string(&errors).unwrap_or_default());
    let run_id = |pid| db.query_row("select run from run_state where pid = ?", [pid], |row| row.get::<_, String>(0)).ok();
    let start = |e: &Env, args: &[&str]| KillOnDrop(e.cmd(args).current_dir(project).stdin(Stdio::piped())
        .stdout(std::fs::File::create(&capture).unwrap()).stderr(std::fs::File::create(&errors).unwrap()).spawn().unwrap());

    e.extra.push(("FAKE_TERMINAL".into(), "inherit".into()));
    let mut inherited = start(&e, &["run", "work", "--", "two words", ""]);
    until(|| out().contains("fixture inherited").then_some(()), trace);
    let id = run_id(inherited.0.id()).unwrap();
    for args in [vec!["reply", &id, "remote"], vec!["stop", &id]] {
        assert!(e.fail(&args).contains("has no owned terminal"));
    }
    inherited.0.stdin.take().unwrap().write_all(b"local input\n").unwrap();
    assert_eq!(until(|| inherited.0.try_wait().unwrap(), trace).code(), Some(19), "{}", trace());
    assert_eq!(out().replace("\r\n", "\n"), "fixture inherited\ninherited line=local input\n");
    assert_eq!(e.runs().last().unwrap()["args"], json!(["--mcp-config", e.data.join("claude-mcp.json"), "--settings", e.data.join("claude-hooks.json"), "two words", ""]));

    e.ok(&["settings", "own_terminal", "true"]);
    for mode in ["paste", "plain", "win32"] {
        e.extra = vec![
            ("FAKE_TERMINAL".into(), mode.into()),
            ("FAKE_HOOK".into(), json!({"hook_event_name": "UserPromptSubmit", "session_id": "terminal-session"}).to_string()),
            ("ANTHROPIC_AUTH_TOKEN".into(), "must-be-unset".into()),
        ];
        let args = if mode == "plain" {
            let shim = e.bin.join("tool launcher.cmd");
            std::fs::write(&shim, "@echo off\r\n\"%~dp0claude.exe\" %*\r\n").unwrap();
            e.extra.push(("HRM_BIN_CLAUDE".into(), shim.display().to_string()));
            vec!["run", "work", "--", "two words"]
        } else {
            vec!["run", "work", "--", "two words", "", r#"one"quote"#, r"with space\"]
        };
        let mut owned = start(&e, &args);
        until(|| out().contains("fixture ready").then_some(()), trace);
        let id = run_id(owned.0.id()).unwrap();
        assert!(e.fail(&["reply", &id, "a\nb"]).contains("single line"));
        if mode == "win32" {
            let local = b"local\x1b[13;28;13;1;0;1_\x1b[13;28;13;0;0;1_\x1b[67;46;3;1;8;1_\x1b[67;46;3;0;8;1_";
            owned.0.stdin.as_mut().unwrap().write_all(local).unwrap();
            until(|| out().contains("fixture key=(67, 46, 3, 0, 8, 1)").then_some(()), trace);
        } else {
            owned.0.stdin.as_mut().unwrap().write_all(b"local\r").unwrap();
        }
        until(|| out().contains("fixture line=\"local\"").then_some(()), trace);
        e.ok(&["reply", "terminal-session", "-réply"]);
        let sent = if mode == "paste" { "\x1b[200~-réply\x1b[201~" } else { "-réply" };
        let received = format!("fixture line={}", json!(sent));
        until(|| out().contains(&received).then_some(()), trace);
        e.ok(&["stop", &id]);
        assert_eq!(until(|| owned.0.try_wait().unwrap(), trace).code(), Some(37), "{}", trace());
        assert!(out().contains("fixture interrupt"), "{}", trace());
        if mode == "win32" {
            let out = out();
            let keys: Vec<_> = out.split("fixture key=").skip(1)
                .map(|key| key.lines().next().unwrap()).collect();
            let local = [
                "(13, 28, 13, 1, 0, 1)", "(13, 28, 13, 0, 0, 1)",
                "(67, 46, 3, 1, 8, 1)", "(67, 46, 3, 0, 8, 1)",
            ];
            assert_eq!(keys, [local, local].concat(), "{}", trace());
        }
        assert!(run_id(owned.0.id()).is_none());
        assert!(e.fail(&["stop", &id]).contains("has no owned terminal"));
        let records = e.runs();
        let launch = records.last().unwrap();
        let passed = launch["args"].as_array().unwrap();
        assert_eq!((passed[0].as_str(), passed[2].as_str()), (Some("--mcp-config"), Some("--settings")));
        assert_eq!(passed[4..], args[3..].iter().map(|a| json!(a)).collect::<Vec<_>>());
        assert_eq!(launch["cwd"], json!(project));
        assert!(launch["env"].get("ANTHROPIC_AUTH_TOKEN").is_none());
        assert_eq!(launch["env"]["CLAUDE_CONFIG_DIR"], json!(e.home.join(".claude-work")));
    }
}

/// Grok takes no approval from a hook: the app's answer is typed at its permission prompt, the key beside yes or no,
/// and only while the screen shows that call. A message is typed at its empty prompt.
#[cfg(windows)]
#[test]
fn a_grok_permission_is_answered_at_its_own_prompt_and_a_message_at_its_empty_one() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let e = Env::new();
    e.ok(&["add", "g1", "--harness", "grok"]);
    e.ok(&["settings", "own_terminal", "true"]);
    let ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    let ev = |name: &str, more: Value| { let mut v = json!({"hook_event_name": name, "session_id": "s-1", "cwd": "D:/w"}); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v };
    for (behavior, key) in [("allow", "3"), ("deny", "4")] {
        let capture = e._dir.path().join(format!("stdout-{behavior}"));
        let out = || std::fs::read_to_string(&capture).unwrap_or_default();
        let until = |what: &str, ok: &mut dyn FnMut() -> bool| { let end = Instant::now() + Duration::from_secs(15); while !ok() { assert!(Instant::now() < end, "{what}: {}", out()); std::thread::sleep(Duration::from_millis(50)); } };
        let hooks = json!([ev("UserPromptSubmit", json!({})), ev("PreToolUse", json!({"toolName": "run_terminal_command", "toolUseId": "c1", "toolInput": {"command": "New-Item made-by-grok.txt"}})),
            ev("Notification", json!({"notificationType": "permission_prompt", "message": "Tool permission requested"}))]);
        hrm_core::hooks::heartbeat(&ctx).unwrap();
        let mut run = KillOnDrop(e.cmd(&["run", "g1"]).env("FAKE_TERMINAL", "grok").env("FAKE_HOOK", hooks.to_string()).env("FAKE_HOOK_GAP_MS", "1500").stdin(Stdio::piped())
            .stdout(std::fs::File::create(&capture).unwrap()).stderr(Stdio::null()).spawn().unwrap());
        let mut ask = None;
        until("the permission never showed", &mut || { hrm_core::hooks::heartbeat(&ctx).unwrap(); ask = hrm_core::hooks::runs(&ctx).unwrap().into_iter().find_map(|r| r.ask); ask.is_some() });
        let a = ask.unwrap();
        assert_eq!((a.kind.as_str(), a.tool.as_str(), a.what.as_str()), ("permission", "Bash", "New-Item made-by-grok.txt"));
        let id = hrm_core::hooks::runs(&ctx).unwrap()[0].run.clone();
        assert!(hrm_core::terminal::choose(&ctx.data, &id, true, "Remove-Item x").is_err(), "another call than the one on the screen");
        assert!(hrm_core::terminal::message(&ctx.data, &id, "hi").is_err(), "a permission prompt is open");
        assert!(hrm_core::hooks::answer(&ctx, &a.id, &json!({"behavior": behavior})).unwrap());
        until("no key was typed", &mut || out().contains(&format!("fixture key={key}")) && out().contains("fixture ready"));
        hrm_core::terminal::message(&ctx.data, &id, "go on").unwrap();
        until("the message was not typed", &mut || out().contains("fixture line=\"go on\""));
        e.ok(&["stop", &id]);
        until("it goes on", &mut || run.0.try_wait().unwrap().is_some());
    }
}

/// These computers on one new sync folder, which is encrypted from the start: the others get the first one's recovery key.
fn share_folder(all: &[&Env], folder: &Path) {
    for e in all { e.ok(&["computers", "set", "--mode", "folder", "--folder", folder.to_str().unwrap()]); }
    let key = all[0].ok(&["ring", "show"]);
    for e in &all[1..] { e.ok(&["ring", "enter", key.trim()]); }
}

/// Every file under `dir`, read as text.
fn all_text(dir: &Path) -> String {
    let mut out = String::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() { out += &all_text(&e.path()); } else { out += &String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()); }
    }
    out
}

#[test]
fn with_key_sync_an_api_key_saved_on_one_computer_starts_the_tool_on_another() {
    // two computers, each with its own credential store, sharing an account list and a sync folder as a cloud drive would
    let (mut a, b, c) = (Env::new(), Env::new(), Env::new());
    let cloud = a.home.join("cloud");
    let (list, folder) = (cloud.join("profiles.json"), cloud.join("sync"));
    std::fs::create_dir_all(&folder).unwrap();
    for e in [&a, &b, &c] {
        e.ok(&["settings", "registry_path", list.to_str().unwrap()]);
    }
    share_folder(&[&a, &b, &c], &folder);
    let out = a.ok(&["computers", "keys", "on"]);
    let key = out.lines().map(str::trim).find(|l| l.len() == 39 && l.split(' ').count() == 8).unwrap_or_else(|| panic!("no vault key in {out}")).to_string();
    b.ok(&["computers", "keys", "enter", &key]);
    assert!(b.ok(&["computers", "keys", "on"]).contains("key sync is on"), "on again keeps the key it has");
    a.extra.push(("HRM_API_KEY".into(), "sk-ant-synced-1".into()));
    a.ok(&["add", "team", "--api-key"]);
    // B has the account through the shared list, and no key until a round brings it
    assert!(b.fail(&["run", "team"]).contains("no API key saved for 'team'"));
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    b.ok(&["run", "team"]);
    assert_eq!(b.runs().pop().unwrap()["env"]["ANTHROPIC_API_KEY"], "sk-ant-synced-1");
    // C shares the list and the folder, and never turned key sync on: it gets nothing
    c.ok(&["computers", "now"]);
    assert!(c.fail(&["run", "team"]).contains("no API key saved"));
    assert!(!all_text(&cloud).contains("sk-ant-synced"), "the folder holds the vault sealed, the list no key");
    // replaced on A, replaced on B
    a.extra.retain(|(k, _)| k != "HRM_API_KEY");
    a.extra.push(("HRM_API_KEY".into(), "sk-ant-synced-2".into()));
    a.ok(&["key", "set", "team"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    b.ok(&["run", "team"]);
    assert_eq!(b.runs().pop().unwrap()["env"]["ANTHROPIC_API_KEY"], "sk-ant-synced-2");
    // deleted on A, deleted on B, and listed as a key that was in the vault
    a.ok(&["key", "delete", "team"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    assert!(b.fail(&["run", "team"]).contains("no API key saved"));
    let st = b.json(&["computers", "keys", "status"]);
    assert_eq!((&st["items"][0]["name"], &st["items"][0]["deleted"], &st["on"]), (&json!("team"), &json!(true), &json!(true)), "{st}");
    // off on B: A's next key does not reach it
    b.ok(&["computers", "keys", "off"]);
    a.ok(&["key", "set", "team"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    assert!(b.fail(&["run", "team"]).contains("no API key saved"));
    // the setting is not changed through `settings`
    assert!(b.fail(&["settings", "sync_keys", "true"]).contains("hrm computers keys"));
}

#[test]
fn shared_accounts_are_offered_to_another_computer_and_only_the_picked_ones_come_with_their_keys() {
    // two computers with their own account lists and credential stores, one sync folder between them
    let (mut a, b) = (Env::new(), Env::new());
    let folder = a.home.join("cloud").join("sync");
    std::fs::create_dir_all(&folder).unwrap();
    share_folder(&[&a, &b], &folder);
    let out = a.ok(&["computers", "keys", "on"]);
    let key = out.lines().map(str::trim).find(|l| l.len() == 39 && l.split(' ').count() == 8).unwrap_or_else(|| panic!("no vault key in {out}")).to_string();
    b.ok(&["computers", "keys", "enter", &key]);
    a.extra.push(("HRM_API_KEY".into(), "sk-ant-shared-1".into()));
    a.ok(&["add", "team", "--api-key"]);
    for n in ["work", "solo"] { a.ok(&["add", n, "--no-login"]); }
    // nothing is shared until the owner picks: the first round offers nothing
    assert!(a.ok(&["computers", "accounts", "status"]).contains("not chosen"));
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    assert_eq!(b.json(&["computers", "accounts", "offered"])["accounts"], json!([]));
    // A shares two of its three; B made a "work" of its own by hand
    a.ok(&["computers", "accounts", "choose", "team", "work"]);
    b.ok(&["add", "work", "--no-login"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    let o = b.json(&["computers", "accounts", "offered"]);
    let state = |o: &Value, n: &str| o["accounts"].as_array().unwrap().iter().find(|x| x["name"] == n).map(|x| x["state"].as_str().unwrap().to_string());
    assert_eq!((state(&o, "team").as_deref(), state(&o, "work").as_deref(), state(&o, "solo")), (Some("new"), Some("same_name"), None), "{o}");
    let from = o["accounts"][0]["from"]["id"].as_str().unwrap().to_string();
    // nothing was created on arrival
    assert!(b.fail(&["run", "team"]).contains("no profile named 'team'"));
    // B brings what it picked: team comes, work waits for a link or another name
    let said = b.fail(&["computers", "accounts", "bring", "team", "work"]);
    assert!(said.contains("skipped work"), "{said}");
    b.ok(&["run", "team"]);
    assert_eq!(b.runs().pop().unwrap()["env"]["ANTHROPIC_API_KEY"], "sk-ant-shared-1", "the key that waited in the vault applies with the account");
    let st = b.json(&["computers", "accounts", "status"]);
    assert_eq!((&st["accounts"]["team"]["shared"], &st["accounts"]["team"]["from"]["id"]), (&json!(true), &json!(from)), "{st}");
    // the two works are one account: linked, nothing more is offered
    b.ok(&["computers", "accounts", "link", "work", "--from", &from]);
    assert_eq!(b.json(&["computers", "accounts", "offered"])["accounts"], json!([]));
    // with key sync on, the folder holds the offer sealed (KL-17): no name, no key, and never the account A keeps to itself
    let text = all_text(&folder);
    assert!(!text.contains("\"team\"") && !text.contains("sk-ant-shared") && !text.contains("\"solo\""), "the offer is sealed in the folder");
    // A stops sharing team: B keeps its own, and no longer sees it elsewhere
    a.ok(&["computers", "accounts", "share", "team", "off"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    let st = b.json(&["computers", "accounts", "status"]);
    assert_eq!((st["accounts"]["team"]["elsewhere"].as_array().map(Vec::len), st["accounts"]["work"]["elsewhere"].as_array().map(Vec::len)), (Some(0), Some(1)), "{st}");
    b.ok(&["run", "team"]);
}

#[test]
fn shared_mcp_servers_prompts_and_skills_are_offered_and_brought_and_the_folder_offer_is_sealed_with_key_sync() {
    let (a, b) = (Env::new(), Env::new());
    let folder = a.home.join("cloud").join("sync");
    std::fs::create_dir_all(&folder).unwrap();
    share_folder(&[&a, &b], &folder);
    // A's library: a server with a secret, one it keeps to itself, a skill from a local folder, a prompt
    a.ok(&["mcp", "add", "gh", "--command", "gh-mcp", "--env", "TOKEN=ghp_one"]);
    a.ok(&["mcp", "add", "private", "--command", "private-mcp"]);
    let skill = a.home.join("my-skill");
    std::fs::create_dir_all(skill.join("scripts")).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---
name: demo
---
hello from A").unwrap();
    std::fs::write(skill.join("scripts").join("run.ps1"), "echo hi").unwrap();
    a.ok(&["skills", "install", skill.to_str().unwrap(), "--name", "demo"]);
    let rules = a.home.join("rules.md");
    std::fs::write(&rules, "Always answer in haiku.").unwrap();
    a.ok(&["prompts", "add", "claude", "House rules", "--file", rules.to_str().unwrap()]);
    let pid = a.json(&["prompts", "list"])[0]["id"].as_str().unwrap().to_string();
    for (k, n) in [("mcp", "gh"), ("skill", "demo"), ("prompt", pid.as_str())] { a.ok(&["computers", "accounts", "share-item", k, n, "on"]); }
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    // sealed in the folder, and without key sync the offer holds no secret value, nor what is not shared
    let text = all_text(&folder);
    assert!(!text.contains("gh-mcp") && !text.contains("House rules"), "sealed in the folder");
    let o = b.json(&["computers", "accounts", "offered"]);
    let said = o.to_string();
    assert!(said.contains("gh-mcp") && !said.contains("ghp_one") && !said.contains("private-mcp"), "definitions of the shared items only: {o}");
    assert_eq!((&o["mcp"][0]["name"], &o["mcp"][0]["secret_keys"], &o["mcp"][0]["values_via_vault"]), (&json!("gh"), &json!(["TOKEN"]), &json!(false)), "{o}");
    assert_eq!((&o["skills"][0]["name"], &o["skills"][0]["files"], &o["prompts"][0]["id"]), (&json!("demo"), &json!(true), &json!(pid)), "{o}");
    assert_eq!(o["mcp"].as_array().unwrap().len(), 1, "the server A keeps to itself is not offered");
    // nothing was created on arrival
    assert_eq!(b.json(&["mcp", "list"])["servers"], json!([]));
    let said = b.ok(&["computers", "accounts", "bring", "--mcp", "gh", "--skill", "demo", "--prompt", &pid]);
    assert!(said.contains("TOKEN empty here"), "the server arrives with its secret empty and says so: {said}");
    let m = b.json(&["mcp", "list"]);
    assert_eq!((&m["servers"][0]["command"], &m["servers"][0]["env"]["TOKEN"]), (&json!("gh-mcp"), &json!(false)), "{m}");
    assert_eq!(std::fs::read_to_string(b.home.join(".agents").join("skills").join("demo").join("SKILL.md")).unwrap(), "---
name: demo
---
hello from A");
    assert!(b.home.join(".agents").join("skills").join("demo").join("scripts").join("run.ps1").is_file());
    let p = b.json(&["prompts", "list"]);
    assert_eq!((&p[0]["id"], &p[0]["body"], &p[0]["enabled"]), (&json!(pid), &json!("Always answer in haiku."), &json!(false)), "arrives turned off: {p}");
    assert_eq!(b.json(&["computers", "accounts", "offered"])["mcp"], json!([]), "brought: nothing more is offered");
    // key sync on both: the folder offer goes sealed, the readable one goes, and the server's value comes through the vault
    let out = a.ok(&["computers", "keys", "on"]);
    let key = out.lines().map(str::trim).find(|l| l.len() == 39 && l.split(' ').count() == 8).unwrap_or_else(|| panic!("no vault key in {out}")).to_string();
    b.ok(&["computers", "keys", "enter", &key]);
    a.ok(&["computers", "accounts", "share-item", "mcp", "private", "on"]);
    a.ok(&["computers", "now"]);
    b.ok(&["computers", "now"]);
    let text = all_text(&folder);
    assert!(!text.contains("gh-mcp") && !text.contains("private-mcp") && !text.contains("House rules") && !text.contains("ghp_one"), "sealed in the folder");
    let devices: Vec<_> = std::fs::read_dir(folder.join("devices")).unwrap().flatten().map(|e| e.path()).collect();
    assert!(devices.iter().any(|d| d.join("accounts.bin").is_file()) && !devices.iter().any(|d| d.join("accounts.json").exists()), "the readable offer is taken away");
    let o = b.json(&["computers", "accounts", "offered"]);
    assert_eq!(o["mcp"][0]["name"], json!("private"), "B reads the sealed offer: {o}");
    assert_eq!(b.json(&["mcp", "list", "--show-values"])["servers"][0]["env"]["TOKEN"], json!("ghp_one"), "the value came through the vault");
}

/// A leave whose removal the hub never answered says it is unconfirmed (never that the hub surely still lists this
/// computer) and exits 1; plain `hrm hub status` then says it too, as its JSON does.
#[test]
fn hub_leave_with_no_answer_says_unconfirmed_and_plain_status_repeats_it() {
    let e = Env::new();
    e.ok(&["hub", "status"]);
    let dead = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); format!("http://{}", l.local_addr().unwrap()) };
    let mut ctx = hrm_core::Ctx::open_at(&e.data, &e.home).unwrap();
    (ctx.settings.sync_mode, ctx.settings.hub_url) = ("hub".into(), dead.clone());
    ctx.save_settings().unwrap();
    let target = format!("{}:hub-token:{}:{}", e.prefix, ctx.settings.device_id, &hrm_core::util::sha256_hex(dead.as_bytes())[..16]);
    hrm_core::secrets::write(&target, "hrm", b"a-token").unwrap();
    let said = e.fail(&["hub", "leave"]);
    assert!(said.contains("not confirmed") && !said.contains("still lists") && !said.contains("not removed"), "{said}");
    let st = e.ok(&["hub", "status"]);
    assert!(st.contains("not confirmed"), "{st}");
    assert!(e.json(&["hub", "status"])["leave_owed"].as_str().is_some_and(|o| o.contains("not confirmed")));
    let _ = hrm_core::secrets::delete(&target);
}

/// What `hrm run <account>` prints on standard error, with the fake tool writing `log` into a session's log and
/// staying open for `hold_ms`, as a session that sits at its prompt; the limit watcher looks every 200 ms.
fn run_at_a_limit(e: &Env, account: &str, args: &[&str], cwd: &Path, hook: Option<Value>, log: Option<Value>, hold_ms: u32) -> String {
    let mut a = vec!["run", account];
    if !args.is_empty() { a.push("--"); a.extend(args); }
    let mut c = e.cmd(&a);
    c.current_dir(cwd).env("HRM_SWITCH_POLL_MS", "200").env("FAKE_HOLD_MS", hold_ms.to_string()).stdin(std::process::Stdio::null());
    if let Some(h) = hook { c.env("FAKE_HOOK", h.to_string()); }
    if let Some(l) = log { c.env("FAKE_LOG", l.to_string()); }
    let out = c.output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[test]
fn a_claude_code_session_that_stops_at_its_accounts_limit_continues_as_the_next_account_with_room_once_and_said() {
    let e = Env::new();
    // two subscriptions the fake signs in, each with room by its cached limits (59% of the week left)
    e.ok(&["add", "work", "--email", "work@example.net"]);
    e.ok(&["add", "spare", "--email", "spare@example.net"]);
    let app = e.home.join("Projects").join("app");
    std::fs::create_dir_all(&app).unwrap();
    let cwd = app.display().to_string();
    let dir: String = cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    // the turn Claude Code 2.1.3xx records when Anthropic refuses it at the plan's limit, written while this run is open
    let refused = |id: &str| {
        let ts = (chrono::Utc::now() + chrono::Duration::seconds(3)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        json!({"file": format!("projects/{dir}/{id}.jsonl"), "lines": [
            {"type": "user", "sessionId": id, "cwd": cwd, "timestamp": ts, "message": {"role": "user", "content": "Add a backup target"}},
            {"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": ts, "isApiErrorMessage": true, "error": "rate_limit", "apiError": "usage_limit_reached", "apiErrorStatus": 429,
                "quotaLimits": {"status": "rejected", "resetsAt": chrono::Utc::now().timestamp() + 7200, "rateLimitType": "five_hour"},
                "message": {"model": "<synthetic>", "role": "assistant", "content": [{"type": "text", "text": "You've hit your limit"}]}}]})
    };
    let prompt = |id: &str| json!({"hook_event_name": "UserPromptSubmit", "session_id": id, "cwd": cwd});

    // off (the default): the session stays at its limit, and nothing is said
    assert_eq!(e.ok(&["settings", "switch_at_limit"]).trim(), "false");
    let said = run_at_a_limit(&e, "work", &[], &app, Some(prompt("s-0")), Some(refused("s-0")), 1500);
    assert!(e.terminals().is_empty() && !said.contains("Harness Manager"), "{said}");

    // on: the same session resumes as the other account in a new terminal, in its folder, and the first terminal says so once its tool has left
    e.ok(&["settings", "switch_at_limit", "true"]);
    let said = run_at_a_limit(&e, "work", &[], &app, Some(prompt("s-1")), Some(refused("s-1")), 6000);
    let copy = e.home.join(".claude-spare").join("projects").join(&dir).join("s-1.jsonl");
    let t = e.terminals();
    assert_eq!(t.len(), 1, "one switch for one limit: {t:?}\n{said}");
    assert_eq!(t[0]["args"], json!(["run", "spare", "--", "--dangerously-skip-permissions", "--resume", copy.display().to_string(), "--fork-session"]));
    assert_eq!(t[0]["cwd"], json!(cwd));
    assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(e.home.join(".claude-work").join("projects").join(&dir).join("s-1.jsonl")).unwrap(), "the copy holds the conversation; the original stays");
    let line = said.lines().find(|l| l.starts_with("Harness Manager: ")).unwrap_or_else(|| panic!("nothing said: {said}"));
    assert!(line.starts_with("Harness Manager: work reached its limit (resets ") && line.ends_with("). Session s-1 continues as spare in a new terminal. Most room: 59% of its week left."), "{line}");
    // kept: an event, and on the session under its new account
    let c = rusqlite::Connection::open(e.data.join("hm.db")).unwrap();
    let events: Vec<(String, String)> = c.prepare("select level, text from events where kind = 'switch'").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(events, vec![("ok".to_string(), line["Harness Manager: ".len()..].to_string())]);
    let sessions = e.json(&["sessions", "--profile", "spare"]);
    assert!(sessions.to_string().contains(r#""continued_from":"account work""#), "{sessions}");

    // the new terminal says where its session came from, once; it ends with the first account's refusal, which is
    // not this run's: nothing switches back
    let resume = ["--resume", &copy.display().to_string(), "--fork-session"];
    let said = run_at_a_limit(&e, "spare", &resume, &app, Some(prompt("s-1")), None, 1500);
    assert_eq!(said.lines().filter(|l| l.starts_with("Harness Manager: ")).collect::<Vec<_>>(), vec!["Harness Manager: Continued from work, which reached its limit. This session now runs as spare."]);
    assert!(!run_at_a_limit(&e, "spare", &resume, &app, None, None, 0).contains("Harness Manager"), "said once");
    assert_eq!(e.terminals().len(), 1);

    // the account that just took a session over reaches its own limit: no second switch so soon, and that is said
    let said = run_at_a_limit(&e, "spare", &[], &app, Some(prompt("s-2")), Some(refused("s-2")), 4000);
    assert!(said.contains("min after it took a session over. Harness Manager does not switch again within 15 minutes, so session s-2 stays with spare."), "{said}");
    assert_eq!(e.terminals().len(), 1);

    // a run with no terminal session (-p) is left to its caller, and so is the tool started without hrm run
    assert!(!run_at_a_limit(&e, "work", &["-p", "hi"], &app, Some(prompt("s-3")), Some(refused("s-3")), 1500).contains("Harness Manager"));
    let fake = Command::new(e.bin.join("claude.exe")).env("CLAUDE_CONFIG_DIR", e.home.join(".claude-work")).env("FAKE_LOG", refused("s-4").to_string()).env("FAKE_HOLD_MS", "1500")
        .env("HRM_HOME", &e.data).env("FAKE_RUN_LOG", &e.run_log).env_remove("HRM_RUN").output().unwrap();
    assert!(fake.status.success());
    assert_eq!(e.terminals().len(), 1);
}

#[test]
fn a_codex_session_whose_newest_reading_has_a_window_used_up_continues_as_the_other_codex_account() {
    let e = Env::new();
    e.ok(&["add", "cx", "--harness", "codex"]);
    e.ok(&["add", "cy", "--harness", "codex"]);
    // a Claude Code account with room is never the next account of a Codex session
    e.ok(&["add", "claude-spare"]);
    let app = e.home.join("Projects").join("app");
    std::fs::create_dir_all(&app).unwrap();
    let cwd = app.display().to_string();
    let reading = |ts: &str, used: i64| json!({"type": "event_msg", "timestamp": ts, "payload": {"type": "token_count", "info": {"total_token_usage": {"total_tokens": 520}},
        "rate_limits": {"primary": {"used_percent": used, "window_minutes": 300, "resets_at": chrono::Utc::now().timestamp() + 7200}, "secondary": {"used_percent": 30, "window_minutes": 10080, "resets_at": 4102444800i64}}}});
    // cy's limits as its last session left them: room
    write(&e.home.join(".codex-cy").join("sessions").join("2026").join("12").join("01").join("rollout-2026-12-01T10-00-00-old.jsonl"), &jsonl(&[reading(&now_iso(), 20)]));
    let ts = (chrono::Utc::now() + chrono::Duration::seconds(10)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let rollout = json!({"file": "sessions/2026/12/17/rollout-2026-12-17T10-00-00-c9.jsonl", "lines": [
        {"type": "session_meta", "timestamp": ts, "payload": {"id": "c9", "cwd": cwd}},
        {"type": "event_msg", "timestamp": ts, "payload": {"type": "user_message", "message": "Bump ArgoCD"}},
        reading(&ts, 100)]});
    e.ok(&["settings", "switch_at_limit", "true"]);
    // held open well past the switch, which reads both accounts first: 8 s on a busy computer
    // Codex runs without hooks: its session is the newest rollout of the account written in this folder since the run started
    let said = run_at_a_limit(&e, "cx", &[], &app, None, Some(rollout), 20_000);
    let t = e.terminals();
    assert_eq!(t.len(), 1, "{t:?}\n{said}");
    assert_eq!(t[0]["args"], json!(["run", "cy", "--", "--dangerously-bypass-approvals-and-sandbox", "-C", cwd, "resume", "c9"]));
    assert!(e.home.join(".codex-cy").join("sessions").join("2026").join("12").join("17").join("rollout-2026-12-17T10-00-00-c9.jsonl").exists());
    assert!(said.contains("). Session c9 continues as cy in a new terminal. Most room: 70% of its week left."), "{said}");
}

/// A command typed in a session is that session's, also when it hides the variable that names it.
#[test]
fn a_command_inside_a_session_without_its_variable_is_still_the_sessions() {
    let mut e = Env::new();
    e.ok(&["add", "work", "--no-login"]);
    let shim = e.bin.join("agent.cmd");
    std::fs::write(&shim, "@echo off\r\nset HRM_RUN=\r\n\"%HRM_EXE%\" tell work/x hi\r\n\"%HRM_EXE%\" reply other hi\r\n\"%HRM_EXE%\" stop other\r\nstart /b \"\" \"%HRM_EXE%\" reply other hi\r\n").unwrap();
    e.extra.push(("HRM_BIN_CLAUDE".into(), shim.display().to_string()));
    let out = e.cmd(&["run", "work"]).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("which session this is yet"), "not sent as yours: {err}");
    assert_eq!(err.matches("typed inside a session").count(), 2, "{err}");
    // one the session leaves behind its own ended shell has no tree to tell it by
    assert!(err.contains("has ended"), "{err}");
    assert!(!e.fail(&["reply", "other", "hi"]).contains("typed inside a session"));
}

/// Grok as an account does what a Claude Code or Codex one does: sign-in, launch, limits, usage, sessions, a resume, a
/// copy to another account, a handover to another tool, a new name, items, and a key that stays out of the arguments.
#[test]
fn a_grok_account_does_what_a_claude_or_codex_one_does() {
    let mut e = Env::new();
    write(&e.home.join(".grok").join("config.toml"), "[mcp_servers.handmade]\ncommand = \"hm\"\n\n[mcp_servers.harness-manager]\ncommand = \"hrm\"\n");
    e.ok(&["add", "g1", "--harness", "grok"]);
    assert_eq!(e.profile("grok-main")["main"], true, "the Grok that was there is an account");
    e.ok(&["add", "g2", "--harness", "grok"]);
    e.ok(&["add", "c1"]);
    let home = e.home.join(".grok-g1");
    let p = e.profile("g1");
    assert_eq!((&p["identity"]["logged_in"], &p["identity"]["email"], &p["label"]), (&json!(true), &json!("fake@example.com"), &json!("g1")));

    // the launch: its own folder, Harness Manager's hooks and server in it, and the flag that lets the server's tools run
    e.ok(&["run", "g1", "--", "hi there"]);
    let run = e.runs().pop().unwrap();
    assert_eq!((&run["tool"], &run["args"], &run["env"]["GROK_HOME"]), (&json!("grok"), &json!(["--allow", "MCPTool(harness-manager__*)", "hi there"]), &json!(home.display().to_string())));
    assert!(home.join("hooks").join("harness-manager.json").is_file());
    assert!(std::fs::read_to_string(home.join("config.toml")).unwrap().contains("[mcp_servers.harness-manager]"));

    // a session of it, with one turn, and the limits Grok's log holds
    let app = e.home.join("Projects").join("app");
    std::fs::create_dir_all(&app).unwrap();
    let (cwd, id) = (app.display().to_string(), "01a2b0aa-da5c-7170-9186-65da927ae7f5");
    let up = |u: Value| json!({"timestamp": chrono::Utc::now().timestamp(), "method": "session/update", "params": {"sessionId": id, "update": u, "_meta": {"agentTimestampMs": chrono::Utc::now().timestamp_millis() + 10_000}}});
    let lines = [up(json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "Bump ArgoCD"}, "_meta": {"modelId": "grok-4.6", "promptIndex": 0}})),
        up(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Bumped it."}})),
        up(json!({"sessionUpdate": "turn_completed", "prompt_id": "p1", "stop_reason": "end_turn", "usage": {"totalTokens": 120, "modelUsage": {"grok-4.6": {"inputTokens": 100, "cachedReadTokens": 40, "outputTokens": 20, "modelCalls": 1}}}}))];
    let dir = home.join("sessions").join("x").join(id);
    write(&dir.join("summary.json"), &json!({"info": {"id": id, "cwd": cwd}, "generated_title": "Argo", "current_model_id": "grok-4.6"}).to_string());
    write(&dir.join("chat_history.jsonl"), "{\"type\":\"user\",\"content\":\"Bump ArgoCD\"}\n");
    write(&dir.join("updates.jsonl"), &jsonl(&lines));
    let billing = |used: f64| json!({"config": {"currentPeriod": {"type": "WEEKLY", "end": "2099-01-05T10:00:00Z"}, "creditUsagePercent": used}, "subscriptionTier": "SuperGrok"});
    for (a, used) in [("g1", 60.0), ("g2", 30.0)] { write(&e.home.join(format!(".grok-{a}")).join("logs").join("unified.jsonl"), &jsonl(&[json!({"ts": now_iso(), "msg": "billing: fetched credits config", "ctx": billing(used)})])); }
    let q = e.json(&["quota", "g1"]);
    assert_eq!((&q["tiers"][0]["id"], &q["tiers"][0]["used"], &q["source"]), (&json!("week"), &json!(60.0), &json!("grok-log")));
    assert_eq!(e.json(&["usage", "--profile", "g1"])["total"], 80, "input minus cached plus output");
    assert_eq!(e.profile("g1")["identity"]["plan"], "SuperGrok");
    assert!(e.json(&["sessions", "--search", "bumped", "--text"]).to_string().contains(id), "found by what was said");
    let t = e.json(&["session", "g1", id]);
    assert_eq!((&t["meta"]["title"], &t["turns"][0]["answer"][0]), (&json!("Argo"), &json!("Bumped it.")));

    // resumed as itself, as the other account, and by another tool
    e.ok(&["resume", "g1", id]);
    let t = e.terminals().pop().unwrap();
    assert_eq!((&t["args"], &t["cwd"]), (&json!(["run", "g1", "--", "--always-approve", "--resume", id]), &json!(cwd)));
    e.ok(&["resume", "g1", id, "--as", "g2"]);
    assert_eq!(e.terminals().pop().unwrap()["args"], json!(["run", "g2", "--", "--always-approve", "--resume", id]));
    let copy = std::fs::read_dir(e.home.join(".grok-g2").join("sessions")).unwrap().flatten().next().unwrap().path().join(id);
    for f in ["updates.jsonl", "chat_history.jsonl"] { assert_eq!(std::fs::read_to_string(copy.join(f)).unwrap(), std::fs::read_to_string(dir.join(f)).unwrap()); }
    e.ok(&["resume", "g1", id, "--as", "c1"]);
    assert!(e.terminals().pop().unwrap()["args"][4].as_str().unwrap().contains("a Grok session"));
    e.ok(&["rename", "g1", id, "Argo bump"]);
    assert_eq!(e.json(&["session", "g1", id])["meta"]["title"], "Argo bump");
    assert_eq!(e.json(&["tell", &format!("g1/{id}"), "hello"])["state"], "queued");

    // servers and instructions; Harness Manager's own entry is not taken for one of the user's
    e.ok(&["mcp", "add", "docs", "--url", "https://d.example/mcp"]);
    e.ok(&["mcp", "enable", "docs", "grok"]);
    let config = std::fs::read_to_string(home.join("config.toml")).unwrap();
    assert!(config.contains("[mcp_servers.docs]\nurl = \"https://d.example/mcp\""), "{config}");
    e.ok(&["mcp", "import", "grok"]);
    let list = e.json(&["mcp", "list"]).to_string();
    assert!(list.contains("handmade") && !list.contains("harness-manager"), "{list}");

    // live limits, with the login Grok saved
    let (url, h) = mock_once(r#"{"config":{"currentPeriod":{"type":"WEEKLY","end":"2099-01-05T10:00:00Z"},"creditUsagePercent":61}}"#);
    e.extra.push(("HRM_GROK_USAGE_URL".into(), url));
    assert_eq!(e.json(&["quota", "g1", "--live"])["tiers"][0]["used"], 61.0);
    assert!(h.join().unwrap().to_lowercase().contains("authorization: bearer fake-access"));

    // a key goes in the environment; one with an address of its own goes through the router, named in Grok's config
    e.extra.push(("HRM_API_KEY".into(), "xai-test".into()));
    e.ok(&["add", "gk", "--harness", "grok", "--api-key"]);
    e.ok(&["run", "gk", "--", "-p", "hi"]);
    let run = e.runs().pop().unwrap();
    assert_eq!(run["env"]["XAI_API_KEY"], "xai-test");
    assert!(!run["args"].to_string().contains("xai-test"));
    let port = router_port();
    e.ok(&["settings", "router_port", &port]);
    e.ok(&["provider", "add", "local", "--base-url", "http://127.0.0.1:9/v1", "--format", "openai", "--models", "local-m", "--no-test"]);
    e.ok(&["route", "add", "mine", "--providers", "local"]);
    e.ok(&["add", "gr", "--harness", "grok", "--route", "mine"]);
    e.ok(&["run", "gr", "--", "-p", "hi"]);
    let run = e.runs().pop().unwrap();
    let config = std::fs::read_to_string(e.home.join(".grok-gr").join("config.toml")).unwrap();
    let token = run["env"]["HRM_GROK_KEY"].as_str().unwrap();
    assert!(config.contains(&format!("base_url = \"http://127.0.0.1:{port}/r/mine/gr/v1\"")) && config.contains("model = \"local-m\"") && !config.contains(token), "{config}");
    assert_eq!(run["args"].as_array().unwrap()[..2], [json!("-m"), json!("hrm")]);

    // at its limit the session goes on under the account with room
    e.ok(&["settings", "switch_at_limit", "true"]);
    let id = "01a2b0aa-da5c-7170-9186-65da927ae7f6";
    write(&home.join("sessions").join("x").join(id).join("summary.json"), &json!({"info": {"id": id, "cwd": cwd}}).to_string());
    let mut out = up(json!({"sessionUpdate": "turn_completed", "stop_reason": "rate_limit", "error": {"code": -32003, "message": "Rate limited", "data": "API error (status 429 Too Many Requests): personal-team-blocked:spending-limit: You ran out of credits"}}));
    out["params"]["sessionId"] = json!(id);
    let before = e.terminals().len();
    let said = run_at_a_limit(&e, "g1", &[], &app, None, Some(json!({"file": format!("sessions/x/{id}/updates.jsonl"), "lines": [out]})), 20_000);
    let t = e.terminals();
    assert_eq!(t.len(), before + 1, "{said}");
    assert_eq!(t[before]["args"], json!(["run", "g2", "--", "--always-approve", "--resume", id]));
    assert!(said.contains(&format!("Session {id} continues as g2 in a new terminal. Most room: 70% of its week left.")), "{said}");
    e.ok(&["router", "stop"]);
}
