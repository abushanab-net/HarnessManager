use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::secrets;
use crate::util::{now_ms, valid_name};

/// How a profile pays for its harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Vendor login (Claude, ChatGPT, Google). Never routed, aggregated or failed over.
    Subscription,
    /// An API key kept in the OS credential store, sent straight to the vendor.
    ApiKey,
    /// Sent through the local router to a route of providers.
    Routed,
}

/// One account of one harness. Its home folder is derived, so the registry can sync between computers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// The id: its folder, saved key and command line use it, so it never changes.
    pub name: String,
    /// The name shown in the app, editable; the id when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub harness: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The harness's own default home (`~/.claude`, `~/.codex`, ...) instead of a profile folder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
    /// Base URL for an API-key profile that talks to a compatible endpoint instead of the vendor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Model to start with, for API-key and routed profiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Route id for routed profiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// Routed profiles: the most the router spends for it in a day (at API list prices), in US dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_cap_usd: Option<f64>,
    /// The line the tool names itself with ("You are Claude Code, ...") as the router sends it on: unset keeps
    /// it, empty removes it, a text replaces it. Set or empty, the tool's own ids (billing line, device and
    /// session ids) are removed too. API-key and routed accounts only: a subscription login never passes the router.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro: Option<String>,
    /// Claude subscription accounts: start Claude Code with `--remote-control`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remote_control: bool,
    /// Claude subscription accounts: start Claude Code with `--chrome` (Claude in Chrome).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chrome: bool,
    #[serde(default)]
    pub created_at: i64,
}

/// The route id of an API-key account that goes through the router by itself: its own endpoint and key.
/// Not a valid route name, so no route of the user's can have it.
pub const OWN_ROUTE: &str = "~";

impl Profile {
    /// An API-key account whose requests pass the router: one with an endpoint of its own, or with an intro
    /// to change. A plain vendor key goes straight to the vendor, as it always has.
    pub fn own_route(&self) -> bool { self.kind == Kind::ApiKey && (self.base_url.is_some() || self.intro.is_some()) }

    /// The provider an own-route account stands for. Its id starts with `~`, which no provider id can.
    pub fn own_provider(&self) -> Provider {
        // Grok speaks both: an endpoint of its own that ends in /v1 is an OpenAI-compatible one, as xAI's is
        let own_v1 = self.base_url.as_ref().is_none_or(|u| u.trim_end_matches('/').ends_with("/v1"));
        let (format, vendor) = match self.harness.as_str() {
            "codex" => ("openai", "https://api.openai.com/v1"),
            "grok" if own_v1 => ("openai", "https://api.x.ai/v1"),
            _ => ("anthropic", "https://api.anthropic.com"),
        };
        Provider {
            id: format!("{OWN_ROUTE}{}", self.name), name: self.label.clone().unwrap_or_else(|| self.name.clone()), format: format.into(),
            // an endpoint of its own knows its own models only: every request gets the account's model
            models: self.base_url.as_ref().and(self.model.clone()).into_iter().collect(),
            base_url: self.base_url.clone().unwrap_or_else(|| vendor.into()),
            no_key: false,
        }
    }
}

/// An upstream endpoint for routing: base URL, wire format and the models it serves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub base_url: String,
    /// "anthropic" (Messages API) or "openai" (Chat Completions).
    pub format: String,
    #[serde(default)]
    pub models: Vec<String>,
    /// A server that takes requests without a key (one of the user's own). Off, a missing key is said to be missing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_key: bool,
}

/// Endpoints whose shape is known, offered ready to add (the key is still the user's). DeepSeek, from
/// api-docs.deepseek.com (Nov 2026): Chat Completions at the root, the Anthropic Messages API under
/// `/anthropic` (for Claude Code routes), the same two models and `DEEPSEEK_API_KEY` on both.
pub fn provider_presets() -> Vec<Provider> {
    let models = || vec!["deepseek-flash".to_string(), "deepseek-v4-pro".to_string()];
    vec![
        Provider { id: "deepseek".into(), name: "DeepSeek".into(), base_url: "https://api.deepseek.com".into(), format: "openai".into(), models: models(), no_key: false },
        Provider { id: "deepseek-anthropic".into(), name: "DeepSeek (Anthropic format)".into(), base_url: "https://api.deepseek.com/anthropic".into(), format: "anthropic".into(), models: models(), no_key: false },
    ]
}

#[cfg(test)]
mod preset_tests {
    #[test]
    fn deepseek_presets_cover_both_wire_formats_with_the_same_models() {
        let p = super::provider_presets();
        let ds = p.iter().find(|x| x.id == "deepseek").unwrap();
        let an = p.iter().find(|x| x.id == "deepseek-anthropic").unwrap();
        assert_eq!((ds.format.as_str(), ds.base_url.as_str()), ("openai", "https://api.deepseek.com"));
        assert_eq!((an.format.as_str(), an.base_url.as_str()), ("anthropic", "https://api.deepseek.com/anthropic"));
        assert_eq!(ds.models, an.models);
        assert_eq!(ds.models, vec!["deepseek-flash", "deepseek-v4-pro"]);
        for m in &ds.models { assert!(crate::pricing::find(&crate::pricing::parse_catalog(&serde_json::json!({})), m).is_some(), "{m} has a price"); }
    }
}

/// A route: providers tried in order (failover), or merged into one model list (aggregate).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    /// "failover" or "aggregate".
    pub mode: String,
    pub providers: Vec<String>,
    /// Aggregate mode: requests without a provider prefix go here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_provider: Option<String>,
    /// Made by Add account for the one account it names its providers for: not listed as a route, gone with the account.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpServer {
    pub name: String,
    /// "stdio", "http" or "sse".
    pub transport: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub env: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub headers: std::collections::BTreeMap<String, String>,
    /// For people only; never written into a tool's config.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
}

impl McpServer {
    /// Each env and header value with the credential it is kept in.
    fn values(&mut self) -> impl Iterator<Item = (String, &mut String)> {
        let McpServer { name, env, headers, .. } = self;
        let name: &str = name;
        env.iter_mut().map(move |(k, v)| (secrets::mcp_target(name, "env", k), v))
            .chain(headers.iter_mut().map(move |(k, v)| (secrets::mcp_target(name, "header", k), v)))
    }

    /// An empty value is one not set on this computer (the list may be shared with another): it takes the one `from` has.
    pub fn fill_unset(&mut self, from: &McpServer) {
        for (map, src) in [(&mut self.env, &from.env), (&mut self.headers, &from.headers)] {
            for (k, v) in map.iter_mut().filter(|(_, v)| v.is_empty()) { if let Some(x) = src.get(k) { v.clone_from(x); } }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    /// Where it came from: a GitHub URL, a local folder, or "imported".
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillRepo {
    pub owner: String,
    pub name: String,
    /// A branch, or "HEAD" for the repository's default branch.
    #[serde(default = "head")]
    pub branch: String,
}
fn head() -> String { "HEAD".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub harness: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub enabled: bool,
}

/// Which harnesses (or single profiles) an MCP server or skill is enabled for. Rows, not columns,
/// so adding a harness needs no migration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Target {
    /// "mcp" or "skill".
    pub kind: String,
    pub item: String,
    pub harness: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// A manual name or merge for a project, keyed by the project key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectAlias {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Merge this project into another key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_into: Option<String>,
    /// When `merge_into` last changed, taken off included: the owner's computers share their merges, and the later
    /// change holds (`projects::take_merges`). 0: from before merges were shared.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub merged_at: i64,
}
fn is_zero(n: &i64) -> bool { *n == 0 }

/// Account sync, per account: whether this computer offers it to the owner's other computers, and the computer it
/// was brought from. Kept beside the accounts, not in them: it never travels, and a list without it shares nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Sharing {
    /// Offered to the other computers (`sync::accounts`). Off until the owner picks it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// The computer (device id) it was brought from, and that computer's name then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
}

/// The file's format. 2: an MCP env or header value may be `null` (see `Registry::file_text`).
const VERSION: u32 = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub providers: Vec<Provider>,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub mcp: Vec<McpServer>,
    #[serde(default)]
    pub skills: Vec<Skill>,
    #[serde(default)]
    pub prompts: Vec<Prompt>,
    /// GitHub repositories the Discover tab lists skills from; empty means the defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_repos: Vec<SkillRepo>,
    #[serde(default)]
    pub targets: Vec<Target>,
    #[serde(default)]
    pub projects: Vec<ProjectAlias>,
    /// Account sync: each account's `Sharing`, by account name. An account not in it is not shared.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sharing: std::collections::BTreeMap<String, Sharing>,
    /// The owner has answered "which accounts to share" once (`sync::accounts::choose`); until then the window asks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub share_chosen: bool,
    /// Account sync's library: the MCP servers, prompts and skills this computer offers to the others, as
    /// `mcp:<name>`, `prompt:<id>` and `skill:<name>`. Off until the owner picks one; never travels itself.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub library_shared: std::collections::BTreeSet<String>,
}

impl Registry {
    /// The list with each MCP env and header value: one the file does not hold (`null`) comes from the credential
    /// store, or is empty when this computer has none. One in the file (an older version wrote it, or the store
    /// refused it) is used as it is.
    pub fn load(path: &Path) -> Result<Registry> { Self::read(path, |t| secrets::get_key(t).unwrap_or_default()) }

    /// The list for a reader that needs no MCP value: none is looked up in the credential store, each is empty. Never saved.
    pub fn load_bare(path: &Path) -> Result<Registry> { Self::read(path, |_| String::new()) }

    /// The list from its file's text, as a backup carries it: a value the file does not hold is empty.
    pub fn from_text(text: &str) -> serde_json::Result<Registry> { Self::parse(text, |_| String::new()) }

    /// `fill` gives each `null` env or header value, by the name of its credential.
    fn parse(text: &str, fill: impl Fn(&str) -> String) -> serde_json::Result<Registry> {
        let mut v: serde_json::Value = serde_json::from_str(text)?;
        for s in v.get_mut("mcp").and_then(|m| m.as_array_mut()).into_iter().flatten() {
            let name = s["name"].as_str().unwrap_or_default().to_string();
            for (kind, field) in [("env", "env"), ("header", "headers")] {
                for (k, x) in s.get_mut(field).and_then(|m| m.as_object_mut()).into_iter().flatten().filter(|(_, x)| x.is_null()) {
                    *x = fill(&secrets::mcp_target(&name, kind, k)).into();
                }
            }
        }
        serde_json::from_value(v)
    }

    /// The list as its file's text. An empty env or header value is written as `null`: not in this file (it is in the
    /// credential store, or not set on this computer). A version before 1.9.15 refuses such a file, where it would
    /// read "" as the value and write that over the one its tools have.
    pub fn file_text(&self) -> Result<String> {
        let mut v = serde_json::to_value(self)?;
        v["version"] = VERSION.into();
        for s in v.get_mut("mcp").and_then(|m| m.as_array_mut()).into_iter().flatten() {
            for field in ["env", "headers"] {
                for x in s.get_mut(field).and_then(|m| m.as_object_mut()).into_iter().flat_map(|m| m.values_mut()).filter(|x| *x == "") { *x = serde_json::Value::Null; }
            }
        }
        Ok(serde_json::to_string_pretty(&v)?)
    }

    fn read(path: &Path, fill: impl Fn(&str) -> String) -> Result<Registry> {
        // a file that exists but cannot be read is an error: treating it as empty would save an empty list over it
        let s = crate::util::read_or_empty(path)?;
        if s.trim().is_empty() { return Ok(Registry { version: VERSION, ..Default::default() }); }
        let reg = Self::parse(&s, fill).with_context(|| format!("{} is not valid JSON; fix or restore it", path.display()))?;
        if let Some(p) = reg.profiles.iter().find(|p| !valid_name(&p.name)) {
            bail!("{}: '{}' is not a valid account name (it becomes a folder name); fix the file", path.display(), p.name);
        }
        if let Some(p) = reg.profiles.iter().find(|p| crate::harness::by_id(&p.harness).is_none()) {
            bail!("{}: account '{}' uses tool '{}', which this version does not know; fix the file or update Harness Manager", path.display(), p.name, p.harness);
        }
        Ok(reg)
    }

    /// Each MCP env and header value goes to the credential store, and the file keeps its key with `null`.
    pub fn save(&self, path: &Path) -> Result<()> { self.write(path, true) }

    /// Put an edited server in the place of the one with its name (or add it). A value the edit emptied, or whose key
    /// it took off, loses its credential now: an empty value is saved as "look in the store", which would bring it back.
    pub fn replace_mcp(&mut self, mut s: McpServer) {
        if let Some(mut old) = self.mcp.iter().position(|m| m.name == s.name).map(|i| self.mcp.remove(i)) {
            // never a credential another server's value, or one of this server's that stays, also goes by
            let stay: std::collections::BTreeSet<String> = self.mcp.iter_mut().flat_map(McpServer::values).chain(s.values())
                .filter(|(_, v)| !v.is_empty()).map(|(t, _)| t.to_lowercase()).collect();
            for (t, _) in old.values().filter(|(t, v)| !v.is_empty() && !stay.contains(&t.to_lowercase())) { let _ = secrets::delete(&t); }
        }
        self.mcp.push(s);
    }

    /// `save` for a list put back from a backup: no credential is deleted, so putting the newer list back finds its values.
    pub fn save_restored(&self, path: &Path) -> Result<()> { self.write(path, false) }

    fn write(&self, path: &Path, forget: bool) -> Result<()> {
        static WARNED: std::sync::Once = std::sync::Once::new();
        let old = crate::util::read_or_empty(path).unwrap_or_default();
        // a newer version wrote the file (a list shared between computers): saved from here it would lose every field this version does not know
        if let Some(v) = serde_json::from_str::<serde_json::Value>(&old).ok().and_then(|v| v["version"].as_u64()).filter(|v| *v > VERSION as u64) {
            bail!("{} was written by a newer Harness Manager (format {v}, this version writes {VERSION}); update Harness Manager on this computer to change the account list", path.display());
        }
        let mut file = self.clone();
        // a removed item's choice goes with it: one added again later under its name is not shared by surprise
        let gone: Vec<String> = file.library_shared.iter().filter(|k| !k.split_once(':').is_some_and(|(kind, n)| self.has_item(kind, n))).cloned().collect();
        for k in gone { file.library_shared.remove(&k); }
        let mut live = std::collections::BTreeSet::new();
        for (t, v) in file.mcp.iter_mut().flat_map(McpServer::values) {
            // of two values whose names give one credential (Windows ignores letter case there), the first takes it
            if !live.insert(t.to_lowercase()) || v.is_empty() || secrets::get_key(&t).as_deref() == Some(v.as_str()) { continue; }
            // replaced, not written over: under a name spelled with other letter case Windows keeps a second entry, which the old one hides
            let _ = secrets::delete(&t);
            // too large for a credential, or refused by the store: the value is kept, in the file
            if let Err(e) = secrets::write(&t, "hrm", v.as_bytes()) {
                WARNED.call_once(|| crate::log::warn(&format!("an MCP server's value stays in {}: {e:#}", path.display())));
            }
        }
        // only a value that reads back leaves the file, so none is lost: not one the store refused, not the second of two that share a credential
        for (t, v) in file.mcp.iter_mut().flat_map(McpServer::values) {
            if !v.is_empty() && secrets::get_key(&t).as_deref() == Some(v.as_str()) { v.clear(); }
        }
        let text = file.file_text()?;
        if old != text { crate::util::write_atomic_config(path, text.as_bytes())?; }
        // a server or key this save removed: its credentials go (a renamed server's are under its new name by now)
        // shortcut: another computer that shares the list keeps its own credentials of a server removed here; list and delete them there if that matters
        if let (true, Ok(mut was)) = (forget, Self::from_text(&old)) {
            for (t, _) in was.mcp.iter_mut().flat_map(McpServer::values).filter(|(t, _)| !live.contains(&t.to_lowercase())) { let _ = secrets::delete(&t); }
        }
        Ok(())
    }

    /// Values an older version left in the file move to the credential store: a load and a save, only when the file holds one.
    pub fn move_mcp_values(path: &Path) -> Result<()> {
        if Self::read(path, |_| String::new())?.mcp.iter().any(|s| s.env.values().chain(s.headers.values()).any(|v| !v.is_empty())) { Self::load(path)?.save(path)?; }
        Ok(())
    }

    /// The list as a backup carries it: no env or header value, on any platform.
    pub fn without_mcp_values(&self) -> Registry {
        let mut r = self.clone();
        for (_, v) in r.mcp.iter_mut().flat_map(McpServer::values) { v.clear(); }
        r
    }

    pub fn profile(&self, name: &str) -> Option<&Profile> { self.profiles.iter().find(|p| p.name == name) }

    /// Whether this MCP server (`mcp`), prompt (`prompt`, by id) or skill (`skill`) is offered to the other computers.
    pub fn item_shared(&self, kind: &str, name: &str) -> bool { self.library_shared.contains(&format!("{kind}:{name}")) }

    /// Whether the library item `kind:name` is in the list.
    pub fn has_item(&self, kind: &str, name: &str) -> bool {
        match kind { "mcp" => self.mcp.iter().any(|m| m.name == name), "prompt" => self.prompts.iter().any(|p| p.id == name), "skill" => self.skills.iter().any(|s| s.name == name), _ => false }
    }

    /// Whether this account is offered to the other computers.
    pub fn shared(&self, name: &str) -> bool { self.sharing.get(name).is_some_and(|s| s.shared) }

    pub fn get(&self, name: &str) -> Result<&Profile> {
        match self.profile(name) {
            Some(p) => Ok(p),
            None => bail!("no profile named '{name}'. Run `hrm list` to see them."),
        }
    }

    pub fn add_profile(&mut self, mut p: Profile) -> Result<()> {
        if !valid_name(&p.name) {
            bail!("'{}' is not a valid name: use letters, digits, - and _ (it becomes a folder name)", p.name);
        }
        // without case: `Work` and `work` are one folder and one saved key on Windows and macOS
        if let Some(q) = self.profiles.iter().find(|q| q.name.eq_ignore_ascii_case(&p.name)) {
            bail!("a profile named '{}' already exists", q.name);
        }
        if crate::harness::by_id(&p.harness).is_none() {
            bail!("unknown harness '{}'", p.harness);
        }
        if p.main && self.profiles.iter().any(|q| q.main && q.harness == p.harness) {
            bail!("{} already has a main profile", p.harness);
        }
        if p.created_at == 0 {
            p.created_at = now_ms();
        }
        self.profiles.push(p);
        Ok(())
    }

    /// Remove a router provider; refused while a route still sends requests to it.
    pub fn remove_provider(&mut self, id: &str) -> Result<()> {
        if let Some(r) = self.routes.iter().find(|r| r.providers.iter().any(|p| p == id) || r.default_provider.as_deref() == Some(id)) {
            if let Some(p) = self.profiles.iter().find(|p| r.auto && p.route.as_ref() == Some(&r.id)) { bail!("account {} still uses {id}; remove the account first", p.name); }
            bail!("route {} still uses {id}; remove it from the route first", r.id);
        }
        let i = self.providers.iter().position(|p| p.id == id).ok_or_else(|| anyhow::anyhow!("no provider '{id}'"))?;
        self.providers.remove(i);
        Ok(())
    }

    /// Remove a route; refused while an account is routed through it.
    pub fn remove_route(&mut self, id: &str) -> Result<()> {
        if let Some(p) = self.profiles.iter().find(|p| p.route.as_deref() == Some(id)) { bail!("account {} still uses route {id}", p.name); }
        let i = self.routes.iter().position(|r| r.id == id).ok_or_else(|| anyhow::anyhow!("no route '{id}'"))?;
        self.routes.remove(i);
        Ok(())
    }

    pub fn remove_profile(&mut self, name: &str) -> Result<Profile> {
        let i = self.profiles.iter().position(|p| p.name == name).ok_or_else(|| anyhow::anyhow!("no profile named '{name}'"))?;
        self.targets.retain(|t| t.profile.as_deref() != Some(name));
        self.sharing.remove(name);
        let p = self.profiles.remove(i);
        let profiles = &self.profiles;
        self.routes.retain(|r| !(r.auto && p.route.as_ref() == Some(&r.id)) || profiles.iter().any(|q| q.route == p.route));
        Ok(p)
    }
}
