//! Grouping sessions by project across tools and accounts: a session's folder is normalized, mapped to
//! its git repository root, and keyed by the repository's remote URL when there is one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};

use crate::registry::{ProjectAlias, Registry};
use crate::Ctx;

#[derive(Debug, Clone, Serialize)]
pub struct ProjectInfo {
    pub key: String,
    pub name: String,
    pub root: String,
    pub remote: Option<String>,
    /// The folder is gone, and this is the repository it was in while it was there.
    #[serde(skip)]
    pub remembered: bool,
}

pub fn normalize(path: &str) -> String {
    let mut s = path.trim().to_string();
    if cfg!(windows) {
        s = s.replace('/', "\\");
        // "/c/Users" (Git Bash style) and "C:/" forms
        if s.len() > 2 && s.starts_with('\\') && s.as_bytes()[2] == b'\\' && s.as_bytes()[1].is_ascii_alphabetic() {
            s = format!("{}:{}", s[1..2].to_ascii_uppercase(), &s[2..]);
        }
        if s.len() >= 2 && s.as_bytes()[1] == b':' {
            s = format!("{}{}", s[..1].to_ascii_uppercase(), &s[1..]);
        }
    }
    while s.len() > 3 && (s.ends_with('\\') || s.ends_with('/')) {
        s.pop();
    }
    s
}

fn git_dir(root: &Path) -> Option<PathBuf> {
    let g = root.join(".git");
    if g.is_dir() {
        return Some(g);
    }
    // worktrees and submodules: ".git" is a file pointing at the real folder
    let text = std::fs::read_to_string(&g).ok()?;
    let p = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
    let p = if p.is_absolute() { p } else { root.join(p) };
    let common = std::fs::read_to_string(p.join("commondir")).ok().map(|c| p.join(c.trim()));
    Some(common.unwrap_or(p))
}

pub fn git_root(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(d) = cur {
        if d.join(".git").exists() {
            return Some(d.to_path_buf());
        }
        cur = d.parent();
    }
    None
}

/// `git@github.com:owner/repo.git` and `https://user@github.com/owner/repo` both become `github.com/owner/repo`.
pub fn normalize_remote(url: &str) -> String {
    let mut s = url.trim().to_string();
    for p in ["https://", "http://", "ssh://", "git://"] {
        if let Some(r) = s.strip_prefix(p) { s = r.to_string(); }
    }
    let host_end = s.find('/').unwrap_or(s.len());
    if let Some(i) = s[..host_end].find('@') { s = s[i + 1..].to_string(); }
    if !url.contains("://") {
        s = s.replacen(':', "/", 1);
    } else if let Some((host, rest)) = s.split_once('/') {
        // ssh://git@host:7999/o/r and git@host:o/r are the same repository
        if let Some((h, port)) = host.split_once(':') { if port.chars().all(|c| c.is_ascii_digit()) { s = format!("{h}/{rest}"); } }
    }
    s.trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase()
}

pub fn origin_url(root: &Path) -> Option<String> {
    let cfg = std::fs::read_to_string(git_dir(root)?.join("config")).ok()?;
    let mut in_origin = false;
    let mut first_remote = None;
    let mut in_remote = false;
    for line in cfg.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_origin = t == "[remote \"origin\"]";
            in_remote = t.starts_with("[remote ");
            continue;
        }
        if !in_remote { continue; }
        if let Some(v) = t.strip_prefix("url").map(|r| r.trim_start()).and_then(|r| r.strip_prefix('=')) {
            let v = normalize_remote(v);
            if in_origin { return Some(v); }
            first_remote.get_or_insert(v);
        }
    }
    first_remote
}

/// The repository of a folder (its git root and origin), remembered for five minutes: the index refresh and the
/// pages resolve the same few hundred folders, and each lookup is a handful of metadata calls on Windows.
/// The last value says the folder is there.
fn repo_of(norm: &str) -> (PathBuf, Option<String>, bool) {
    type Memo = HashMap<String, (i64, PathBuf, Option<String>, bool)>;
    static MEMO: std::sync::Mutex<Option<Memo>> = std::sync::Mutex::new(None);
    let now = crate::util::now_ms();
    if let Some((at, r, o, there)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).get(norm) {
        if now - at < 300_000 { return (r.clone(), o.clone(), *there); }
    }
    let path = PathBuf::from(norm);
    // an empty path would resolve against our own working directory and pick up its repository
    let there = !norm.is_empty() && path.exists();
    let root = if !there { path.clone() } else { git_root(&path).unwrap_or_else(|| path.clone()) };
    let remote = if norm.is_empty() { None } else { origin_url(&root) };
    MEMO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(norm.to_string(), (now, root.clone(), remote.clone(), there));
    (root, remote, there)
}

/// The project a key stands for once the merges are followed. Two computers can merge two projects into each other
/// before they sync: the keys of such a ring all stand for its first one, so every computer files them alike.
pub fn merged(aliases: &[ProjectAlias], key: &str) -> String {
    let mut path = vec![key.to_string()];
    while let Some(next) = aliases.iter().find(|a| a.key == path[path.len() - 1]).and_then(|a| a.merge_into.clone()) {
        if let Some(i) = path.iter().position(|k| *k == next) { return path[i..].iter().min().cloned().unwrap_or(next); }
        path.push(next);
    }
    path.pop().unwrap_or_default()
}

/// The merges of this computer for the others, in its device record: `[{key, into, at}]`, `into` null for one taken off.
pub fn merges(reg: &Registry) -> Value {
    reg.projects.iter().filter(|a| a.merge_into.is_some() || a.merged_at > 0).map(|a| json!({"key": a.key, "into": a.merge_into, "at": a.merged_at})).collect()
}

/// Most merges taken from one record: more than an owner makes, few enough to follow at every refresh.
const MERGES_MAX: usize = 2000;

/// What proves, under the ring key, that the merges of a device record were written by one of the owner's computers:
/// the record itself is signed only by the key it carries, which a hub could make up. The same merges give the same
/// proof, so a record with nothing new is not sent again. Null without a ring key.
pub fn merges_proof(ctx: &Ctx, id: &str, pubkey: &str, merges: &Value) -> Value {
    use hmac::{Hmac, Mac};
    let Ok(key) = crate::sync::hub::ring_key(ctx) else { return Value::Null };
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).expect("any key length");
    mac.update(json!(["hrm-merges", id, pubkey, merges]).to_string().as_bytes());
    json!(hex::encode(mac.finalize().into_bytes()))
}

/// Whether the merges of `dev`, a record its own key signed, may change this computer's: proven under the ring key,
/// or from a computer paired directly, whose key was learned then. A computer without a ring key uses no hub.
pub fn merges_trusted(ctx: &Ctx, id: &str, dev: &Value) -> bool {
    use hmac::{Hmac, Mac};
    let Ok(key) = crate::sync::hub::ring_key(ctx) else { return true };
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).expect("any key length");
    mac.update(json!(["hrm-merges", id, dev["pubkey"], dev["merges"]]).to_string().as_bytes());
    if dev["merges_proof"].as_str().and_then(|p| hex::decode(p).ok()).is_some_and(|p| mac.verify_slice(&p).is_ok()) { return true; }
    ctx.db.with(|c| Ok(c.prepare("select 1 from peers where device_id = ? and coalesce(cert_pem, '') <> ''")?.exists([id])?)).unwrap_or(false)
}

/// The folder each project is opened in here. A folder that is the project's own repository comes before one merged
/// into it (a parent folder of the clone, say), whatever their order.
pub fn roots_by_key(infos: impl IntoIterator<Item = ProjectInfo>) -> HashMap<String, String> {
    let (own, merged): (Vec<_>, Vec<_>) = infos.into_iter().partition(|i| i.remote.as_ref() == Some(&i.key));
    let mut roots = HashMap::new();
    for i in own.into_iter().chain(merged) { roots.entry(i.key).or_insert(i.root); }
    roots
}

/// Another computer's merges into this one's list, the later change of each key; the sessions are filed again when
/// one was news. They travel in the device record and not in the journal: a version that does not know them passes
/// over a field, and would stop at a kind of journal entry.
pub fn take_merges(ctx: &Ctx, theirs: &Value) -> Result<bool> {
    let ok = |k: &str| !k.is_empty() && k.len() <= 1024 && !k.contains(char::is_control);
    let theirs: Vec<(&str, Option<&str>, i64)> = theirs.as_array().into_iter().flatten()
        .filter_map(|m| Some((m["key"].as_str()?, m["into"].as_str(), m["at"].as_i64()?)))
        // a time far ahead would hold against every later change here
        .filter(|(k, into, at)| ok(k) && into.is_none_or(|i| ok(i) && i != *k) && *at <= crate::util::now_ms() + 86_400_000).take(MERGES_MAX).collect();
    let news = |reg: &Registry| theirs.iter().filter(|(k, into, at)| {
        let mine = reg.projects.iter().find(|a| a.key == *k).map(|a| (a.merged_at, a.merge_into.as_deref())).unwrap_or((0, None));
        (*at, *into) > mine
    }).copied().collect::<Vec<_>>();
    // most records bring nothing: no lock for those
    if theirs.is_empty() || news(&ctx.registry()?).is_empty() { return Ok(false); }
    {
        let _lock = ctx.lock_registry();
        let mut reg = ctx.registry()?;
        for (key, into, at) in news(&reg) {
            let i = reg.projects.iter().position(|a| a.key == key).unwrap_or_else(|| { reg.projects.push(ProjectAlias { key: key.into(), name: None, merge_into: None, merged_at: 0 }); reg.projects.len() - 1 });
            reg.projects[i].merge_into = into.map(String::from);
            reg.projects[i].merged_at = at;
        }
        ctx.save_registry(&reg)?;
    }
    crate::index::refresh(ctx, crate::index::Scope::All)?;
    Ok(true)
}

/// A folder as `folder_repo` keys it.
fn folder_key(norm: &str) -> String { if cfg!(windows) { norm.to_lowercase() } else { norm.to_string() } }

/// The repository each folder was last seen in, by folder.
fn remembered(ctx: &Ctx, aliases: &[ProjectAlias]) -> Result<HashMap<String, (String, String)>> {
    if ctx.db.kv_get("migrated:folder_repo")?.is_none() {
        // folders deleted before this table was kept: the journal's own row of a session still has the project it had
        // when it was last active. A project others are merged into is not taken: the folder may be one of those
        ctx.db.with(|c| {
            let rows: Vec<(String, String)> = c.prepare("select cwd, project_key from sessions where device = ? and instr(key, '|') = 0 and cwd <> ''")?
                .query_map([&ctx.db.device], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let tx = c.transaction()?;
            for (cwd, key) in rows {
                if !key.contains('/') || key.starts_with('/') || key.contains('\\') || aliases.iter().any(|a| a.merge_into.as_deref() == Some(&key)) { continue; }
                let norm = normalize(&cwd);
                tx.execute("insert or ignore into folder_repo values(?,?,?)", params![folder_key(&norm), norm, key])?;
            }
            tx.execute("insert or replace into kv values('migrated:folder_repo', '1')", [])?;
            tx.commit()?;
            Ok(())
        })?;
    }
    ctx.db.read(|c| Ok(c.prepare("select folder, root, remote from folder_repo")?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?))
}

pub struct Resolver<'a> {
    cache: HashMap<String, ProjectInfo>,
    aliases: &'a [ProjectAlias],
    /// `folder_repo`, and what this resolver saw that it does not say yet.
    known: HashMap<String, (String, String)>,
    seen: Vec<(String, String, String)>,
}

impl<'a> Resolver<'a> {
    /// By the merges and the names alone, with no memory of folders that are gone.
    pub fn new(aliases: &'a [ProjectAlias]) -> Self { Resolver { cache: HashMap::new(), aliases, known: HashMap::new(), seen: vec![] } }

    /// `new`, with the repositories of folders that are gone since (a worktree removed after its work).
    pub fn of(ctx: &Ctx, aliases: &'a [ProjectAlias]) -> Self {
        let known = remembered(ctx, aliases).unwrap_or_else(|e| { crate::log::warn(&format!("projects: the folders' repositories: {e:#}")); HashMap::new() });
        Resolver { known, ..Resolver::new(aliases) }
    }

    /// The repositories seen since, kept for when their folders are gone.
    pub fn remember(&mut self, ctx: &Ctx) -> Result<()> {
        if self.seen.is_empty() { return Ok(()); }
        ctx.db.with(|c| {
            let tx = c.transaction()?;
            for (folder, root, remote) in &self.seen { tx.execute("insert or replace into folder_repo values(?,?,?)", params![folder, root, remote])?; }
            tx.commit()?;
            Ok(())
        })?;
        self.seen.clear();
        Ok(())
    }

    pub fn resolve(&mut self, cwd: &str) -> ProjectInfo {
        let norm = normalize(cwd);
        if let Some(p) = self.cache.get(&norm) {
            return p.clone();
        }
        let (root, mut remote, there) = repo_of(&norm);
        let mut root_s = normalize(&root.display().to_string());
        let mut remembered = false;
        if let Some(r) = remote.as_ref().filter(|_| there) {
            let (folder, now) = (folder_key(&norm), (root_s.clone(), r.clone()));
            if self.known.get(&folder) != Some(&now) { self.seen.push((folder.clone(), now.0.clone(), now.1.clone())); self.known.insert(folder, now); }
        } else if !there && !norm.is_empty() {
            // the folder itself, or the nearest one above it that is known
            if let Some((r, o)) = Path::new(&norm).ancestors().find_map(|p| self.known.get(&folder_key(&p.display().to_string()))) {
                (root_s, remote, remembered) = (r.clone(), Some(o.clone()), true);
            }
        }
        let mut key = remote.clone().unwrap_or_else(|| if cfg!(windows) { root_s.to_lowercase() } else { root_s.clone() });
        let mut name = Path::new(&root_s).file_name().and_then(|n| n.to_str()).map(String::from).unwrap_or_else(|| root_s.clone());
        if norm.is_empty() {
            key = "(no folder)".into();
            name = "No folder".into();
        }
        // manual merges and names from the synced registry
        key = merged(self.aliases, &key);
        if let Some(n) = self.aliases.iter().find(|a| a.key == key).and_then(|a| a.name.clone()) {
            name = n;
        }
        let info = ProjectInfo { key, name, root: root_s, remote, remembered };
        self.cache.insert(norm, info.clone());
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_is_the_root_of_its_project_before_a_parent_folder_merged_into_it() {
        let i = |root: &str, remote: Option<&str>| ProjectInfo { key: "github.com/o/r".into(), name: "r".into(), root: root.into(), remote: remote.map(String::from), remembered: false };
        assert_eq!(roots_by_key([i("D:\\Projects", None), i("D:\\Projects\\r", Some("github.com/o/r"))])["github.com/o/r"], "D:\\Projects\\r");
        assert_eq!(roots_by_key([i("D:\\Projects", None)])["github.com/o/r"], "D:\\Projects", "the merged folder while there is no clone");
    }

    #[test]
    fn a_submodule_url_is_not_the_remote() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".git").join("config"), "[core]\n\tbare = false\n[submodule \"lib\"]\n\turl = https://github.com/other/lib.git\n").unwrap();
        assert_eq!(origin_url(d.path()), None);
        std::fs::write(d.path().join(".git").join("config"), "[submodule \"lib\"]\n\turl = https://github.com/other/lib\n[remote \"up\"]\n\turl = git@github.com:me/app.git\n").unwrap();
        assert_eq!(origin_url(d.path()).as_deref(), Some("github.com/me/app"));
    }

    #[test]
    fn no_folder_has_no_repository() {
        // run from inside this repository: an empty cwd must not pick it up
        let p = super::Resolver::new(&[]).resolve("");
        assert_eq!((p.key.as_str(), p.name.as_str(), p.remote), ("(no folder)", "No folder", None));
    }

    #[test]
    fn ports_and_at_signs_in_paths_do_not_split_a_repository() {
        assert_eq!(normalize_remote("ssh://git@host.example:7999/team/app.git"), normalize_remote("git@host.example:team/app.git"));
        assert_eq!(normalize_remote("https://host.example/team/a@b"), "host.example/team/a@b");
    }

    #[test]
    fn remotes_normalize_to_one_key() {
        assert_eq!(normalize_remote("git@github.com:Example/platform-gitops.git"), "github.com/example/platform-gitops");
        assert_eq!(normalize_remote("https://user@github.com/example/platform-gitops"), "github.com/example/platform-gitops");
        assert_eq!(normalize_remote("https://github.com/example/platform-gitops.git/"), "github.com/example/platform-gitops");
    }

    #[test]
    fn subfolders_group_under_the_repository() {
        let t = tempfile::tempdir().unwrap();
        let repo = t.path().join("platform-gitops");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git").join("config"), "[remote \"origin\"]\n\turl = git@github.com:example/platform-gitops.git\n").unwrap();
        std::fs::create_dir_all(repo.join("apps")).unwrap();
        let mut r = Resolver::new(&[]);
        let a = r.resolve(&repo.display().to_string());
        let b = r.resolve(&repo.join("apps").display().to_string());
        assert_eq!(a.key, b.key);
        assert_eq!(a.key, "github.com/example/platform-gitops");
        assert_eq!(b.name, "platform-gitops");
    }

    #[test]
    fn a_ring_of_merges_is_one_project_from_every_side() {
        let a = |key: &str, into: &str| ProjectAlias { key: key.into(), name: None, merge_into: Some(into.into()), merged_at: 0 };
        let ring = [a("z", "x"), a("x", "y"), a("y", "x")];
        assert_eq!(["x", "y", "z", "other"].map(|k| merged(&ring, k)), ["x", "x", "x", "other"]);
    }

    #[test]
    fn a_folder_that_is_gone_keeps_the_repository_it_was_in() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let tree = t.path().join("wt-1");
        std::fs::create_dir_all(tree.join(".git")).unwrap();
        std::fs::create_dir_all(tree.join("src")).unwrap();
        std::fs::write(tree.join(".git").join("config"), "[remote \"origin\"]\n\turl = git@github.com:o/r.git\n").unwrap();
        let s = |p: &Path| p.display().to_string();
        let mut r = Resolver::of(&ctx, &[]);
        assert!(!r.resolve(&s(&tree)).remembered);
        r.remember(&ctx).unwrap();
        std::fs::remove_dir_all(&tree).unwrap();
        // what the process remembers of the disk for five minutes goes by path: the folder below was not asked for yet
        let mut r = Resolver::of(&ctx, &[]);
        let p = r.resolve(&s(&tree.join("src")));
        assert_eq!((p.key.as_str(), p.name.as_str(), p.remembered), ("github.com/o/r", "wt-1", true));
        assert!(!r.resolve(&s(&t.path().join("never"))).remembered);
        // a folder that is there and in no repository is what the disk says
        std::fs::create_dir_all(tree.join("again")).unwrap();
        assert!(!r.resolve(&s(&tree.join("again"))).remembered);
    }

    #[test]
    fn folders_deleted_before_they_were_remembered_are_learned_from_the_journals_rows() {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        let gone = |n: &str| t.path().join(n).display().to_string();
        for (id, dir, key) in [("a", "wt-a", "github.com/o/r"), ("b", "wt-b", "github.com/o/target"), ("c", "wt-c", "d:\\wt-c")] {
            let m = crate::model::SessionMeta { harness: "claude".into(), profile: "p".into(), id: id.into(), cwd: gone(dir), last_active_at: 1, project_key: key.into(), ..Default::default() };
            ctx.db.with(|c| Ok(crate::db::upsert_session(c, &crate::db::session_key(&m), &m, &ctx.db.device)?)).unwrap();
        }
        // wt-b's row may carry the project it was merged into, not its own repository
        let aliases = [ProjectAlias { key: "k".into(), name: None, merge_into: Some("github.com/o/target".into()), merged_at: 0 }];
        let mut r = Resolver::of(&ctx, &aliases);
        assert_eq!(["wt-a", "wt-b", "wt-c"].map(|d| r.resolve(&gone(d)).remote), [Some("github.com/o/r".to_string()), None, None]);
    }

    #[test]
    fn aliases_merge_and_rename() {
        let aliases = vec![
            ProjectAlias { key: "c:\\old".into(), name: None, merge_into: Some("c:\\new".into()), merged_at: 0 },
            ProjectAlias { key: "c:\\new".into(), name: Some("New name".into()), merge_into: None, merged_at: 0 },
        ];
        let mut r = Resolver::new(&aliases);
        let p = r.resolve("C:\\old");
        if cfg!(windows) {
            assert_eq!(p.key, "c:\\new");
            assert_eq!(p.name, "New name");
        }
    }
}
