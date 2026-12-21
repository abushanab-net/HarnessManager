//! Related sessions (fixtures under tests/fixtures/claude and codex): Claude Code's sub-agent logs as sessions of
//! their own, Codex's spawned threads and forks, the nested list and its pages, the family, and ties of your own.

use std::path::Path;

use hrm_core::index::{refresh, Scope};
use hrm_core::registry::{Kind, Profile};
use hrm_core::service::{self, SessionFilter};
use hrm_core::{Ctx, SessionMeta};

const PARENT: &str = "7f3c9a10-0000-4000-8000-000000000001";
const SUB: &str = "7f3c9a10-0000-4000-8000-000000000001.agent-a5e1c2d3f4b5a6c7";
const CODEX: &str = "019a0000-0000-7000-8000-00000000c0de";
const SPAWNED: &str = "019a0000-0000-7000-8000-00000000c0d1";
const FORK: &str = "019a0000-0000-7000-8000-00000000c0d2";

fn copy_tree(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.path().is_dir() { copy_tree(&e.path(), &t); } else { std::fs::create_dir_all(to).unwrap(); std::fs::copy(e.path(), t).unwrap(); }
    }
}

/// A sandbox whose home holds the fixtures where Claude Code and Codex keep them, with a main account of each.
fn ctx() -> (tempfile::TempDir, Ctx) {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let dir = tempfile::tempdir().unwrap();
    let (home, fx) = (dir.path().join("home"), Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures"));
    copy_tree(&fx.join("claude"), &home.join(".claude").join("projects"));
    copy_tree(&fx.join("codex"), &home.join(".codex").join("sessions"));
    let ctx = Ctx::open_at(&dir.path().join("data"), &home).unwrap();
    let mut reg = ctx.registry().unwrap();
    for (name, h) in [("claude-main", "claude"), ("codex-main", "codex")] {
        reg.add_profile(Profile { name: name.into(), label: None, harness: h.into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    }
    ctx.save_registry(&reg).unwrap();
    refresh(&ctx, Scope::All).unwrap();
    (dir, ctx)
}

fn list(ctx: &Ctx, mode: &str) -> Vec<SessionMeta> { service::sessions(ctx, &SessionFilter { subagents: Some(mode.into()), ..Default::default() }).unwrap() }
fn ids(v: &[SessionMeta]) -> Vec<&str> { v.iter().map(|s| s.id.as_str()).collect() }
fn row<'a>(v: &'a [SessionMeta], id: &str) -> &'a SessionMeta { v.iter().find(|s| s.id == id).unwrap() }

#[test]
fn a_claude_sub_agent_is_a_session_of_its_own_and_its_tokens_are_counted_once() {
    let (_dir, mut ctx) = ctx();
    let v = list(&ctx, "flat");
    let (p, s) = (row(&v, PARENT), row(&v, SUB));
    let l = s.link.as_ref().unwrap();
    assert_eq!((l.kind.as_str(), l.source.as_str(), l.parent.as_str(), l.label.as_deref(), l.task.as_deref(), l.depth),
        ("subagent", "tool", &*format!("claude/claude-main/{PARENT}"), Some("Explore"), Some("Look for the flaky test"), 1));
    assert_eq!((s.title.as_str(), s.cwd.as_str(), s.project_key == p.project_key, s.profile.as_str()), ("Look for the flaky test", "C:\\work", true, "claude-main"));
    assert_eq!(s.resumable, Some(serde_json::json!(false)));
    assert_eq!((s.prompts, s.tool_calls), (1, 1), "its own lines, all of them its sidechain");
    // the parent counts its own lines, the sub-agent its own: together what the usage import stores, once
    assert_eq!((p.tokens, s.tokens), (350, 133));
    let c = p.children.as_ref().unwrap();
    assert_eq!((c.n, c.running, c.tokens, c.kinds.subagent), (1, 0, 133, 1));
    assert!(p.link.is_none() && s.children.is_none());
    service::import_usage(&ctx).unwrap();
    // each request once; the sub-agent's under its own session (KL-11), and the totals by account, project and day whole
    let counts = |ctx: &Ctx| -> (i64, i64, i64, i64, i64) { ctx.db.read(|c| Ok(c.query_row("select count(*), sum(input + output), sum(session_id = ?1), sum(session_id = ?2),
        (select sum(input + output) from usage_day where profile = 'claude-main') from usage where harness = 'claude'", [PARENT, SUB], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?)).unwrap() };
    assert_eq!(counts(&ctx), (4, 483, 2, 2, 483));
    let stats = |id: &str| { let v = hrm_core::dash::session_stats(&ctx, "claude-main", id).unwrap(); (v["requests"].as_i64().unwrap(), v["tokens"].as_i64().unwrap()) };
    assert_eq!((stats(PARENT), stats(SUB)), ((2, 350), (2, 133)), "the parent's numbers are its own lines; the sub-agent's, its own");
    // requests an earlier version filed under the parent move to the sub-agent when its log is read again, and no total moves
    ctx.db.with(|c| Ok(c.execute_batch(&format!("update usage set session_id = '{PARENT}'; delete from cursors;"))?)).unwrap();
    service::import_usage(&ctx).unwrap();
    assert_eq!(counts(&ctx), (4, 483, 2, 2, 483));
    // its transcript reads its own lines; the parent's step that started it carries the id the sub-agent names (KL-1)
    let t = service::transcript(&ctx, "claude-main", SUB).unwrap();
    assert_eq!(t.turns[0].prompt, "Search the tests for the upload retry.");
    assert_eq!(l.tool_use_id.as_deref(), Some("toolu_01"));
    let pt = service::transcript(&ctx, "claude-main", PARENT).unwrap();
    assert_eq!(pt.turns[0].steps.iter().find(|s| s.kind == "tool").map(|s| s.id.as_str()), Some("toolu_01"));
    let fam = service::session_family(&ctx, &format!("claude/claude-main/{SUB}")).unwrap();
    assert_eq!((fam["members"][0]["tool_use_id"].clone(), fam["members"][1]["tool_use_id"].clone()), (serde_json::Value::Null, serde_json::json!("toolu_01")));
    // turned off, the next walk lists them no more
    ctx.settings.related_claude_subagents = false;
    refresh(&ctx, Scope::All).unwrap();
    assert!(!ids(&list(&ctx, "flat")).contains(&SUB));
}

#[test]
fn a_claude_sub_agent_runs_while_its_parent_is_open_its_log_is_fresh_and_it_has_not_finished() {
    let (_dir, ctx) = ctx();
    let dir = ctx.home.join(".claude").join("projects").join("C--work").join(PARENT).join("subagents");
    let log = dir.join("agent-a5e1c2d3f4b5a6c7.jsonl");
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let line = serde_json::json!({"type": "assistant", "sessionId": PARENT, "agentId": "a5e1c2d3f4b5a6c7", "isSidechain": true, "cwd": "C:\\work", "timestamp": now,
        "message": {"id": "msg_s3", "role": "assistant", "model": "claude-haiku-4-5", "content": [{"type": "text", "text": "still looking"}]}});
    std::fs::write(&log, format!("{}{line}\n", std::fs::read_to_string(&log).unwrap())).unwrap();
    let meta = |finished: bool| std::fs::write(dir.join("agent-a5e1c2d3f4b5a6c7.meta.json"), serde_json::json!({"agentType": "Explore", "toolUseId": "toolu_01", "finished": finished}).to_string()).unwrap();
    meta(false);
    refresh(&ctx, Scope::All).unwrap();
    let state = || { let v = list(&ctx, "flat"); (row(&v, SUB).open, row(&v, PARENT).children.as_ref().unwrap().running) };
    assert_eq!(state(), (false, 0), "its parent is not open");
    // the parent's console works in it (no console runs in the sandbox: the column says so)
    let open = || ctx.db.with(|c| Ok(c.execute("update sessions set open = 1 where id = ?", [PARENT])?)).unwrap();
    open();
    assert_eq!(state(), (true, 1));
    let fam = service::session_family(&ctx, &format!("claude/claude-main/{PARENT}")).unwrap();
    assert_eq!(fam["members"][1]["open"], true);
    meta(true);
    assert_eq!(state(), (false, 0), "it says it finished");
}

#[test]
fn codex_threads_and_forks_nest_under_their_parent_and_pages_count_the_top_rows() {
    let (_dir, ctx) = ctx();
    let flat = list(&ctx, "flat");
    let spawned = row(&flat, SPAWNED).link.clone().unwrap();
    assert_eq!((spawned.kind.as_str(), spawned.source.as_str(), spawned.label.as_deref(), spawned.parent), ("subagent", "tool", Some("Cicero"), format!("codex/codex-main/{CODEX}")));
    let fork = row(&flat, FORK).link.clone().unwrap();
    assert_eq!((fork.kind.as_str(), fork.parent), ("fork", format!("codex/codex-main/{CODEX}")));
    let c = row(&flat, CODEX).children.clone().unwrap();
    assert_eq!((c.n, c.kinds.subagent, c.kinds.fork), (2, 1, 1));
    // flat: newest first, as before; nested: each top row and the rows below it in start order; hidden: the top rows alone
    assert_eq!(ids(&flat), vec![FORK, PARENT, SUB, CODEX, SPAWNED]);
    assert_eq!(ids(&list(&ctx, "nested")), vec![PARENT, SUB, CODEX, SPAWNED, FORK]);
    assert_eq!(ids(&list(&ctx, "hidden")), vec![PARENT, CODEX]);
    assert_eq!(ids(&service::sessions(&ctx, &SessionFilter::default()).unwrap()), ids(&list(&ctx, "nested")), "nested by default");
    // a page is so many top rows, each with its family whole
    let page = |n: i64| SessionFilter { per: Some(1), page: Some(n), ..Default::default() };
    assert_eq!(ids(&service::sessions(&ctx, &page(0)).unwrap()), vec![PARENT, SUB]);
    assert_eq!(ids(&service::sessions(&ctx, &page(1)).unwrap()), vec![CODEX, SPAWNED, FORK]);
    assert!(service::sessions(&ctx, &page(2)).unwrap().is_empty());
    assert_eq!(service::sessions_total(&ctx, &page(0)).unwrap(), 2);
    assert_eq!(service::sessions_total(&ctx, &SessionFilter { subagents: Some("flat".into()), ..page(0) }).unwrap(), 5);
    assert_eq!(service::sessions_by_tool(&ctx, &page(0)).unwrap().into_iter().collect::<Vec<_>>(), vec![("claude".to_string(), 1), ("codex".to_string(), 1)]);
    let groups = service::grouped_sessions(&ctx, &page(1), "tool").unwrap();
    assert_eq!(groups.iter().map(|g| (g.key.as_str(), ids(&g.sessions).len(), g.total)).collect::<Vec<_>>(), vec![("codex", 3, 1)], "a group counts its top rows");
    // a child the filter matches without its parent stands on its own
    assert_eq!(ids(&service::sessions(&ctx, &SessionFilter { id: Some(FORK.into()), ..Default::default() }).unwrap()), vec![FORK]);
    assert!(service::sessions(&ctx, &SessionFilter { subagents: Some("tree".into()), ..Default::default() }).is_err());
    // the family, from any member: its top first, then depth first
    let fam = service::session_family(&ctx, &format!("codex/codex-main/{FORK}")).unwrap();
    assert_eq!(fam["root"], format!("codex/codex-main/{CODEX}"));
    let m: Vec<(String, i64, serde_json::Value)> = fam["members"].as_array().unwrap().iter().map(|m| (m["key"].as_str().unwrap().rsplit('/').next().unwrap().to_string(), m["depth"].as_i64().unwrap(), m["kind"].clone())).collect();
    assert_eq!(m, vec![(CODEX.into(), 0, serde_json::Value::Null), (SPAWNED.into(), 1, "subagent".into()), (FORK.into(), 1, "fork".into())]);
}

#[test]
fn ties_of_your_own_hold_refuse_a_loop_and_a_detach_stands_alone() {
    let (_dir, ctx) = ctx();
    let (parent, codex, spawned) = (format!("claude/claude-main/{PARENT}"), format!("codex/codex-main/{CODEX}"), format!("codex/codex-main/{SPAWNED}"));
    service::session_link_set(&ctx, &codex, &parent).unwrap();
    assert_eq!(ids(&list(&ctx, "nested")), vec![PARENT, CODEX, SPAWNED, FORK, SUB], "the parent's children in start order, each with its own below it");
    assert_eq!(service::sessions_total(&ctx, &SessionFilter::default()).unwrap(), 1);
    // the rows below go in their top row's group, whatever their own
    let groups = service::grouped_sessions(&ctx, &SessionFilter::default(), "tool").unwrap();
    assert_eq!(groups.iter().map(|g| (g.key.as_str(), g.sessions.len(), g.total)).collect::<Vec<_>>(), vec![("claude", 5, 1)]);
    let v = list(&ctx, "flat");
    let l = row(&v, CODEX).link.clone().unwrap();
    assert_eq!((l.kind.as_str(), l.source.as_str(), l.depth), ("manual", "you", 1));
    assert_eq!(row(&v, SPAWNED).link.as_ref().unwrap().depth, 2);
    let c = row(&v, PARENT).children.clone().unwrap();
    assert_eq!((c.n, c.kinds.subagent, c.kinds.manual, c.kinds.fork), (4, 2, 1, 1));
    // the parent below its own child: refused; so is a session tied to itself
    assert!(service::session_link_set(&ctx, &parent, &spawned).unwrap_err().to_string().contains("loop"));
    assert!(service::session_link_set(&ctx, &parent, &parent).is_err());
    assert!(service::session_link_set(&ctx, "codex/codex-main/nope", &parent).is_err());
    // a detach hides the tool's own link
    service::session_link_clear(&ctx, &spawned).unwrap();
    let v = list(&ctx, "flat");
    assert!(row(&v, SPAWNED).link.is_none());
    assert_eq!(ids(&list(&ctx, "hidden")), vec![PARENT, SPAWNED]);
}

/// With families off and no choice in the filter, OpenCode's child sessions stay out of the list, as they did before
/// families existed (KL-9); asked for flat, they are rows of their own, and nested they sit under their parent.
#[test]
fn opencode_child_sessions_stay_out_with_families_off_as_they_did_before() {
    let (_d, mut ctx) = ctx();
    let p = Profile { name: "opencode-main".into(), label: None, harness: "opencode".into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(p.clone()).unwrap();
    ctx.save_registry(&reg).unwrap();
    let file = hrm_core::harness::opencode::OpenCode.data_dir(&ctx, &p).join("opencode.db");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("create table session(id text, parent_id text, title text, directory text, time_created int, time_updated int, time_archived int, tokens_input int, tokens_output int, model text);
        create table message(id text, session_id text, time_created int, time_updated int, data text);
        create table part(id text, message_id text, session_id text, time_created int, time_updated int, data text);
        insert into session values('ses_1', null, 'Fix the flaky build', 'C:/work', 5, 9, null, 300, 40, '');
        insert into session values('ses_2', 'ses_1', 'Look for the flaky test (@general subagent)', 'C:/work', 8, 10, null, 20, 5, '');").unwrap();
    drop(db);
    refresh(&ctx, Scope::All).unwrap();
    let has = |v: &[SessionMeta], id: &str| v.iter().any(|s| s.id == id);
    assert!(has(&list(&ctx, "flat"), "ses_2") && has(&list(&ctx, "nested"), "ses_2"), "asked for, the child is listed");
    ctx.settings.related_group = false;
    let plain = service::sessions(&ctx, &SessionFilter::default()).unwrap();
    assert!(has(&plain, "ses_1") && !has(&plain, "ses_2"), "families off: the child stays out, its parent stays");
    assert_eq!(service::sessions_total(&ctx, &SessionFilter { harness: Some("opencode".into()), ..Default::default() }).unwrap(), 1);
}

/// The switch for Claude Code's sub-agents takes effect when it is flipped, not at the next full refresh (KL-12).
#[test]
fn the_claude_sub_agent_switch_takes_effect_at_once() {
    let (_d, ctx) = ctx();
    assert!(ids(&list(&ctx, "flat")).contains(&SUB));
    let off = service::settings_set(&ctx, "related_claude_subagents", serde_json::json!(false)).unwrap();
    assert!(!ids(&list(&off, "flat")).contains(&SUB), "off: the sub-agent leaves the list at once");
    let on = service::settings_set(&off, "related_claude_subagents", serde_json::json!(true)).unwrap();
    assert!(ids(&list(&on, "flat")).contains(&SUB), "on again: it is back at once");
}
