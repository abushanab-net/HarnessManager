//! A folder in VS Code with chosen accounts: the Claude Code extension follows `CLAUDE_CONFIG_DIR` and the Codex
//! extension `CODEX_HOME`, and a window that VS Code's `code` command opens keeps that command's environment
//! (`Code.exe` started directly does not pass it on). Each such window also gets a marker of its own, `HRM_VSCODE`,
//! which its extension host carries: the window is open as long as a process has it.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::harness::{self, claude};
use crate::launch::LaunchSpec;
use crate::registry::Kind;
use crate::projects::normalize;
use crate::util::{now_ms, which};
use crate::{procs, Ctx};

const KEPT: &str = "vscode:folders";
const MARKER: &str = "HRM_VSCODE";
/// (tool, its VS Code extension, what the extension is called)
const EXTENSIONS: [(&str, &str, &str); 2] = [("claude", "anthropic.claude-code", "Claude Code"), ("codex", "openai.chatgpt", "Codex")];

/// What is remembered for a folder: its accounts, and when its window was last seen to open with them.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
struct Kept {
    folder: String,
    claude: Option<String>,
    codex: Option<String>,
    opened: Option<i64>,
}

impl Kept {
    fn account(&self, tool: &str) -> Option<&str> { if tool == "claude" { self.claude.as_deref() } else { self.codex.as_deref() } }
}

/// One folder under one name, however it is written.
fn key(folder: &str) -> String {
    let n = normalize(folder);
    if cfg!(windows) { n.to_lowercase() } else { n }
}

fn kept(ctx: &Ctx) -> Result<BTreeMap<String, Kept>> {
    Ok(ctx.db.kv_get(KEPT)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
}

/// Change one folder's entry, from what is saved now: a window takes seconds to open, and another may open meanwhile.
fn change(ctx: &Ctx, folder: &str, f: impl FnOnce(&mut Kept)) -> Result<()> {
    let mut all = kept(ctx)?;
    f(all.entry(key(folder)).or_insert_with(|| Kept { folder: normalize(folder), ..Default::default() }));
    ctx.db.kv_set(KEPT, &serde_json::to_string(&all)?)
}

/// VS Code's own `code` command. The usual places first: other editors put a `code` of theirs on the PATH.
fn code_cmd() -> Option<PathBuf> {
    if let Some(p) = crate::testenv::var("HRM_BIN_CODE") { return Some(PathBuf::from(p)).filter(|p| p.is_file()); }
    let at: Vec<PathBuf> = if cfg!(windows) {
        [("LOCALAPPDATA", r"Programs\Microsoft VS Code\bin\code.cmd"), ("ProgramFiles", r"Microsoft VS Code\bin\code.cmd")]
            .iter().filter_map(|(v, rel)| Some(PathBuf::from(std::env::var_os(v)?).join(rel))).collect()
    } else if cfg!(target_os = "macos") {
        let app = "Applications/Visual Studio Code.app/Contents/Resources/app/bin/code";
        [Some(PathBuf::from("/")), dirs::home_dir()].into_iter().flatten().map(|d| d.join(app)).collect()
    } else { vec![] };
    at.into_iter().find(|p| p.is_file()).or_else(|| which("code"))
}

/// VS Code's data folder, below the tests' home when that is redirected.
fn data_dir(ctx: &Ctx) -> PathBuf {
    let config = dirs::config_dir().filter(|_| dirs::home_dir().as_deref() == Some(ctx.home.as_path()));
    config.unwrap_or_else(|| ctx.home.join(if cfg!(windows) { r"AppData\Roaming" } else if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" })).join("Code")
}

/// Which of the two extensions are installed.
fn extensions(ctx: &Ctx) -> HashSet<&'static str> {
    let list: Value = std::fs::read_to_string(ctx.home.join(".vscode").join("extensions").join("extensions.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let ids: HashSet<String> = list.as_array().into_iter().flatten().filter_map(|e| Some(e["identifier"]["id"].as_str()?.to_lowercase())).collect();
    EXTENSIONS.iter().filter(|(_, id, _)| ids.contains(*id)).map(|(tool, _, _)| *tool).collect()
}

/// The running VS Code, from the pid in its lock file: that pid, and when it started. None: it is not running. A lock
/// older than the process is a leftover whose pid another program was given.
fn running(data: &Path) -> Option<(u32, i64)> {
    let lock = data.join("code.lock");
    let pid = std::fs::read_to_string(&lock).ok()?.trim().parse().ok()?;
    // Windows gives a start time for a process that has ended too, while anything holds a handle to it
    let at = procs::start_ms(pid).filter(|_| procs::alive(pid))?;
    let written = std::fs::metadata(&lock).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    (at <= written + 1000).then_some((pid, at))
}

/// The folders VS Code has had open since it started. It drops a closed one only at its next start, so a folder
/// in this list may be closed by now.
fn listed(data: &Path) -> HashSet<String> {
    let v: Value = std::fs::read_to_string(data.join("User").join("globalStorage").join("storage.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v["backupWorkspaces"]["folders"].as_array().into_iter().flatten().filter_map(|f| Some(key(&uri_path(f["folderUri"].as_str()?)?))).collect()
}

/// The path of a `file://` address, as VS Code writes it: `file:///c%3A/Projects/my%20app`.
fn uri_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let (mut out, mut b) = (vec![], rest.as_bytes());
    while let Some((&c, more)) = b.split_first() {
        let hex = (c == b'%').then(|| more.get(..2)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(hex.unwrap_or(c));
        b = if hex.is_some() { &more[2..] } else { more };
    }
    let p = String::from_utf8(out).ok()?;
    // "/c:/Projects" is a drive; "server/share" a network folder
    Some(if p.as_bytes().get(2) == Some(&b':') { p[1..].to_string() } else if p.starts_with('/') { p } else { format!("//{p}") })
}

/// The markers of the windows that are open now in the VS Code with this pid. Only its own processes count: the `code`
/// command and the short-lived process it starts carry the marker too, also when no window opens.
fn live(main: u32) -> HashSet<String> {
    let pids: Vec<u32> = procs::by_name(&["code", "code helper (plugin)"], None).into_iter().map(|p| p.0).collect();
    if pids.is_empty() { return HashSet::new(); }
    let (marked, parents) = procs::lineage(&pids, MARKER);
    marked.into_iter().filter(|(pid, _)| parents.get(pid) == Some(&main)).map(|(_, m)| m).collect()
}

/// VS Code was restarted since the window opened, and has brought the folder back without its accounts.
fn restarted(k: &Kept, since: Option<i64>, live: &HashSet<String>, listed: &HashSet<String>) -> bool {
    let (Some(opened), Some(since)) = (k.opened, since) else { return false };
    since > opened && !live.contains(&opened.to_string()) && listed.contains(&key(&k.folder))
}

/// What the pages show: whether VS Code and its two extensions are here, and every remembered folder.
pub fn status(ctx: &Ctx) -> Result<Value> {
    let (all, data, ext) = (kept(ctx)?, data_dir(ctx), extensions(ctx));
    // the processes are looked at only when a window was opened from here
    let up = all.values().any(|k| k.opened.is_some()).then(|| running(&data)).flatten();
    let (live, listed) = up.map(|(pid, _)| (live(pid), listed(&data))).unwrap_or_default();
    let folders: Vec<Value> = all.values().map(|k| json!({"folder": k.folder, "claude": k.claude, "codex": k.codex, "restarted": restarted(k, up.map(|u| u.1), &live, &listed)})).collect();
    Ok(json!({"installed": code_cmd().is_some(), "extensions": {"claude": ext.contains("claude"), "codex": ext.contains("codex")}, "folders": folders}))
}

/// The restart notice was dismissed: nothing more is said about those windows until they are opened from here again.
pub fn dismiss(ctx: &Ctx) -> Result<()> {
    let mut all = kept(ctx)?;
    let data = data_dir(ctx);
    let Some((pid, since)) = running(&data) else { return Ok(()) };
    let (live, listed) = (live(pid), listed(&data));
    for k in all.values_mut() { if restarted(k, Some(since), &live, &listed) { k.opened = None; } }
    ctx.db.kv_set(KEPT, &serde_json::to_string(&all)?)
}

/// The accounts, checked: (tool, its folder variable, the folder; None for the main account, which has no variable).
fn chosen(ctx: &Ctx, k: &Kept) -> Result<Vec<(&'static str, Option<String>)>> {
    let (reg, ext) = (ctx.registry()?, extensions(ctx));
    let mut v = vec![];
    for (tool, _, label) in EXTENSIONS {
        let Some(name) = k.account(tool) else { continue };
        let p = reg.get(name)?;
        if p.harness != tool { bail!("'{name}' is not a {label} account"); }
        if p.kind != Kind::Subscription { bail!("'{name}' is not a subscription account: VS Code windows take only those for now"); }
        if !ext.contains(tool) { bail!("the {label} extension is not installed in VS Code"); }
        let h = harness::of(p);
        h.prepare(ctx, p)?;
        v.push((if tool == "claude" { "CLAUDE_CONFIG_DIR" } else { "CODEX_HOME" }, (!p.main).then(|| h.home(ctx, p).display().to_string())));
    }
    if v.is_empty() { bail!("choose a Claude Code or a Codex account"); }
    Ok(v)
}

/// `code` with these arguments and nothing of a session or of another VS Code window around it.
fn spec(program: PathBuf, args: &[&str]) -> LaunchSpec {
    let own = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| ["HRM_", "VSCODE_", "ELECTRON_"].iter().any(|p| k.to_ascii_uppercase().starts_with(p)));
    LaunchSpec {
        screen: false,
        program,
        args: args.iter().map(|a| a.to_string()).collect(),
        env_set: vec![],
        env_unset: claude::CONFLICTING.iter().chain(claude::SESSION_MARKERS).chain(&["CODEX_HOME", "OPENAI_API_KEY"]).map(|s| s.to_string()).chain(own).collect(),
    }
}

fn run(spec: &LaunchSpec) -> Result<()> {
    let mut c = spec.command();
    // no pipes, of ours or of whoever reads our output: VS Code would hold them for as long as it runs
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    let started = crate::service::without_inherited_std(|| crate::launch::spawn_apart(&mut c, 0x0800_0000)); // CREATE_NO_WINDOW
    #[cfg(not(windows))]
    let started = crate::service::without_inherited_std(|| c.spawn());
    let s = started.and_then(|mut p| p.wait()).context("start VS Code")?;
    if !s.success() { bail!("VS Code's code command failed ({s})"); }
    Ok(())
}

fn wait_for(limit: Duration, done: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < limit {
        if done() { return true; }
        std::thread::sleep(Duration::from_millis(400));
    }
    false
}

/// The link its tool's extension opens a session by; None: no extension takes that tool's sessions.
fn session_link(tool: &str, id: &str) -> Option<String> {
    // it goes through `code.cmd`, where & and % are read by the shell
    if !crate::util::safe_name(id) { return None; }
    match tool {
        "claude" => Some(format!("vscode://anthropic.claude-code/open?session={id}")),
        "codex" => Some(format!("vscode://openai.chatgpt/local/{id}")),
        _ => None,
    }
}

/// Open a session of `profile` in its tool's extension, in the window of `folder` (`open`, which says what is
/// answered). The other extension keeps the account remembered for the folder, while that can still be used.
pub fn open_session(ctx: &Ctx, profile: &str, id: &str, folder: &Path, closed: bool) -> Result<Value> {
    let tool = ctx.registry()?.get(profile)?.harness.clone();
    let link = session_link(&tool, id).context("VS Code opens the sessions of Claude Code and Codex only")?;
    let mut k = kept(ctx)?.remove(&key(&std::path::absolute(folder)?.display().to_string())).unwrap_or_default();
    if tool == "claude" { k.claude = None } else { k.codex = None }
    if chosen(ctx, &k).is_err() { k = Kept::default(); }
    if tool == "claude" { k.claude = Some(profile.into()) } else { k.codex = Some(profile.into()) }
    open_with(ctx, folder, k.claude, k.codex, closed, Some(&link))
}

/// Open `folder` in a VS Code window of its own with these accounts, and remember them for it; with neither, the
/// remembered ones. An extension without an account stays on the main account. `closed`: the owner says the folder's
/// window is closed. Answers `{state, folder, claude, codex}`: "opened"; "already_open" (`with`: the accounts of that
/// window when it was opened from here), as an open window cannot change accounts; or "unconfirmed" when no window with
/// the accounts was seen, as when VS Code only showed one that was open.
pub fn open(ctx: &Ctx, folder: &Path, claude: Option<String>, codex: Option<String>, closed: bool) -> Result<Value> { open_with(ctx, folder, claude, codex, closed, None) }

/// `open`, then `link` in that window.
fn open_with(ctx: &Ctx, folder: &Path, claude: Option<String>, codex: Option<String>, closed: bool, link: Option<&str>) -> Result<Value> {
    if !folder.is_dir() { bail!("{} is not a folder on this computer", folder.display()); }
    let folder = normalize(&std::path::absolute(folder)?.display().to_string());
    let was = kept(ctx)?.remove(&key(&folder)).unwrap_or_default();
    let mut k = Kept { folder: folder.clone(), claude, codex, opened: None };
    if k.claude.is_none() && k.codex.is_none() { (k.claude, k.codex) = (was.claude.clone(), was.codex.clone()); }
    let homes = chosen(ctx, &k)?;
    let code = code_cmd();
    let answer = |state: &str, with: Value| json!({"state": state, "folder": folder, "claude": k.claude, "codex": k.codex, "with": with});
    let same = (&was.claude, &was.codex) == (&k.claude, &k.codex);
    let log = crate::testenv::var("HRM_TERMINAL_LOG");

    let data = data_dir(ctx);
    let up = running(&data);
    let seen = |marker: i64| running(&data).is_some_and(|(pid, _)| live(pid).contains(&marker.to_string()));
    let mut marker = now_ms();
    if up.is_some() && !closed {
        let ours = was.opened.filter(|o| seen(*o));
        if let Some(o) = ours.filter(|_| same) { marker = o; } // the same accounts: VS Code shows that window
        else if ours.is_some() || listed(&data).contains(&key(&folder)) {
            return Ok(answer("already_open", if ours.is_some() { json!({"claude": was.claude, "codex": was.codex}) } else { Value::Null }));
        }
    }
    // only once the window is there: a window still open with other accounts keeps being known by those
    let opened = || -> Result<Value> {
        change(ctx, &folder, |e| (e.claude, e.codex, e.opened) = (k.claude.clone(), k.codex.clone(), Some(marker)))?;
        Ok(answer("opened", Value::Null))
    };

    let mut window = spec(code.clone().unwrap_or_default(), &[if up.is_none() { "-r" } else { "-n" }, &folder]);
    window.env_set = homes.into_iter().filter_map(|(var, home)| Some((var.to_string(), home?))).collect();
    window.env_set.push((MARKER.into(), marker.to_string()));
    if let Some(log) = log {
        use std::io::Write;
        let env: BTreeMap<_, _> = window.env_set.iter().filter(|(n, _)| n != MARKER).cloned().collect();
        writeln!(std::fs::OpenOptions::new().create(true).append(true).open(log)?, "{}", json!({"vscode": folder, "env": env, "plain_first": up.is_none(), "link": link}))?;
        return opened();
    }
    let code = code.context("VS Code is not installed, or its code command was not found")?;
    if up.is_none() {
        // every window opened later inherits the environment VS Code itself started with: start it without accounts. That
        // start opens one empty window (also when unsaved work waits from last time), and `-r` puts the folder in it
        run(&spec(code.clone(), &["-n"]))?;
        if !wait_for(Duration::from_secs(30), || running(&data).is_some()) { bail!("VS Code did not start"); }
    }
    run(&window)?;
    if !wait_for(Duration::from_secs(20), || seen(marker)) { return Ok(answer("unconfirmed", Value::Null)); }
    let r = opened()?;
    // VS Code gives a link to the window used last: the one that has just come up
    if let Some(link) = link { run(&spec(code, &["--open-url", link]))?; }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_opens_by_its_tools_link() {
        assert_eq!(session_link("claude", "0b1c-2").as_deref(), Some("vscode://anthropic.claude-code/open?session=0b1c-2"));
        assert_eq!(session_link("codex", "01a2-7f").as_deref(), Some("vscode://openai.chatgpt/local/01a2-7f"));
        assert_eq!(session_link("pi", "x"), None);
        assert_eq!(session_link("claude", "x&calc"), None, "an id never reaches the shell as a command");
    }

    #[test]
    fn vs_codes_folder_addresses_become_paths() {
        assert_eq!(uri_path("file:///c%3A/Projects/my%20app").as_deref(), Some("c:/Projects/my app"));
        assert_eq!(uri_path("file:///home/alex/caf%C3%A9").as_deref(), Some("/home/alex/café"));
        assert_eq!(uri_path("file://server/share/x").as_deref(), Some("//server/share/x"));
        assert_eq!(uri_path("file:///odd%2").as_deref(), Some("/odd%2"));
        assert_eq!(uri_path("vscode-remote://wsl%2Bubuntu/home/alex"), None, "a folder of another system is not here");
    }

    #[test]
    fn the_notice_is_for_a_window_that_came_back_after_a_restart() {
        let k = Kept { folder: "/p/web".into(), opened: Some(100), ..Default::default() };
        let (none, here, mark) = (HashSet::new(), HashSet::from([key("/p/web")]), HashSet::from(["100".to_string()]));
        assert!(restarted(&k, Some(200), &none, &here));
        assert!(!restarted(&k, Some(50), &none, &here), "the same VS Code: the window was only closed");
        assert!(!restarted(&k, Some(200), &none, &none), "it did not come back");
        assert!(!restarted(&k, Some(200), &mark, &here), "the window with the accounts is open");
        assert!(!restarted(&k, None, &none, &here), "VS Code is not running");
        assert!(!restarted(&Kept { opened: None, ..k }, Some(200), &none, &here), "dismissed, or never opened from here");
    }

    #[test]
    fn a_lock_left_behind_does_not_count_as_running() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(running(t.path()), None);
        let lock = t.path().join("code.lock");
        std::fs::write(&lock, std::process::id().to_string()).unwrap();
        assert!(running(t.path()).is_some());
        // ended, with a handle still held (the child, until it is dropped)
        let mut child = std::process::Command::new(if cfg!(windows) { "whoami" } else { "true" }).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::fs::write(&lock, child.id().to_string()).unwrap();
        child.wait().unwrap();
        assert_eq!(running(t.path()), None, "VS Code has just been closed");
        std::fs::write(&lock, std::process::id().to_string()).unwrap();
        std::fs::File::options().write(true).open(&lock).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        assert_eq!(running(t.path()), None, "the pid was given to a program that started after the lock was written");
    }

    #[test]
    fn a_folder_remembers_its_accounts_and_wrong_ones_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let dir = t.path().join("web");
        std::fs::create_dir_all(&dir).unwrap();
        let err = |claude: Option<&str>, codex: Option<&str>| open(&ctx, &dir, claude.map(String::from), codex.map(String::from), false).unwrap_err().to_string();
        assert_eq!(err(None, None), "choose a Claude Code or a Codex account");
        assert!(open(&ctx, &t.path().join("gone"), None, None, false).unwrap_err().to_string().ends_with("is not a folder on this computer"));
        change(&ctx, &dir.display().to_string(), |k| k.claude = Some("work".into())).unwrap();
        change(&ctx, &format!("{}/", dir.display()), |k| k.codex = Some("team".into())).unwrap();
        let s = status(&ctx).unwrap();
        assert_eq!(s["folders"].as_array().unwrap().len(), 1, "one folder, however it is written");
        assert_eq!((&s["folders"][0]["claude"], &s["folders"][0]["codex"]), (&json!("work"), &json!("team")));
        assert_eq!(s["extensions"], json!({"claude": false, "codex": false}));
    }
}
