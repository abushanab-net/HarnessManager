use serde::{Deserialize, Serialize};

/// What a harness supports; the UI reads this instead of hard-coding per tool.
#[derive(Debug, Clone, Serialize)]
pub struct Caps {
    pub parallel_accounts: bool,
    pub api_key: bool,
    pub quota: bool,
    pub usage: bool,
    pub sessions: bool,
    pub mcp: bool,
    pub skills: bool,
    pub prompts: bool,
    pub routable: bool,
}

/// Non-secret facts about who a profile is logged in as.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Identity {
    pub logged_in: bool,
    pub email: Option<String>,
    pub name: Option<String>,
    pub org: Option<String>,
    pub role: Option<String>,
    /// Display plan: "Max 20x", "Pro", "Team Premium", "API key", "ChatGPT Pro", ...
    pub plan: Option<String>,
    /// Login needs renewing (expired token the harness could not refresh).
    pub needs_login: bool,
}

/// One limit window, e.g. the 5-hour session or the week.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaTier {
    /// "session", "week", or "week:<scope>" for a per-model weekly limit.
    pub id: String,
    pub label: String,
    /// Percent used, 0-100.
    pub used: f64,
    /// Epoch milliseconds; None when no window is open.
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Quota {
    pub tiers: Vec<QuotaTier>,
    /// When the harness last measured these numbers (epoch ms).
    pub fetched_at: Option<i64>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credits: Option<UsageCredits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unused_reset: Option<UnusedReset>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageCredits {
    pub has_credits: Option<bool>,
    pub unlimited: Option<bool>,
    pub balance: Option<f64>,
    pub enabled: Option<bool>,
    pub fetched_at: Option<i64>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) account_uuid: Option<String>,
    /// The balance's currency where the vendor names one (DeepSeek: USD or CNY); none means credits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnusedReset {
    pub holds_unused_reset: bool,
    pub checked_at: i64,
    pub valid_until: i64,
}

impl UnusedReset {
    pub fn is_fresh(&self, now: i64) -> bool { self.checked_at <= now && now < self.valid_until }
}

impl Quota {
    pub fn tier(&self, id: &str) -> Option<&QuotaTier> { self.tiers.iter().find(|t| t.id == id) }

    /// The limits as they stand at `now`: a window whose reset time has passed is empty again, whatever the
    /// tool measured before it reset (the cached numbers can be hours old).
    pub fn as_of(mut self, now: i64) -> Quota {
        for t in &mut self.tiers {
            if t.resets_at.map(|r| r <= now).unwrap_or(false) { t.used = 0.0; t.resets_at = None; }
        }
        self
    }
}

/// One usage record (one model response), keyed by a stable id so re-imports never double count.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRow {
    pub request_id: String,
    pub profile: String,
    pub harness: String,
    pub ts: i64,
    pub model: String,
    pub project: String,
    pub session_id: String,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    /// From the prompt (or tool result) to the reply's first logged part, when the log shows it.
    pub ttft_ms: Option<i64>,
    /// From the reply's first logged part to its last: output tokens over this is the speed.
    pub gen_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningConsole {
    pub pid: u32,
    pub started_at: Option<i64>,
    pub cwd: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionMeta {
    pub harness: String,
    pub profile: String,
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub started_at: i64,
    pub last_active_at: i64,
    pub prompts: u32,
    pub tool_calls: u32,
    /// Tool calls that failed (a command's error, a non-zero exit); the session list marks such sessions.
    #[serde(default)]
    pub failed: u32,
    pub messages: u32,
    pub model: String,
    pub tokens: i64,
    pub source_path: String,
    /// Filled by the session service: project key and display name.
    #[serde(default)]
    pub project_key: String,
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub open: bool,
    /// The session's own tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The computer it ran on, by id and name; `open_elsewhere`: a console on another computer is in it now.
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub open_elsewhere: bool,
    /// A session from another computer: `true`, or why it cannot be resumed here (set by the session service).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumable: Option<serde_json::Value>,
    /// A session continued here from another computer: that computer's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continued_from: Option<String>,
    /// The transcript moved to the archive (`source_path` is the archived copy): readable, not resumable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// The session that started this one (a sub-agent's, a fork's source, the session it was started inside), or
    /// null. A scan stores the tool's own; the session service puts the one that holds (`links::Graph`) in its place.
    #[serde(default)]
    pub link: Option<Link>,
    /// Its family below it, every depth (set by the session service on the sessions that have one), or null.
    #[serde(default)]
    pub children: Option<Children>,
    /// A scan's stand-in for a file that changed and is parsed later: the last cached record, with the file's
    /// time here. Its numbers are the old file's, so it is never stored as the session's record.
    #[serde(skip)]
    pub placeholder: Option<i64>,
}

/// How a session is tied to the one that started it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// "subagent", "fork", "inside" (started from inside the parent's session) or "manual".
    pub kind: String,
    /// Who says so: "tool" (its own logs), "hrm" (Harness Manager started it so), "seen" (seen running inside it) or "you".
    pub source: String,
    /// The parent's session key, `<harness>/<profile>/<id>` (`db::session_key`).
    pub parent: String,
    /// The sub-agent's type (Claude Code), or its nickname and role (Codex).
    #[serde(default)]
    pub label: Option<String>,
    /// The task it was given, when the tool records it.
    #[serde(default)]
    pub task: Option<String>,
    /// Steps below the top of its family: 1 for a direct child.
    #[serde(default)]
    pub depth: u32,
    /// The parent's tool call that started it (Claude Code's `toolUseId`): the parent's transcript step with this `id`.
    #[serde(default)]
    pub tool_use_id: Option<String>,
}

impl Link {
    pub fn new(kind: &str, source: &str, parent: String) -> Link { Link { kind: kind.into(), source: source.into(), parent, label: None, task: None, depth: 1, tool_use_id: None } }
}

/// A session's family below it: how many, how many are open now, their tokens, and how many of each kind of link.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Children {
    pub n: u32,
    pub running: u32,
    pub tokens: i64,
    pub kinds: Kinds,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kinds {
    pub subagent: u32,
    pub fork: u32,
    pub inside: u32,
    pub manual: u32,
}

/// A transcript as typed blocks, grouped into turns (one user prompt and the answer to it).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Transcript {
    pub meta: SessionMeta,
    pub turns: Vec<Turn>,
}

impl Transcript {
    /// Only the last `last` turns whole, and every turn from number `from` on, where a page that is open begins: turns
    /// that came since must not empty the ones it shows. Of the ones before: the prompt, and each step's tool, state, time and changed
    /// file, which a page counts and ties sub-agents to; not the replies, the thinking, the output and the diffs, which
    /// are nearly all of a long session. A failed step stays as it is.
    pub fn brief(mut self, last: usize, from: Option<usize>) -> Transcript {
        let first = self.turns.len().saturating_sub(last).min(from.unwrap_or(usize::MAX));
        for t in &mut self.turns[..first] {
            (t.answer, t.answer_pos) = (vec![], vec![]);
            t.steps.retain(|s| s.kind != "thinking");
            for s in t.steps.iter_mut().filter(|s| s.status != "error") {
                (s.input, s.result) = (String::new(), String::new());
                if let Some(c) = &mut s.change { c.diff = String::new(); }
            }
        }
        self
    }
}

#[cfg(test)]
mod brief_tests {
    use super::*;

    #[test]
    fn a_brief_transcript_keeps_the_last_turns_whole_and_what_is_counted_of_the_others() {
        let step = |kind: &str, status: &str| Step { kind: kind.into(), tool: "Edit".into(), input: "in".into(), result: "out".into(), status: status.into(), id: "t1".into(), change: Some(Change { path: "a.rs".into(), added: 2, diff: "+x".into(), ..Default::default() }), ..Default::default() };
        let turn = |n: usize| Turn { prompt: format!("p{n}"), steps: vec![step("thinking", ""), step("tool", "ok"), step("tool", "error")], answer: vec!["said".into()], answer_pos: vec![1], ..Default::default() };
        let four = || Transcript { meta: SessionMeta::default(), turns: (0..4).map(turn).collect() };
        let whole = |t: Transcript| t.turns.iter().filter(|x| !x.answer.is_empty()).count();
        assert_eq!((whole(four().brief(2, Some(1))), whole(four().brief(2, Some(3)))), (3, 2), "from where the open page begins, and never fewer than the last ones");
        let t = four().brief(2, None);
        let j = |x: &Turn| serde_json::to_value(x).unwrap();
        assert_eq!((j(&t.turns[2]), j(&t.turns[3])), (j(&turn(2)), j(&turn(3))));
        let old = &t.turns[1];
        assert_eq!((old.prompt.as_str(), old.answer.len(), old.steps.len()), ("p1", 0, 2));
        let c = old.steps[0].change.as_ref().unwrap();
        assert_eq!((old.steps[0].id.as_str(), old.steps[0].result.as_str(), c.path.as_str(), c.added, c.diff.as_str()), ("t1", "", "a.rs", 2, ""));
        assert_eq!(old.steps[1].result, "out", "a failure is told whole");
        assert_eq!(Transcript { meta: SessionMeta::default(), turns: vec![turn(0)] }.brief(60, None).turns[0].answer.len(), 1);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Turn {
    pub prompt: String,
    pub prompt_at: i64,
    pub answer_at: i64,
    pub model: String,
    pub steps: Vec<Step>,
    /// The assistant's text replies, in order (Markdown).
    pub answer: Vec<String>,
    /// For each answer, how many steps came before it, so the reading view puts text and steps in order.
    #[serde(default)]
    pub answer_pos: Vec<usize>,
}

impl Turn {
    pub fn say(&mut self, text: String) {
        self.answer_pos.push(self.steps.len());
        self.answer.push(text);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Step {
    /// "thinking", "tool".
    pub kind: String,
    /// Tool name, e.g. Bash, Read, Edit, exec_command, apply_patch.
    pub tool: String,
    /// One-line summary of the input (command, file path).
    pub input: String,
    /// One-line summary of the result.
    pub result: String,
    /// "ok", "error" or "" when unknown.
    pub status: String,
    pub error: String,
    pub duration_ms: Option<i64>,
    /// The tool call's own id where the tool logs one (Claude Code's `tool_use` id), "" otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// For edits: file path and unified-ish diff text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    pub diff: String,
}
