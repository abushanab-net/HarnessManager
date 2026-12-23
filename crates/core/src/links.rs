//! Related sessions: each session's tie to the one that started it. The tools say so in their own logs (a sub-agent,
//! a fork; the scans put it in `SessionMeta::link`), Harness Manager knows the forks it made (`forked:` in kv) and the
//! `hrm run` started inside another (`run_state.parent_run`), a tool process can be seen running under another
//! session's, and you can tie or untie any two. Every source but the tools' is kept in `session_link`, one row per
//! child, so it outlives the processes. When they disagree: you, then the tool, then Harness Manager, then what was seen;
//! a detach of yours (a row with no parent) hides the others.

use std::collections::{HashMap, HashSet};

use anyhow::{bail, Result};
use rusqlite::{params, Connection};

use crate::model::{Children, Link, RunningConsole};
use crate::util::now_ms;
use crate::Ctx;

/// One session of the index as the graph needs it.
pub struct Node { pub key: String, pub local: bool, pub link: Option<Link>, pub tokens: i64, pub open: bool, pub started: i64 }

/// What `session_link` holds: child key -> (parent key, kind, source); a parent of "" is a detach.
type Stored = HashMap<String, (String, String, String)>;

fn stored(ctx: &Ctx) -> Stored {
    ctx.db.read(|c| {
        let mut st = c.prepare("select child, parent, kind, source from session_link")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?.flatten().collect();
        Ok(v)
    }).unwrap_or_default()
}

/// The link that holds for one session, by the order of the sources.
fn effective(n: &Node, table: &Stored, forks: &HashMap<String, String>) -> Option<Link> {
    if let Some((parent, kind, _)) = table.get(&n.key).filter(|r| r.2 == "you") {
        return Some(Link::new(kind, "you", parent.clone())).filter(|l| !l.parent.is_empty() && l.parent != n.key);
    }
    // continued here from another account: the same id under that account (one from another computer has this very key)
    let fork = n.local.then(|| forks.get(&n.key)).flatten().and_then(|d| d.strip_prefix("account:")).and_then(|a| {
        let (h, rest) = n.key.split_once('/')?;
        Some(Link::new("fork", "hrm", format!("{h}/{a}/{}", rest.split_once('/')?.1)))
    });
    n.link.clone().or(fork).or_else(|| table.get(&n.key).map(|(p, k, s)| Link::new(k, s, p.clone()))).filter(|l| !l.parent.is_empty() && l.parent != n.key)
}

/// Every session's link and family, over the whole index. The empty one knows no link: for a read that only names
/// sessions and so has no need to read the whole index (`service::sessions_in`).
#[derive(Default)]
pub struct Graph { links: HashMap<String, Link>, kids: HashMap<String, Vec<String>>, info: HashMap<String, (i64, bool)> }

impl Graph {
    pub fn new(ctx: &Ctx, nodes: Vec<Node>) -> Graph {
        let (table, forks) = (stored(ctx), crate::transcripts::forks(ctx));
        let mut g = Graph { links: HashMap::new(), kids: HashMap::new(), info: HashMap::new() };
        let mut started = HashMap::new();
        for n in nodes {
            if let Some(l) = effective(&n, &table, &forks) { g.links.insert(n.key.clone(), l); }
            started.insert(n.key.clone(), n.started);
            g.info.insert(n.key, (n.tokens, n.open));
        }
        for (child, l) in &g.links { g.kids.entry(l.parent.clone()).or_default().push(child.clone()); }
        for v in g.kids.values_mut() { v.sort_by_key(|k| (started.get(k).copied().unwrap_or(0), k.clone())); }
        g
    }

    pub fn knows(&self, key: &str) -> bool { self.info.contains_key(key) }

    pub fn parent(&self, key: &str) -> Option<&str> { self.links.get(key).map(|l| l.parent.as_str()) }

    /// The ancestors, nearest first; a loop of links ends the walk before it comes round.
    fn up<'a>(&'a self, key: &'a str) -> Vec<&'a str> {
        let (mut out, mut seen, mut k) = (vec![], HashSet::from([key]), key);
        while let Some(p) = self.parent(k) {
            if !seen.insert(p) { break; }
            out.push(p);
            k = p;
        }
        out
    }

    /// The top of a session's family (itself when it has no parent).
    pub fn root(&self, key: &str) -> String { self.up(key).last().copied().unwrap_or(key).to_string() }

    /// The link that holds, its depth counted in the family.
    pub fn link(&self, key: &str) -> Option<Link> { self.links.get(key).map(|l| Link { depth: self.up(key).len() as u32, ..l.clone() }) }

    /// Everything below a session, depth first with each one's children in start order, each once, with its depth below `key`.
    pub fn below(&self, key: &str) -> Vec<(String, u32)> {
        let (mut out, mut seen, mut stack) = (vec![], HashSet::from([key.to_string()]), vec![(key.to_string(), 0u32)]);
        while let Some((k, d)) = stack.pop() {
            if d > 0 { out.push((k.clone(), d)); }
            for c in self.kids.get(&k).into_iter().flatten().rev() {
                if seen.insert(c.clone()) { stack.push((c.clone(), d + 1)); }
            }
        }
        out
    }

    /// The counts of a session's family below it, or None when it has none.
    pub fn children(&self, key: &str) -> Option<Children> {
        let below = self.below(key);
        if below.is_empty() { return None; }
        let mut c = Children::default();
        for (k, _) in &below {
            let (tokens, open) = self.info.get(k).copied().unwrap_or_default();
            c.n += 1;
            c.running += open as u32;
            c.tokens += tokens;
            match self.links.get(k).map(|l| l.kind.as_str()) {
                Some("subagent") => c.kinds.subagent += 1,
                Some("fork") => c.kinds.fork += 1,
                Some("inside") => c.kinds.inside += 1,
                _ => c.kinds.manual += 1,
            }
        }
        Some(c)
    }

    /// Tie `child` to `parent` by your hand: both are sessions of the index, and the parent is not the child nor below it.
    pub fn set(&self, ctx: &Ctx, child: &str, parent: &str) -> Result<()> {
        if child == parent { bail!("a session cannot be tied to itself"); }
        for k in [child, parent] { if !self.knows(k) { bail!("no session {k} in the index"); } }
        if self.up(parent).contains(&child) { bail!("{parent} is below {child}: tying them would make a loop"); }
        put_yours(ctx, child, parent)
    }

    /// Whether a session counts as running here: a console works in it, or it is a Claude Code sub-agent at work (KL-2).
    pub fn is_open(&self, key: &str) -> bool { self.info.get(key).is_some_and(|i| i.1) }
}

/// Untie `child` by your hand: whatever any source says, it stands alone until you tie it again.
pub fn clear(ctx: &Ctx, child: &str) -> Result<()> { put_yours(ctx, child, "") }

/// A tie (or, with no parent, an untie) of yours, journaled so your other computers make it too (KL-3). Its time is
/// later than the one it replaces even when this computer's clock is behind, so every computer keeps it.
pub(crate) fn put_yours(ctx: &Ctx, child: &str, parent: &str) -> Result<()> {
    let (device, journal) = (ctx.db.device.clone(), ctx.db.journal);
    ctx.db.with(|c| {
        let tx = c.transaction()?;
        let at: i64 = tx.query_row("select max(?1, coalesce((select min(at, ?3) + 1 from session_link where child = ?2 and source = 'you'), 0))", params![now_ms(), child, crate::journal::LATEST], |r| r.get(0))?;
        tx.execute("insert or replace into session_link(child, parent, kind, source, at, device) values(?, ?, 'manual', 'you', ?, ?)", params![child, parent, at, device])?;
        if journal { crate::journal::record_at(&tx, at, "link", child, &serde_json::json!({"parent": parent}))?; }
        tx.commit()?;
        Ok(())
    })
}

/// Another computer's tie or untie (`device`, made at `at`), from its journal: it replaces what a tool's process was
/// seen or Harness Manager said here, and one of yours when it is the later (the computer's id decides between equal times).
pub(crate) fn apply_journal(tx: &Connection, device: &str, child: &str, parent: &str, at: i64) -> rusqlite::Result<usize> {
    tx.execute("insert into session_link(child, parent, kind, source, at, device) values(?1, ?2, 'manual', 'you', ?3, ?4)
        on conflict(child) do update set parent = ?2, kind = 'manual', source = 'you', at = ?3, device = ?4
        where session_link.source <> 'you' or ?3 > session_link.at or (?3 = session_link.at and ?4 > session_link.device)", params![child, parent, at, device])
}

/// A Claude Code sub-agent runs inside its parent's process, so no console names it: it counts as running while its parent
/// is open, its log (the row's key here: `claude|<account>|<path>`) was written in the last two minutes and its
/// `.meta.json` does not say it finished (KL-2). The file is read only for such a recent sub-agent of an open session.
pub fn sub_agent_running(row_key: &str, link: Option<&Link>, last_active_at: i64, open: &HashSet<String>) -> bool {
    let Some((_, path)) = row_key.strip_prefix("claude|").and_then(|k| k.split_once('|')) else { return false };
    let path = std::path::Path::new(path);
    link.is_some_and(|l| l.kind == "subagent" && l.source == "tool" && open.contains(&l.parent)) && now_ms() - last_active_at < 120_000
        && crate::harness::claude::sub_agent(path).is_some()
        && crate::util::read_json(&path.with_extension("meta.json")).is_none_or(|m| m["finished"] != true)
}

/// The `hrm run`s started inside another whose sessions both are known now: kept, before either row goes. Over a link
/// only seen; never over yours.
pub fn settle_runs(c: &Connection) -> rusqlite::Result<usize> {
    c.execute("insert into session_link(child, parent, kind, source, at)
        select k.harness || '/' || k.profile || '/' || k.session_id, p.harness || '/' || p.profile || '/' || p.session_id, 'inside', 'hrm', ?1
        from run_state k join run_state p on p.run = k.parent_run
        where k.parent_run <> '' and k.session_id <> '' and p.session_id <> '' and not (k.harness = p.harness and k.profile = p.profile and k.session_id = p.session_id)
        on conflict(child) do update set parent = excluded.parent, kind = excluded.kind, source = excluded.source, at = excluded.at where session_link.source = 'seen'", [now_ms()])
}

/// The consoles running now that were started inside another session: their process's environment names another
/// `hrm run` (the tools pass theirs down to what they start), or one of its ancestors is another session's tool
/// process. Kept as seen, once. Each console is looked at once per process (its environment and parents do not change),
/// unless it named a run whose session is not known yet. `consoles`: (tool, account, console) of every account.
/// Whether a process that started at `parent` can be the parent of one that started at `child`: not when it started
/// later. A start time that cannot be read decides nothing.
fn born_before(parent: Option<i64>, child: Option<i64>) -> bool { !matches!((parent, child), (Some(p), Some(c)) if p > c) }

/// The processes above `pid`, the nearest first, as far as each parent still runs. A "parent" that started after its
/// child holds a reused id: the real one has ended (KL-7).
fn above(pid: u32, parents: &HashMap<u32, u32>) -> impl Iterator<Item = u32> + '_ {
    let mut seen = HashSet::from([pid]);
    std::iter::successors(Some(pid), move |p| {
        let up = *parents.get(p)?;
        (seen.insert(up) && born_before(crate::procs::start_ms(up), crate::procs::start_ms(*p))).then_some(up)
    }).skip(1)
}

/// The `hrm run` this process was started under, whatever its environment says; None in a shell of the user's own.
pub fn run_above(ctx: &Ctx) -> Option<String> {
    let runs: HashMap<u32, (String, i64)> = ctx.db.read(|c| {
        let mut st = c.prepare("select pid, run, started from run_state")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.flatten().collect();
        Ok(v)
    }).ok().filter(|r: &HashMap<_, _>| !r.is_empty())?;
    let (_, parents) = crate::procs::lineage(&[], "");
    let run = above(std::process::id(), &parents).find_map(|p| runs.get(&p).filter(|(_, started)| *started == 0 || crate::procs::start_ms(p) == Some(*started)));
    run.map(|(run, _)| run.clone())
}

pub fn note_seen(ctx: &Ctx, consoles: &[(String, String, RunningConsole)]) {
    if !ctx.settings.related_inside { return; }
    if let Err(e) = ctx.db.with(|c| Ok(settle_runs(c)?)) { crate::log::warn(&format!("links: runs: {e:#}")); }
    static LOOKED: std::sync::Mutex<Option<HashSet<(u32, String)>>> = std::sync::Mutex::new(None);
    let named: Vec<(String, u32)> = consoles.iter().filter_map(|(h, p, r)| r.session_id.as_ref().map(|id| (format!("{h}/{p}/{id}"), r.pid))).collect();
    // a process two sessions share (Codex's app-server) says nothing about either
    let mut by_pid: HashMap<u32, Vec<&str>> = HashMap::new();
    for (k, pid) in &named { by_pid.entry(*pid).or_default().push(k); }
    let linked: HashSet<String> = stored(ctx).into_keys().collect();
    let todo: Vec<&(String, u32)> = {
        let looked = LOOKED.lock().unwrap_or_else(|e| e.into_inner());
        named.iter().filter(|(k, pid)| !linked.contains(k) && !looked.as_ref().is_some_and(|l| l.contains(&(*pid, k.clone())))).collect()
    };
    if todo.is_empty() { return; }
    let runs: HashMap<String, String> = ctx.db.read(|c| {
        let mut st = c.prepare("select run, harness || '/' || profile || '/' || session_id from run_state where session_id <> ''")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.flatten().collect();
        Ok(v)
    }).unwrap_or_default();
    let (env, parents) = crate::procs::lineage(&todo.iter().map(|(_, pid)| *pid).collect::<Vec<_>>(), crate::hooks::RUN_VAR);
    let mut done = vec![];
    for (key, pid) in todo {
        let own = |k: &str| k == key || by_pid.get(pid).is_some_and(|v| v.contains(&k));
        let run = env.get(pid);
        let by_env = run.and_then(|r| runs.get(r)).filter(|k| !own(k)).cloned();
        let by_tree = || above(*pid, &parents).find_map(|up| match by_pid.get(&up).map(|v| v.as_slice()) { Some([k]) => Some(k.to_string()), _ => None }).filter(|k| !own(k));
        if let Some(parent) = by_env.or_else(by_tree) {
            let r = ctx.db.with(|c| Ok(c.execute("insert into session_link(child, parent, kind, source, at) values(?, ?, 'inside', 'seen', ?) on conflict(child) do nothing", params![key, parent, now_ms()])?));
            if let Err(e) = r { crate::log::warn(&format!("links: {key}: {e:#}")); continue; }
        } else if run.is_some_and(|r| !runs.contains_key(r)) {
            continue; // its run's session is not known yet: looked at again next time
        }
        done.push((*pid, key.clone()));
    }
    LOOKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).extend(done);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(key: &str, link: Option<Link>) -> Node { Node { key: key.into(), local: true, link, tokens: 10, open: false, started: 0 } }
    fn ctx(t: &tempfile::TempDir) -> Ctx { Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap() }
    fn tool(parent: &str) -> Option<Link> { Some(Link::new("subagent", "tool", parent.into())) }

    #[test]
    fn the_run_a_command_was_typed_under_is_read_from_the_process_tree() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        assert_eq!(run_above(&ctx), None);
        let (_, parents) = crate::procs::lineage(&[], "");
        let parent = parents[&std::process::id()];
        let started = crate::procs::start_ms(parent).unwrap();
        let put = |run: &str, pid: u32, started: i64| ctx.db.with(|c| Ok(c.execute("insert or replace into run_state(run, pid, started, profile, harness) values(?, ?, ?, 'a', 'claude')", params![run, pid, started])?)).unwrap();
        put("self", std::process::id(), 0);
        put("reused", parent, started - 60_000);
        assert_eq!(run_above(&ctx), None, "neither this process nor an ended run whose id was given again");
        ctx.db.with(|c| Ok(c.execute("delete from run_state where run = 'reused'", [])?)).unwrap();
        put("outer", parent, started);
        assert_eq!(run_above(&ctx).as_deref(), Some("outer"));
    }

    #[test]
    fn you_then_the_tool_then_harness_manager_then_what_was_seen_and_a_detach_hides_them_all() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let put = |child: &str, parent: &str, kind: &str, source: &str| ctx.db.with(|c| Ok(c.execute("insert or replace into session_link(child, parent, kind, source, at) values(?, ?, ?, ?, 0)", params![child, parent, kind, source])?)).unwrap();
        ctx.db.kv_set("forked:claude/b/f1", r#"{"account": "a", "at": 1}"#).unwrap();
        put("claude/a/s1", "claude/a/p", "inside", "seen");
        put("claude/b/f1", "claude/a/p", "inside", "seen");
        put("claude/a/s3", "claude/a/p", "inside", "hrm");
        let g = Graph::new(&ctx, vec![node("claude/a/p", None), node("claude/a/q", None), node("claude/a/s1", tool("claude/a/q")), node("claude/b/f1", None), node("claude/a/s3", None)]);
        let l = |k: &str| g.link(k).map(|l| (l.parent, l.kind, l.source));
        assert_eq!(l("claude/a/s1"), Some(("claude/a/q".into(), "subagent".into(), "tool".into())), "the tool over what was seen");
        assert_eq!(l("claude/b/f1"), Some(("claude/a/f1".into(), "fork".into(), "hrm".into())), "Harness Manager's fork over what was seen");
        assert_eq!(l("claude/a/s3"), Some(("claude/a/p".into(), "inside".into(), "hrm".into())));
        // yours over the tool's; a detach over everything
        g.set(&ctx, "claude/a/s1", "claude/a/p").unwrap();
        clear(&ctx, "claude/b/f1").unwrap();
        let g = Graph::new(&ctx, vec![node("claude/a/p", None), node("claude/a/q", None), node("claude/a/s1", tool("claude/a/q")), node("claude/b/f1", None), node("claude/a/s3", None)]);
        assert_eq!(g.link("claude/a/s1").map(|l| (l.parent, l.kind, l.source)), Some(("claude/a/p".into(), "manual".into(), "you".into())));
        assert_eq!(g.link("claude/b/f1"), None);
        let c = g.children("claude/a/p").unwrap();
        assert_eq!((c.n, c.tokens, c.kinds.manual, c.kinds.inside), (2, 20, 1, 1));
        // what is seen later never replaces yours, and Harness Manager's replaces only what was seen
        ctx.db.with(|c| Ok(c.execute("insert into session_link(child, parent, kind, source, at) values('claude/a/s1', 'claude/a/q', 'inside', 'seen', 0) on conflict(child) do nothing", [])?)).unwrap();
        assert_eq!(stored(&ctx)["claude/a/s1"].2, "you");
    }

    #[test]
    fn a_parent_process_that_started_after_its_child_holds_a_reused_id() {
        assert!(born_before(Some(100), Some(200)), "started first: can be the parent");
        assert!(!born_before(Some(300), Some(200)), "started after the child: a reused id");
        assert!(born_before(None, Some(200)) && born_before(Some(300), None), "an unread start time decides nothing");
    }

    #[test]
    fn a_tie_that_would_loop_or_names_itself_or_an_unknown_session_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        let g = Graph::new(&ctx, vec![node("a/x/1", None), node("a/x/2", tool("a/x/1")), node("a/x/3", tool("a/x/2"))]);
        assert_eq!(g.link("a/x/3").unwrap().depth, 2);
        assert_eq!(g.root("a/x/3"), "a/x/1");
        assert_eq!(g.below("a/x/1"), vec![("a/x/2".to_string(), 1), ("a/x/3".to_string(), 2)]);
        assert!(g.set(&ctx, "a/x/1", "a/x/3").unwrap_err().to_string().contains("loop"));
        assert!(g.set(&ctx, "a/x/1", "a/x/1").is_err());
        assert!(g.set(&ctx, "a/x/1", "a/x/9").is_err());
        g.set(&ctx, "a/x/3", "a/x/1").unwrap();
        // a loop the tools made all the same (a tie of yours, then their logs) ends every walk
        let g = Graph::new(&ctx, vec![node("a/x/1", tool("a/x/3")), node("a/x/2", tool("a/x/1")), node("a/x/3", None)]);
        assert_eq!(g.below("a/x/1").len(), 2);
        assert!(g.link("a/x/1").unwrap().depth <= 2);
    }

    #[test]
    fn an_hrm_run_started_inside_another_is_kept_once_both_sessions_are_known() {
        let t = tempfile::tempdir().unwrap();
        let ctx = ctx(&t);
        ctx.db.with(|c| {
            c.execute("insert into run_state(run, pid, started, profile, harness, session_id, parent_run) values('outer', 1, 1, 'a', 'claude', 'p1', '')", [])?;
            c.execute("insert into run_state(run, pid, started, profile, harness, session_id, parent_run) values('inner', 2, 2, 'b', 'codex', '', 'outer')", [])?;
            assert_eq!(settle_runs(c)?, 0, "the inner session is not known yet");
            c.execute("update run_state set session_id = 'c1' where run = 'inner'", [])?;
            assert_eq!(settle_runs(c)?, 1);
            Ok(())
        }).unwrap();
        assert_eq!(stored(&ctx)["codex/b/c1"], ("claude/a/p1".into(), "inside".into(), "hrm".into()));
        // a console seen with nothing to say leaves nothing
        note_seen(&ctx, &[("claude".into(), "a".into(), RunningConsole { pid: std::process::id(), started_at: None, cwd: None, session_id: Some("p1".into()) })]);
        assert!(!stored(&ctx).contains_key("claude/a/p1"));
        // a console whose process runs under another session's process was started inside it, and is kept so
        let me = std::process::id();
        let Some(&up) = crate::procs::lineage(&[], "").1.get(&me) else { return };
        let console = |pid, id: &str| RunningConsole { pid, started_at: None, cwd: None, session_id: Some(id.into()) };
        note_seen(&ctx, &[("claude".into(), "a".into(), console(me, "p2")), ("codex".into(), "b".into(), console(up, "c9"))]);
        assert_eq!(stored(&ctx)["claude/a/p2"], ("codex/b/c9".into(), "inside".into(), "seen".into()));
    }

    /// A computer with sync on through the folder `shared` (as the journal's own tests make one).
    fn synced(dir: &std::path::Path, name: &str, shared: &std::path::Path) -> Ctx {
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
        let mut ctx = Ctx::open_at(&dir.join(name), &dir.join("home")).unwrap();
        ctx.settings.device_name = name.into();
        ctx.settings.sync_mode = "folder".into();
        ctx.settings.sync_folder = shared.display().to_string();
        ctx.save_settings().unwrap();
        Ctx::open_at(&dir.join(name), &dir.join("home")).unwrap()
    }

    #[test]
    fn ties_and_unties_of_yours_reach_your_other_computers_and_the_later_one_holds() {
        let t = tempfile::tempdir().unwrap();
        let shared = t.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let (a, b) = (synced(t.path(), "A", &shared), synced(t.path(), "B", &shared));
        struct Keys(Vec<String>);
        impl Drop for Keys { fn drop(&mut self) { for id in &self.0 { let _ = crate::secrets::delete(&crate::sync::peer::identity::target(id)); } } }
        let _k = Keys(vec![a.settings.device_id.clone(), b.settings.device_id.clone()]);
        let sync = || for c in [&a, &b, &a, &b] { crate::journal::round(c).unwrap(); };
        let you = |c: &Ctx, k: &str| stored(c).get(k).filter(|r| r.2 == "you").map(|r| r.0.clone());
        // B saw c2 running inside p1: A's untie holds over that there too
        b.db.with(|c| Ok(c.execute("insert into session_link(child, parent, kind, source, at) values('claude/work/c2', 'claude/work/p1', 'inside', 'seen', 0)", [])?)).unwrap();
        put_yours(&a, "claude/work/c1", "claude/work/p1").unwrap();
        clear(&a, "claude/work/c2").unwrap();
        sync();
        assert_eq!((you(&b, "claude/work/c1"), you(&b, "claude/work/c2")), (Some("claude/work/p1".into()), Some(String::new())));
        // the later tie wins on both, whichever entry each applies last
        std::thread::sleep(std::time::Duration::from_millis(3));
        put_yours(&b, "claude/work/c1", "claude/work/p2").unwrap();
        sync();
        assert_eq!((you(&a, "claude/work/c1"), you(&b, "claude/work/c1")), (Some("claude/work/p2".into()), Some("claude/work/p2".into())));
        // made at the same moment on both: the computer's id decides, the same way on both
        put_yours(&a, "claude/work/c3", "claude/work/p1").unwrap();
        put_yours(&b, "claude/work/c3", "claude/work/p2").unwrap();
        for c in [&a, &b] { c.db.with(|x| Ok(x.execute_batch("update outbox set ts = 5000 where op = 'link' and key = 'claude/work/c3'; update session_link set at = 5000 where child = 'claude/work/c3';")?)).unwrap(); }
        sync();
        let winner = if a.settings.device_id > b.settings.device_id { "claude/work/p1" } else { "claude/work/p2" };
        assert_eq!((you(&a, "claude/work/c3"), you(&b, "claude/work/c3")), (Some(winner.into()), Some(winner.into())));
    }
}
