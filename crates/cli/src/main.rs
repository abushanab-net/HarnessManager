//! `hrm`: Harness Manager from the command line. Every command has `--json` for scripts.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use hrm_core::registry::{Kind, McpServer, Provider, Route};
use hrm_core::service::{self, AddRequest, SessionFilter};
use hrm_core::{harness, items, Ctx};

/// `text` with its control characters written out, line ends and tabs aside: a session's text, a name from another
/// computer, must not steer the terminal it is shown in.
fn inert(text: &str) -> String {
    text.replace("\r\n", "\n").chars().map(|c| if c.is_control() && !matches!(c, '\n' | '\t') { c.escape_unicode().to_string() } else { c.into() }).collect()
}

// every line for a person goes through `inert`; JSON, and a text to be kept as it is, use `std::println!`
macro_rules! println { ($($a:tt)*) => { std::println!("{}", crate::inert(&format!($($a)*))) } }

mod router_cmd;

#[derive(Parser)]
#[command(name = "hrm", version, about = "Run Claude Code, Codex, OpenCode, Antigravity, Grok and more under several accounts side by side")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Args, Clone, Copy)]
struct Json {
    /// Print JSON instead of a table
    #[arg(long)]
    json: bool,
}

#[derive(Subcommand)]
enum Cmd {
    #[cfg(windows)]
    #[command(hide = true)]
    Path { #[command(subcommand)] cmd: PathCmd },
    /// List accounts with plan, limits, tokens and open consoles
    List { #[command(flatten)] j: Json, /// Import new usage first
        #[arg(long)] refresh: bool },
    /// Show one account in detail
    Show { name: String, #[command(flatten)] j: Json },
    /// Add an account (subscription login by default)
    Add {
        name: String,
        #[arg(long, default_value = "claude")] harness: String,
        /// Use an API key instead of a subscription login (prompted, or from HRM_API_KEY)
        #[arg(long)] api_key: bool,
        /// Send this profile through the local router using a route
        #[arg(long)] route: Option<String>,
        /// Use a saved provider (its id); name more than one to have backups, tried in this order
        #[arg(long, conflicts_with_all = ["route", "api_key"])] connection: Vec<String>,
        #[arg(long)] email: Option<String>,
        #[arg(long)] base_url: Option<String>,
        #[arg(long)] model: Option<String>,
        /// API-key and routed accounts: replace the line the tool names itself with ("You are Claude Code, ...") by this text; "" removes it
        #[arg(long)] intro: Option<String>,
        /// Create without starting the login
        #[arg(long)] no_login: bool,
        #[command(flatten)] j: Json,
    },
    /// Log an account in (interactive)
    Login { name: String },
    /// Remove an account; --delete-home also deletes its folder
    Remove { name: String, #[arg(long)] delete_home: bool },
    /// Run the harness as an account in this console; arguments after -- go to the harness
    Run { name: String, #[arg(last = true)] args: Vec<String> },
    /// Send a line to a local run that owns its terminal
    Reply { run: String, #[arg(allow_hyphen_values = true)] text: String },
    /// Send Ctrl+C to a local run that owns its terminal
    Stop { run: String },
    #[cfg(windows)]
    #[command(name = hrm_core::terminal::SHIM_COMMAND, hide = true)]
    TerminalShim { #[arg(last = true, required = true, num_args = 1..)] argv: Vec<std::ffi::OsString> },
    /// Called by Claude Code's hooks: records whether a session hrm run started is working, waiting for you or done.
    /// Reads the event on standard input and always succeeds; a permission request or question waits for an answer
    /// from the app and prints it, else nothing is printed; outside hrm run it does nothing
    Hook { /// In the background at a turn's end: wait for a message for the session and wake it with it
        #[arg(long)] wait: bool },
    /// Open a new terminal running the account
    Start { name: String, #[arg(long)] cwd: Option<PathBuf>, #[arg(last = true)] args: Vec<String> },
    /// Open a folder in VS Code with chosen accounts, remembered for the folder; without accounts, the remembered ones
    Code {
        folder: PathBuf,
        /// The account of the Claude Code extension; without it, the main account
        #[arg(long)] claude: Option<String>,
        /// The account of the Codex extension; without it, the main account
        #[arg(long)] codex: Option<String>,
        /// The folder's VS Code window is closed: open it without checking
        #[arg(long)] closed: bool,
        #[command(flatten)] j: Json,
    },
    /// API keys for API-key accounts (kept in this computer's credential store: see `hrm secrets check`)
    Key { #[command(subcommand)] cmd: KeyCmd },
    /// Token usage per account and day
    Usage { #[arg(long, default_value_t = 7)] days: i64, #[arg(long)] profile: Option<String>, #[command(flatten)] j: Json },
    /// Totals: cost at API list prices, requests, tokens and cache hit rate
    Overview { #[arg(long)] days: Option<i64>, #[arg(long)] harness: Option<String>, #[command(flatten)] j: Json },
    /// Every model response, newest first
    Requests { #[arg(long)] days: Option<i64>, #[arg(long)] harness: Option<String>, #[arg(long, default_value_t = 30)] limit: i64, #[command(flatten)] j: Json },
    /// Limits of one account; --live reads them now (Claude and Antigravity subscription accounts)
    Quota { name: String, #[arg(long)] live: bool, #[command(flatten)] j: Json },
    /// Sessions of every tool, grouped by project (or date, account, tool)
    Sessions {
        #[arg(long, default_value = "project")] group: String,
        #[arg(long)] harness: Option<String>,
        #[arg(long)] profile: Option<String>,
        #[arg(long)] days: Option<i64>,
        #[arg(long)] search: Option<String>,
        /// --search also looks in what was said: this computer's session files are read
        #[arg(long)] text: bool,
        /// Only sessions a console is working in now
        #[arg(long)] open: bool,
        /// Only one project, by its key
        #[arg(long)] project: Option<String>,
        /// Only sessions carrying this tag (their own or their project's)
        #[arg(long)] tag: Option<String>,
        #[command(flatten)] j: Json,
    },
    /// Tag a session (session <profile>/<id>) or a project (project <key>): the tags given replace its tags; none clears them
    Tag { kind: String, key: String, tags: Vec<String> },
    /// Show a session under another (both <tool>/<account>/<id>): this tie holds over what the tools say
    Link { child: String, parent: String },
    /// Show a session on its own, whatever its tool or Harness Manager says, until linked again
    Unlink { child: String },
    /// Every tag, with how many sessions and projects carry it
    Tags { #[command(flatten)] j: Json },
    /// Print one session as a transcript
    Session { profile: String, id: String, #[command(flatten)] j: Json },
    /// Reopen a session in a new terminal, in its own account, or with another account (--as; of another tool, the conversation is handed over)
    Resume { profile: String, id: String, #[arg(long)] cwd: Option<PathBuf>,
        /// Continue it with this account instead: a copy goes into that account's folder, the original stays as it is
        #[arg(long = "as", value_name = "ACCOUNT")] as_account: Option<String> },
    /// Rename a session of Claude Code or Codex, as the tool's own rename does, so the tool shows the name too
    Rename { profile: String, id: String, name: String },
    /// How a session's family is doing: the session that started it, the ones it started, and theirs. Session:
    /// <account>/<id>, <tool>/<account>/<id> or the bare id
    Family { session: String, #[command(flatten)] j: Json },
    /// Tell a session something: Claude Code takes it at its next step (or wakes with it), Codex at its next turn.
    /// Session: <account>/<id>, <tool>/<account>/<id>, the bare id, or <computer>/<tool>/<account>/<id>
    Tell { session: String, #[arg(allow_hyphen_values = true)] text: String, #[command(flatten)] j: Json },
    /// The messages of the last day and how each went (queued, delivered, answered, expired, failed)
    Mail { /// Only those to or from this session
        #[arg(long)] session: Option<String>, #[command(flatten)] j: Json },
    /// Projects: list, rename or merge
    Projects { #[command(subcommand)] cmd: ProjectCmd },
    /// Bring every account in step: shared Claude settings, MCP servers and skills
    Sync { /// Replace folders the old PowerShell launcher copied with links to the main profile
        #[arg(long)] relink: bool, #[command(flatten)] j: Json },
    /// MCP servers shared across tools
    Mcp { #[command(subcommand)] cmd: McpCmd },
    /// Skills shared across tools
    Skills { #[command(subcommand)] cmd: SkillCmd },
    /// Prompt files (CLAUDE.md, AGENTS.md) per tool
    Prompts { #[command(subcommand)] cmd: PromptCmd },
    /// Router providers (endpoints and keys)
    Provider { #[command(subcommand)] cmd: ProviderCmd },
    /// Routes: failover or aggregate across providers
    Route { #[command(subcommand)] cmd: RouteCmd },
    /// The local router
    Router { #[command(subcommand)] cmd: router_cmd::RouterCmd },
    /// Import accounts from the old claude-accounts.ps1 launcher
    Import { path: Option<PathBuf>, #[command(flatten)] j: Json },
    /// Detect installed tools and add their main profiles
    Init { #[command(flatten)] j: Json },
    /// Supported tools and what each can do
    Harnesses { #[command(flatten)] j: Json },
    /// Read or change settings
    Settings { key: Option<String>, value: Option<String> },
    /// Across computers: the shared folder, this computer and the others
    Computers { #[command(subcommand)] cmd: ComputersCmd },
    /// The phones paired with this computer: pair one, its grants, revoke it
    Phones { #[command(subcommand)] cmd: PhonesCmd },
    /// Open the desktop app
    Open,
    /// Resume a session from another computer here, as a fork: <computer>/<tool>/<account>/<session id>
    ResumeHere { session: String, #[arg(long)] cwd: Option<PathBuf> },
    /// Transcripts carried to the folder and known from the other computers
    Transcripts { #[command(flatten)] j: Json },
    /// The hub you host: join it, invite a computer, its status
    Hub { #[command(subcommand)] cmd: HubCmd },
    /// The ring key the hub's data is sealed with: show the recovery key, or enter it
    Ring { #[command(subcommand)] cmd: RingCmd },
    /// Where this computer keeps API keys and saved logins, and whether that store works
    Secrets { #[command(subcommand)] cmd: SecretsCmd },
    /// Remove what failed or interrupted operations left behind (temporary files an hour old or more); the app does this by itself every hour
    Cleanup {
        /// Only list what would be removed
        #[arg(long)] dry_run: bool,
        #[command(flatten)] j: Json,
    },
    /// Make a backup now (the account list, settings, the history; never keys or logins)
    Backup {
        /// Also this computer's session transcripts, compressed (without it, the backup_transcripts setting decides)
        #[arg(long)] with_transcripts: bool,
        /// Never the transcripts, whatever the setting says (a script that wants the small backup)
        #[arg(long, conflicts_with = "with_transcripts")] no_transcripts: bool,
        #[command(flatten)] j: Json,
    },
    /// Merge the history in a backup zip or a sync folder into this computer; nothing is counted twice
    Restore {
        /// A backup zip, or the sync folder
        source: PathBuf,
        /// Continue as the computer named in it: its id, a new incarnation
        #[arg(long)] adopt: bool,
        /// Only say what it holds
        #[arg(long)] preview: bool,
        #[command(flatten)] j: Json,
    },
    /// Old transcripts out of the tools' folders into the archive; the sessions stay listed and readable
    Archive { #[command(subcommand)] cmd: ArchiveCmd },
    /// The session index the pages read: its status, or a refresh now
    Index { #[command(subcommand)] cmd: IndexCmd },
}

#[cfg(windows)]
#[derive(Subcommand)]
enum PathCmd { Add, Remove }

#[derive(Subcommand)]
enum IndexCmd {
    /// Rows per tool, the other computers' and archived rows, the last refresh, the watcher
    Status { #[command(flatten)] j: Json },
    /// Walk every account's folders now; --all reads every session file again
    Refresh { #[arg(long)] all: bool, #[command(flatten)] j: Json },
}

#[derive(Subcommand)]
enum HubCmd {
    /// Join the hub at <url>: --code from a computer already on it, which then approves this one, or --admin for the first computer
    Join { url: String, #[arg(long, required_unless_present = "admin", conflicts_with = "admin")] code: Option<String>,
        #[arg(long, value_name = "TOKEN", num_args = 0..=1, default_missing_value = "", help = "The hub's admin token (its setup key). Give --admin alone to be asked for it (or to pipe it in): safer, since a token typed as an argument stays in the shell history")]
        admin: Option<String> },
    /// Show a six-digit code for another computer, wait for it, and approve or reject it
    Invite,
    /// Empty the hub of every computer and all it holds, and set it up again from here with a new recovery key.
    /// Asks for the hub's admin token (its setup key), or takes it as one line of piped input
    StartOver,
    /// Joined, computers, the last push and pull, the events socket
    Status { #[command(flatten)] j: Json },
    /// Leave the hub (what was merged from the others stays)
    Leave,
}

#[derive(Subcommand)]
enum RingCmd {
    /// Print the recovery key: keep it in your password manager
    Show,
    /// Enter the recovery key shown on another computer
    Enter { #[arg(help = "The recovery key. Leave it out to be asked for it (or to pipe it in): safer, since a key typed as an argument stays in the shell history")] key: Option<String> },
}

#[derive(Subcommand)]
enum SecretsCmd {
    /// Write, read back and delete a probe credential, and say which store this computer uses
    Check { #[command(flatten)] j: Json },
}

#[derive(Subcommand)]
enum ArchiveCmd {
    /// How many sessions are archived, where, and when the step last ran
    Status { #[command(flatten)] j: Json },
    /// Run the step now with the archive_days setting
    Now { #[command(flatten)] j: Json },
    /// What the step would move and the space it would free, moving nothing
    Preview { /// Sessions older than this many days (default: the archive_days setting)
        #[arg(long)] days: Option<u32>, #[command(flatten)] j: Json },
    /// The archived sessions, and whether each can be restored here
    List { #[command(flatten)] j: Json },
    /// Put an archived session back where its tool looks for it (a file already there is kept)
    Restore { profile: String, id: String,
        /// Open it in this folder instead of the session's own
        #[arg(long)] cwd: Option<PathBuf>,
        /// Then resume it in a new terminal
        #[arg(long)] resume: bool,
        #[command(flatten)] j: Json },
}

#[derive(Subcommand)]
enum ComputersCmd {
    /// This computer, the last round and the other computers
    Status { #[command(flatten)] j: Json },
    /// Publish what is new here and merge what the others published, now
    Now { #[command(flatten)] j: Json },
    /// Change the name, the mode (off or folder), the folder, and what is shared
    Set {
        #[arg(long)] name: Option<String>,
        #[arg(long)] mode: Option<String>,
        #[arg(long)] folder: Option<PathBuf>,
        /// on or off
        #[arg(long)] transcripts: Option<String>,
        /// on or off
        #[arg(long)] presence: Option<String>,
        /// on or off: talk to paired computers straight over the network (mDNS or an address)
        #[arg(long)] direct: Option<String>,
        /// The direct connection's port; 0 picks a free one once
        #[arg(long)] port: Option<u16>,
        #[command(flatten)] j: Json,
    },
    /// Encrypt the shared folder with your recovery key: what is in it now, and all that is written from now on
    Encrypt { #[command(flatten)] j: Json },
    /// Show a six-digit code and wait up to two minutes for another computer to join with it
    Pair {
        /// Print the host form (name:port) for `join --host`; a value replaces this computer's name in it (a VPN name, an IP)
        #[arg(long, num_args = 0..=1, default_missing_value = "")] host: Option<String>,
    },
    /// Pair with the computer showing a code: found by mDNS, or at --host name:port
    Join {
        code: String,
        #[arg(long)] host: Option<String>,
    },
    /// Forget a computer (what was merged from it stays): nothing more is taken from it until you pair again or `remember` it
    Forget { id: String },
    /// Let a forgotten computer back (by id or name), when it is known through the folder or the hub only
    Remember { id: String },
    /// The paired and known computers, how each is reached
    Peers { #[command(flatten)] j: Json },
    /// Run the direct connection's listener (and mDNS) for n seconds without the app
    Serve { #[arg(long)] seconds: u64 },
    /// Key sync: API keys and router provider keys travel to the other computers that turn it on
    Keys { #[command(subcommand)] cmd: KeysCmd },
    /// Account sync: the accounts this computer shares, and bringing the ones your other computers share
    Accounts { #[command(subcommand)] cmd: AccountsCmd },
}

#[derive(Subcommand)]
enum AccountsCmd {
    /// Each account here: shared or not, and the computer it came from
    Status { #[command(flatten)] j: Json },
    /// Share an MCP server, a prompt (by its id) or a skill with your other computers, or stop
    ShareItem { #[arg(value_parser = ["mcp", "prompt", "skill"])] kind: String, name: String, #[arg(value_parser = ["on", "off"])] on: String },
    /// Share an account with your other computers, or stop (on / off)
    Share { name: String, #[arg(value_parser = ["on", "off"])] on: String },
    /// Share exactly these accounts, and not the others
    Choose { names: Vec<String> },
    /// What your other computers share that is not here as they have it
    Offered { #[command(flatten)] j: Json },
    /// Bring these offered accounts here (not logged in here); --as old=new brings one under another name
    Bring {
        names: Vec<String>,
        #[arg(long = "as", value_name = "OFFERED=HERE")] rename: Vec<String>,
        /// An offered MCP server to bring too (repeatable)
        #[arg(long)] mcp: Vec<String>,
        /// An offered prompt to bring too, by its id (repeatable)
        #[arg(long)] prompt: Vec<String>,
        /// An offered skill to bring too (repeatable)
        #[arg(long)] skill: Vec<String>,
        /// An account here may take this new address: its API key goes there from now on (repeatable)
        #[arg(long, value_name = "NAME=URL")] address: Vec<String>,
    },
    /// The account here by this name and the one that computer offers are one account
    Link { name: String, #[arg(long)] from: String },
    /// Stop offering these until they change where they come from (--kind mcp|prompt|skill for those)
    Dismiss { names: Vec<String>, #[arg(long, value_parser = ["mcp", "prompt", "skill"])] kind: Option<String> },
}

#[derive(Subcommand)]
enum KeysCmd {
    /// Turn key sync on here; the first computer makes the vault key and prints it once
    On,
    /// Turn key sync on with the vault key printed on another computer (or replace the one kept here)
    Enter { #[arg(help = "The vault key. Leave it out to be asked for it (or to pipe it in): safer, since a key typed as an argument stays in the shell history")] key: Option<String> },
    /// Turn key sync off here; the keys already here stay
    Off,
    /// On or off, the vault key's id, and every key the vault holds (never a value)
    Status { #[command(flatten)] j: Json },
    /// Print the vault key, to type on another computer
    Show,
    /// Make a new vault key, after a computer that had the old one is lost; type it on each computer that keeps key sync
    Rotate,
}

#[derive(Subcommand)]
enum PhonesCmd {
    /// The phones paired with this computer: platform, route, last seen, grants
    List { #[command(flatten)] j: Json },
    /// Show a QR code and six digits for two minutes, then the phone's three words: approve it with its grants here
    Pair {
        /// A name or address for the code's host instead of this computer's name (a VPN name, an IP)
        #[arg(long)] host: Option<String>,
        /// Invite the phone through your hub instead (ten minutes), so it also reaches this computer's limits and
        /// requests away from home. Experimental: turns on phones through the hub on this computer
        #[arg(long, conflicts_with = "host")] hub: bool,
    },
    /// Change what a phone may do, each on or off; what is not given stays
    Grants {
        /// The phone's name or id
        phone: String,
        /// on or off: limits, usage, and that a request waits (not what it asks)
        #[arg(long)] summaries: Option<String>,
        /// on or off: what sessions said and did, and what a request asks
        #[arg(long)] transcripts: Option<String>,
        /// on or off: answer requests and reply to a session (both need Transcripts too), and stop a running turn
        #[arg(long)] control: Option<String>,
        #[command(flatten)] j: Json,
    },
    /// Take a phone's access away: its connections, its hub token and mailbox, its push handle
    Revoke { phone: String, #[command(flatten)] j: Json },
}

#[derive(Subcommand)]
enum KeyCmd {
    /// Save or replace the key (prompted, or from HRM_API_KEY)
    Set { name: String },
    /// Delete the saved key
    Delete { name: String },
}

#[derive(Subcommand)]
enum ProjectCmd {
    List { /// Only the last N days (default: all time)
        #[arg(long)] days: Option<i64>, #[command(flatten)] j: Json },
    Rename { key: String, name: String },
    Merge { key: String, into: String },
    Reset { key: String },
}

#[derive(Subcommand)]
enum McpCmd {
    /// The servers and the tools each is on for; --json also says which env and header values are set
    List { #[command(flatten)] j: Json,
        /// With --json: the env and header values themselves, which are often secrets
        #[arg(long, requires = "json")] show_values: bool },
    /// Add a stdio server (--command) or an http/sse server (--url)
    Add {
        name: String,
        #[arg(long)] command: Option<String>,
        #[arg(long, num_args = 0.., allow_hyphen_values = true)] args: Vec<String>,
        #[arg(long)] url: Option<String>,
        #[arg(long, default_value = "")] transport: String,
        #[arg(long = "env", help = "KEY=VALUE, repeatable. Give a secret's KEY alone to be asked for its value (or to pipe it in, a line for each): safer, since a value typed as an argument stays in the shell history")] env: Vec<String>,
        #[arg(long = "header", help = "\"Name: value\", repeatable. The name alone asks for the value, as --env does")] headers: Vec<String>,
    },
    Remove { name: String },
    /// Enable for a tool (all its accounts) or one account with --profile
    Enable { name: String, harness: String, #[arg(long)] profile: Option<String> },
    Disable { name: String, harness: String, #[arg(long)] profile: Option<String> },
    /// Bring a tool's existing MCP servers under management
    Import { harness: String },
    /// The mailbox for agents as an MCP server on standard input and output; Harness Manager adds it to the sessions it starts
    Serve,
}

#[derive(Subcommand)]
enum SkillCmd {
    List { #[command(flatten)] j: Json },
    /// From a local folder with SKILL.md, or a GitHub URL (…/tree/<branch>/<path>)
    Install { source: String, #[arg(long)] name: Option<String> },
    Remove { name: String },
    Enable { name: String, harness: String, #[arg(long)] profile: Option<String> },
    Disable { name: String, harness: String, #[arg(long)] profile: Option<String> },
    Import { harness: String },
    /// Check installed skills for updates
    Check,
}

#[derive(Subcommand)]
enum PromptCmd {
    List { #[command(flatten)] j: Json },
    /// Add from a file
    Add { harness: String, title: String, #[arg(long)] file: PathBuf },
    Enable { id: String },
    Show { id: String },
}

#[derive(Subcommand)]
enum ProviderCmd {
    List { #[command(flatten)] j: Json },
    /// Add an endpoint; the key is prompted (or HRM_API_KEY). It is tried first, as the app does, and not saved when it fails; --no-test skips that
    Add { id: String, #[arg(long)] base_url: String, #[arg(long, default_value = "anthropic")] format: String, #[arg(long, value_delimiter = ',')] models: Vec<String>, #[arg(long)] name: Option<String>, #[arg(long)] no_test: bool,
        /// A server of your own that takes no key: none is asked for
        #[arg(long)] no_key: bool },
    /// Ask a saved provider for a few tokens, to see that its address, key and first model work
    Test { id: String },
    Remove { id: String },
}

#[derive(Subcommand)]
enum RouteCmd {
    List { #[command(flatten)] j: Json },
    /// --mode failover (try providers in order) or aggregate (one model list)
    Add { id: String, #[arg(long, default_value = "failover")] mode: String, #[arg(long, value_delimiter = ',')] providers: Vec<String>, #[arg(long)] default: Option<String> },
    Remove { id: String },
}

fn main() {
    // the command tree is parsed on a thread of its own: clap's derive puts every subcommand's struct on the stack,
    // and with the session-link and account-sync commands that passes the 1 MB a Windows main thread has in a debug build
    let run = std::thread::Builder::new().stack_size(8 << 20).spawn(main_body).expect("could not start hrm's main thread");
    if let Err(e) = run.join() { std::panic::resume_unwind(e) }
}

fn main_body() {
    // the detached router has no console: its panics go to the log
    hrm_core::log::log_panics();
    // `hrm ... | head` closes the pipe early; that is not an error worth a panic message
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.to_string().contains("failed printing to stdout") { std::process::exit(0); }
        default_hook(info);
    }));
    let cli = Cli::parse();
    // before Ctx::open: it runs on every tool call, and must never fail or slow the tool
    if let Cmd::Hook { wait } = cli.cmd {
        // outside hrm run there is nothing to record, and nothing is read
        if std::env::var_os(hrm_core::hooks::RUN_VAR).is_some() {
            let mut input = String::new();
            let r = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input).map_err(anyhow::Error::from)
                .and_then(|_| if wait { hrm_core::hooks::wait(&input) } else { hrm_core::hooks::hook(&input) });
            match r {
                // the waiting hook: exit code 2 wakes the session, with what it wrote to stderr
                Ok(Some(mail)) if wait => { eprintln!("{mail}"); std::process::exit(2); }
                Ok(Some(decision)) => std::println!("{decision}"),
                Ok(None) => {}
                Err(e) => {
                    hrm_core::log::init(&hrm_core::ctx::data_dir(), true, "info");
                    hrm_core::log::info(&format!("hrm hook: {e:#}"));
                }
            }
        }
        std::process::exit(0);
    }
    match real_main(cli) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
    }
}

fn print_json<T: serde::Serialize>(v: &T) -> Result<()> {
    std::println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn fmt_tokens(n: i64) -> String {
    if n >= 1_000_000_000 { format!("{:.2}B", n as f64 / 1e9) } else if n >= 1_000_000 { format!("{:.2}M", n as f64 / 1e6) } else if n >= 1000 { format!("{:.1}k", n as f64 / 1e3) } else { n.to_string() }
}

fn fmt_reset(ms: Option<i64>) -> String {
    match ms.and_then(chrono::DateTime::from_timestamp_millis) {
        Some(d) => d.with_timezone(&chrono::Local).format("%a %H:%M").to_string(),
        None => "-".into(),
    }
}

fn quota_notes(harness: &str, kind: Kind, quota: Option<&hrm_core::model::Quota>, max_age_minutes: u32) -> String {
    let now = hrm_core::util::now_ms();
    if harness == "dsh" && kind == Kind::ApiKey {
        let Some(c) = quota.and_then(|q| q.credits.as_ref()) else { return "balance not read yet".into() };
        let stale = if c.fetched_at.is_some_and(|at| now - at <= i64::from(max_age_minutes) * 60_000) { "" } else { " (stale)" };
        return match c.balance {
            Some(b) => format!("balance {b:.2} {}{stale}{}", c.currency.as_deref().unwrap_or(""), if c.has_credits == Some(false) { ", too low for calls" } else { "" }),
            None => format!("balance not reported{stale}"),
        };
    }
    if kind != Kind::Subscription || !matches!(harness, "codex" | "claude" | "grok") { return String::new(); }
    let credits = quota.and_then(|q| q.credits.as_ref());
    let value = match credits {
        Some(c) if c.unlimited == Some(true) => "unlimited".into(),
        Some(hrm_core::model::UsageCredits { balance: Some(balance), .. }) => format!("{balance:.2}"),
        Some(c) if c.has_credits == Some(false) => "none".into(),
        Some(c) if c.enabled == Some(true) => "on".into(),
        Some(c) if c.enabled == Some(false) => "off".into(),
        Some(_) => "balance not reported".into(),
        None => "not reported".into(),
    };
    let credit_age = if credits.is_some_and(|c| !c.fetched_at.is_some_and(|at| at > 0 && at <= now && now - at <= i64::from(max_age_minutes) * 60_000)) {
        " (stale)"
    } else { "" };
    let reset = match quota.and_then(|q| q.unused_reset.as_ref()) {
        Some(r) if !r.is_fresh(now) && r.holds_unused_reset => "unused reported (stale)",
        Some(r) if !r.is_fresh(now) => "none reported at check (stale)",
        Some(r) if r.holds_unused_reset => "unused reported",
        Some(_) => "none reported at check",
        None => "not reported",
    };
    format!("credits {value}{credit_age}, resets {reset}")
}

fn secret_input(prompt: &str) -> Result<String> {
    if let Ok(k) = std::env::var("HRM_API_KEY") { return Ok(k); }
    let k = rpassword::prompt_password(prompt)?;
    if k.trim().is_empty() { bail!("no key entered"); }
    Ok(k)
}

/// `hrm computers accounts …`.
fn accounts_cmd(ctx: hrm_core::Ctx, cmd: AccountsCmd) -> Result<i32> {
    use hrm_core::sync::accounts;
    // the commands that change the list hold its lock, as every other one does (`bring` takes it itself, after its downloads)
    let _l = (!matches!(cmd, AccountsCmd::Status { .. } | AccountsCmd::Offered { .. } | AccountsCmd::Dismiss { .. } | AccountsCmd::Bring { .. })).then(|| ctx.lock_registry_to_change()).transpose()?;
    let shown = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    match cmd {
        AccountsCmd::Status { j } => {
            let s = accounts::summary(&ctx)?;
            if j.json { return print_json(&s).map(|_| 0); }
            if s["share_chosen"] != true { println!("You have not chosen which accounts to share yet: `hrm computers accounts choose <names>`"); }
            for (n, a) in s["accounts"].as_object().into_iter().flatten() {
                let from = a["from"]["name"].as_str().map(|f| format!("from {f}")).unwrap_or_default();
                println!("{:<28} {:<10} {}", n, if a["shared"] == true { "shared" } else { "this only" }, from);
            }
            for (k, label) in [("mcp", "MCP servers"), ("prompts", "prompts"), ("skills", "skills")] {
                if s["library"][k].as_array().is_some_and(|a| !a.is_empty()) { println!("shared {label}: {}", shown(&s["library"][k])); }
            }
            if s["offered"].as_u64().unwrap_or(0) > 0 { println!("{} offered by your other computers: `hrm computers accounts offered`", s["offered"]); }
        }
        AccountsCmd::ShareItem { kind, name, on } => {
            hrm_core::sync::library::set_shared(&ctx, &kind, &name, on == "on")?;
            println!("{kind} {name}: {}", if on == "on" { "shared" } else { "kept on this computer only" });
        }
        AccountsCmd::Share { name, on } => { accounts::set_shared(&ctx, &name, on == "on")?; println!("{name}: {}", if on == "on" { "shared" } else { "kept on this computer only" }); }
        AccountsCmd::Choose { names } => { accounts::choose(&ctx, &names)?; println!("shared: {}", if names.is_empty() { "none".into() } else { names.join(", ") }); }
        AccountsCmd::Offered { j } => {
            let o = accounts::offered(&ctx)?;
            if j.json { return print_json(&o).map(|_| 0); }
            let list = o["accounts"].as_array().cloned().unwrap_or_default();
            let lib: Vec<(&str, serde_json::Value)> = ["mcp", "prompt", "skill"].into_iter().zip(["mcp", "prompts", "skills"]).flat_map(|(k, l)| o[l].as_array().cloned().unwrap_or_default().into_iter().map(move |x| (k, x))).collect();
            if list.is_empty() && lib.is_empty() { println!("nothing offered: your other computers share nothing that is not here"); }
            for (k, x) in &lib {
                let note = match *k { "mcp" if !x["secret_keys"].as_array().is_none_or(|a| a.is_empty()) => if x["values_via_vault"] == true { " (values through the vault)" } else { " (values stay empty here)" },
                    "skill" if x["installable"] != true => " (too large, and not from GitHub: cannot come)", _ => "" };
                println!("{:<6} {:<28} from {:<16} {}{}{}", k, x["name"].as_str().unwrap_or(""), x["from"]["name"].as_str().unwrap_or(""), x["state"].as_str().unwrap_or(""), note,
                    if x["dismissed"] == true { " (dismissed)" } else { "" });
                // what it runs, or where it connects
                if *k == "mcp" {
                    let what = |v: &serde_json::Value| std::iter::once(&v["command"]).chain(v["args"].as_array().into_iter().flatten()).chain([&v["url"]]).filter_map(|s| s.as_str()).map(|s| format!("{s:?}")).collect::<Vec<_>>().join(" ");
                    println!("       {}", what(x));
                    if x["here"].is_object() && what(&x["here"]) != what(x) { println!("       here now: {}", what(&x["here"])); }
                }
            }
            for a in list {
                println!("{:<28} {:<12} {:<14} from {:<16} {}{}", a["name"].as_str().unwrap_or(""), a["tool_label"].as_str().unwrap_or(""), a["plan"].as_str().unwrap_or(""),
                    a["from"]["name"].as_str().unwrap_or(""), a["state"].as_str().unwrap_or(""), if a["dismissed"] == true { " (dismissed)" } else { "" });
                let url = |k: &str| a[k].as_str().unwrap_or("none").to_string();
                if a["differs"].as_array().is_some_and(|d| d.iter().any(|f| f == "base_url")) { println!("       its address changes from {} to {}", url("base_url_here"), url("base_url")); }
                else if a["base_url"].is_string() { println!("       its address: {}", url("base_url")); }
            }
        }
        AccountsCmd::Bring { names, rename, mcp, prompt, skill, address } => {
            let rename = rename.iter().map(|r| r.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).with_context(|| format!("--as {r}: give it as offered=here"))).collect::<Result<_>>()?;
            let address = address.iter().map(|r| r.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).with_context(|| format!("--address {r}: give it as name=url"))).collect::<Result<_>>()?;
            let r = accounts::bring(&ctx, &names, &rename, &[("mcp", mcp), ("prompt", prompt), ("skill", skill)], &address)?;
            for (k, label) in [("mcp", "MCP server"), ("prompts", "prompt (turned off: `hrm prompts enable <id>`)"), ("skills", "skill")] {
                for n in r["library"][k].as_array().into_iter().flatten() { println!("brought {label} {}", n.as_str().unwrap_or("")); }
            }
            for m in r["mcp_empty"].as_array().into_iter().flatten() {
                println!("{}: {} empty here; turn key sync on to bring them, or set them (`hrm mcp add`)", m["name"].as_str().unwrap_or(""), shown(&m["keys"]));
            }
            for n in r["brought"].as_array().into_iter().flatten() { println!("brought {}: not logged in here yet (`hrm login {}`)", n.as_str().unwrap_or(""), n.as_str().unwrap_or("")); }
            for n in r["updated"].as_array().into_iter().flatten() { println!("updated {}", n.as_str().unwrap_or("")); }
            let mut code = 0;
            for s in r["skipped"].as_array().into_iter().flatten() {
                code = 1;
                let why = match s["why"].as_str() { Some("same_name") => "an account by that name is here: `link` it, or bring it with --as", Some("not_offered") => "not offered",
                    Some("new_address") => "its address changed there, and its API key would go to the new one: see `hrm computers accounts offered`, then agree with --address name=url", Some(w) => w, None => "" };
                eprintln!("skipped {}{}: {why}", s["kind"].as_str().map(|k| format!("{k} ")).unwrap_or_default(), s["name"].as_str().unwrap_or(""));
            }
            return Ok(code);
        }
        AccountsCmd::Link { name, from } => { accounts::link(&ctx, &name, &from)?; println!("{name} here and on {from} are one account now"); }
        AccountsCmd::Dismiss { names, kind } => println!("{} dismissed", match kind { Some(k) => accounts::dismiss_items(&ctx, &k, &names)?, None => accounts::dismiss(&ctx, &names)? }),
    }
    Ok(0)
}

/// `hrm computers keys …`.
fn keys_cmd(ctx: hrm_core::Ctx, cmd: KeysCmd) -> Result<i32> {
    use hrm_core::sync::vault;
    let travels = |c: &hrm_core::Ctx| if hrm_core::journal::on(c) { "" } else { "
This computer does not sync yet: keys travel once it does (`hrm computers set --mode folder`, a hub, or the direct connection)." };
    match cmd {
        KeysCmd::On | KeysCmd::Enter { .. } => {
            let key = match cmd { KeysCmd::Enter { key } => Some(match key { Some(k) => k, None => secret_line("vault key: ")? }), _ => None };
            let (fresh, shown) = vault::turn_on(&ctx, key.as_deref())?;
            match shown {
                Some(k) => println!("key sync is on, with a new vault key:

    {k}

A computer you approve onto your hub gets it by itself. Type it on any other with `hrm computers keys enter`, and keep it in your password manager.{}", travels(&fresh)),
                None => println!("key sync is on{}", travels(&fresh)),
            }
            if hrm_core::journal::on(&fresh) { hrm_core::journal::round(&fresh)?; }
        }
        KeysCmd::Off => { vault::turn_off(&ctx)?; println!("key sync is off; the keys already here stay"); }
        KeysCmd::Show => println!("{}", vault::show(&ctx)?),
        KeysCmd::Rotate => {
            let k = vault::rotate(&ctx)?;
            println!("a new vault key:

    {k}

Type it soon on each computer that keeps key sync (`hrm computers keys enter`): until then they keep sealing their vault with the old key, which the lost computer has.");
            println!("Forget the lost computer (`hrm computers forget`, and remove it from the hub), then replace at each provider every key `hrm computers keys status` lists: the lost computer may hold them.");
        }
        KeysCmd::Status { j } => {
            let st = vault::status(&ctx);
            if j.json { return print_json(&st).map(|_| 0); }
            println!("key sync   {}{}", if st["on"] == true { "on" } else { "off" }, if st["key"] == true { format!(", vault key {}", st["kid"].as_str().unwrap_or("")) } else { ", no vault key here".into() });
            if let Some(o) = st["other_keys"].as_array().filter(|o| !o.is_empty()) {
                let names = hrm_core::journal::device_names(&ctx);
                let o: Vec<String> = o.iter().filter_map(|i| i.as_str()).map(|i| names.get(i).cloned().unwrap_or_else(|| i.to_string())).collect();
                println!("another vault key on {}: enter the current one there, or this one here", o.join(", "));
            }
            if st["waiting"].as_u64().unwrap_or(0) > 0 { println!("waiting    {} (their account or provider is not on this computer yet, or the store refused them)", st["waiting"]); }
            for i in st["items"].as_array().into_iter().flatten() {
                let state = if i["deleted"] == true { "deleted" } else if i["applied"] == true { "here" } else { "waiting" };
                println!("{:<9} {:<32} {:<8} {}", i["kind"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or(""), state, i["error"].as_str().unwrap_or(""));
            }
        }
    }
    Ok(0)
}

/// A secret that was not given as an argument: typed at a prompt that does not show it, or one line of piped input.
fn secret_line(prompt: &str) -> Result<String> {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() { return Ok(rpassword::prompt_password(prompt)?); }
    let mut l = String::new();
    std::io::stdin().read_line(&mut l)?;
    Ok(l)
}

/// `KEY<sep>VALUE` each; a KEY alone is asked for its value.
fn parse_pairs(items: &[String], sep: char) -> Result<std::collections::BTreeMap<String, String>> {
    items.iter().map(|s| {
        let (k, v) = match s.split_once(sep) { Some((k, v)) => (k.trim(), v.trim().to_string()), None => (s.trim(), secret_line(&format!("{}: ", s.trim()))?.trim().to_string()) };
        if v.is_empty() && !s.contains(sep) { bail!("no value given for {k}"); }
        Ok((k.to_string(), v))
    }).collect()
}

/// Whether a command changes the account list and holds its lock from start to end: refused before it changes a file or a
/// key beside it. The others only read it, or take the lock themselves once they have what they wait for (the user, a
/// download, a sign-in): one held meanwhile would have every other change refused.
fn changes_list(cmd: &Cmd) -> bool {
    match cmd {
        Cmd::Remove { .. } | Cmd::Sync { .. } | Cmd::Import { .. } | Cmd::Init { .. } | Cmd::Settings { value: Some(_), .. } | Cmd::Restore { preview: false, .. } => true,
        Cmd::Projects { cmd } => !matches!(cmd, ProjectCmd::List { .. }),
        Cmd::Mcp { cmd } => !matches!(cmd, McpCmd::List { .. } | McpCmd::Add { .. }),
        Cmd::Skills { cmd } => !matches!(cmd, SkillCmd::List { .. } | SkillCmd::Install { .. } | SkillCmd::Check),
        Cmd::Prompts { cmd } => !matches!(cmd, PromptCmd::List { .. } | PromptCmd::Show { .. }),
        Cmd::Provider { cmd } => matches!(cmd, ProviderCmd::Remove { .. }),
        Cmd::Route { cmd } => !matches!(cmd, RouteCmd::List { .. }),
        _ => false,
    }
}

/// The `hrm run` this command was typed under: by the process tree, else by `HRM_RUN` (a program between them ended).
fn caller(ctx: &Ctx) -> Option<String> { hrm_core::links::run_above(ctx).or_else(|| std::env::var(hrm_core::hooks::RUN_VAR).ok()) }

fn real_main(cli: Cli) -> Result<i32> {
    match &cli.cmd {
        Cmd::Reply { run, text } => { let ctx = Ctx::open()?; hrm_core::mail::mcp::own_terminal_only(&ctx, caller(&ctx).as_deref(), run, true)?; return hrm_core::terminal::reply(&hrm_core::ctx::data_dir(), run, text).map(|_| 0) }
        Cmd::Stop { run } => { let ctx = Ctx::open()?; hrm_core::mail::mcp::own_terminal_only(&ctx, caller(&ctx).as_deref(), run, false)?; return hrm_core::terminal::stop(&hrm_core::ctx::data_dir(), run).map(|_| 0) }
        #[cfg(windows)]
        Cmd::TerminalShim { argv } => return hrm_core::terminal::run_shim(argv),
        _ => {}
    }
    #[cfg(windows)]
    if let Cmd::Path { cmd } = cli.cmd {
        let exe = std::env::current_exe()?;
        hrm_core::cli_path::windows::set(exe.parent().context("find install folder")?, matches!(cmd, PathCmd::Add))?;
        return Ok(0);
    }
    let ctx = Ctx::open()?;
    // runs as long as its session: no lock, no first-run setup
    if matches!(cli.cmd, Cmd::Mcp { cmd: McpCmd::Serve }) { return hrm_core::mail::mcp::serve(&ctx).map(|_| 0); }
    let _reg_lock = changes_list(&cli.cmd).then(|| ctx.lock_registry_to_change()).transpose()?;
    if !matches!(cli.cmd, Cmd::Init { .. } | Cmd::Run { .. }) {
        // a list busy for that long is there already: what is left to set up waits for the next command
        if let Ok(_l) = ctx.lock_registry_to_change() {
            if let Err(e) = hrm_core::import::first_run(&ctx) { eprintln!("first-run setup: {e:#}"); }
        }
    }
    match cli.cmd {
        #[cfg(windows)]
        Cmd::Path { .. } => unreachable!(),
        Cmd::List { j, refresh } => {
            if refresh { service::import_usage(&ctx)?; }
            let views = service::list_views(&ctx)?;
            if j.json { return print_json(&views).map(|_| 0); }
            println!("{:<24} {:<12} {:<14} {:>8} {:>8} {:>9} {:>5}  CREDITS / RESETS", "ACCOUNT", "TOOL", "PLAN", "5-HOUR", "WEEK", "TOKENS 7D", "OPEN");
            for v in views {
                let tier = |id: &str| v.quota.as_ref().and_then(|q| q.tier(id)).map(|t| format!("{:.0}%", t.used)).unwrap_or_else(|| "-".into());
                let plan = v.identity.plan.clone().unwrap_or_else(|| if v.identity.logged_in { "?".into() } else { "not logged in".into() });
                // a long plan (OpenCode lists every signed-in provider) is cut to its column
                let notes = quota_notes(&v.harness, v.kind, v.quota.as_ref(), ctx.settings.quota_max_age_minutes);
                println!("{:<24} {:<12} {:<14} {:>8} {:>8} {:>9} {:>5}  {}", v.name, v.harness_label, hrm_core::util::truncate(&plan, 13), tier("session"), tier("week"), fmt_tokens(v.tokens_7d), v.running.len(), notes);
            }
        }
        Cmd::Show { name, j } => {
            let reg = ctx.registry()?;
            let v = service::profile_view(&ctx, reg.get(&name)?);
            if j.json { return print_json(&v).map(|_| 0); }
            println!("{} ({}, {})", v.name, v.harness_label, if v.main { "main profile" } else { "profile" });
            println!("  folder     {}", v.home);
            println!("  logged in  {}", if v.identity.logged_in { v.identity.email.clone().unwrap_or_else(|| "yes".into()) } else { "no".into() });
            if let Some(p) = &v.identity.plan { println!("  plan       {p}"); }
            if let Some(o) = &v.identity.org { println!("  org        {o}"); }
            if v.email_mismatch { println!("  warning    logged in as a different email than {}", v.expected_email.clone().unwrap_or_default()); }
            if let Some(q) = &v.quota {
                for t in &q.tiers { println!("  {:<10} {:>3.0}%  resets {}", t.label.chars().take(10).collect::<String>(), t.used, fmt_reset(t.resets_at)); }
            }
            println!("  tokens 7d  {}  ({} sessions)", fmt_tokens(v.tokens_7d), v.sessions_7d);
            for r in &v.running { println!("  open       pid {} {}", r.pid, r.cwd.clone().unwrap_or_default()); }
        }
        Cmd::Add { name, harness: h, api_key, route, connection, email, base_url, model, intro, no_login, j } => {
            let kind = if route.is_some() || !connection.is_empty() { Kind::Routed } else if api_key { Kind::ApiKey } else { Kind::Subscription };
            let key = if kind == Kind::ApiKey { Some(secret_input("API key: ")?) } else { None };
            let v = service::add_profile(&ctx, AddRequest { name: name.clone(), harness: h, kind, email, api_key: key, base_url, model, route, connections: connection, new_connections: vec![], intro, main: false })?;
            if j.json { print_json(&v)?; } else { println!("Added {} ({}) at {}", v.name, v.harness_label, v.home); }
            if kind == Kind::Subscription && !no_login {
                return login(&ctx, &name);
            }
        }
        Cmd::Login { name } => return login(&ctx, &name),
        Cmd::Remove { name, delete_home } => {
            service::remove_profile(&ctx, &name, delete_home)?;
            println!("Removed {name}{}", if delete_home { " and its folder" } else { "" });
        }
        Cmd::Run { name, args } => {
            // a session switched to this account at the other's limit says so before the tool draws
            if let Some(note) = hrm_core::switch::note_for(&ctx, &name, &args) { eprintln!("Harness Manager: {note}"); }
            let mut spec = service::launch_spec(&ctx, &name, &args)?;
            let reg = ctx.registry()?;
            if let Ok(dir) = std::env::current_dir() { hrm_core::harness::claude::Claude.carry_trust(&ctx, reg.get(&name)?, &dir); hrm_core::harness::grok::carry_trust(&ctx, reg.get(&name)?, &dir); }
            let run = hrm_core::hooks::start_run(&ctx, reg.get(&name)?, &mut spec.env_set);
            let switched = run.as_deref().and_then(|r| hrm_core::switch::watch(&ctx, r, reg.get(&name).ok()?, &args));
            // a DeepSeek Harness web server: its address and token are kept, and its session's state is read (`run_web`)
            let code = match (run.as_deref(), reg.get(&name)) {
                (Some(r), Ok(p)) if p.harness == "dsh" && hrm_core::harness::dsh::serves_web(&spec) => hrm_core::harness::dsh::run_web(&ctx, p, &spec, r),
                _ => spec.run_session(&ctx, run.as_deref()),
            };
            if let Some(r) = run { hrm_core::hooks::end_run(&ctx, &r); }
            // the tool has left the terminal: what happened at its limit, where the session was
            for line in switched.iter().flat_map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).clone()) { eprintln!("Harness Manager: {line}"); }
            return code;
        }
        Cmd::Reply { .. } | Cmd::Stop { .. } => unreachable!("answered before the first-run setup"),
        #[cfg(windows)]
        Cmd::TerminalShim { .. } => unreachable!("answered before opening the context"),
        Cmd::Hook { .. } => unreachable!("answered in main"),
        Cmd::Start { name, cwd, args } => {
            service::start(&ctx, &name, cwd, &args)?;
            println!("Opened a terminal for {name}");
        }
        Cmd::Code { folder, claude, codex, closed, j } => {
            let r = hrm_core::vscode::open(&ctx, &folder, claude, codex, closed)?;
            let opened = r["state"] == "opened";
            if j.json { return print_json(&r).map(|_| if opened { 0 } else { 1 }); }
            let dir = r["folder"].as_str().unwrap_or_default();
            if r["state"] == "already_open" { anyhow::bail!("{dir} may already be open in VS Code, and an open window cannot change accounts. Close it, then add --closed"); }
            if !opened { anyhow::bail!("no VS Code window with these accounts was seen for {dir}. If the folder was already open, close its window and try again"); }
            let who = |tool: &str| r[tool].as_str().unwrap_or("the main account").to_string();
            println!("Opened {dir} in VS Code (Claude Code: {}, Codex: {})", who("claude"), who("codex"));
        }
        Cmd::Key { cmd } => match cmd {
            KeyCmd::Set { name } => {
                let k = secret_input(&format!("API key for {name}: "))?;
                service::set_api_key(&ctx, &name, &k)?;
                println!("Saved the key for {name}");
            }
            KeyCmd::Delete { name } => {
                service::delete_api_key(&ctx, &name)?;
                println!("Deleted the key for {name}");
            }
        },
        Cmd::Usage { days, profile, j } => {
            service::import_usage(&ctx)?;
            let s = service::usage_summary(&ctx, days, profile.as_deref())?;
            if j.json { return print_json(&s).map(|_| 0); }
            print!("{:<24}", "ACCOUNT");
            for d in &s.days { print!(" {:>8}", &d[5..]); }
            println!(" {:>9}", "TOTAL");
            for (p, v) in &s.by_profile {
                print!("{p:<24}");
                for x in v { print!(" {:>8}", fmt_tokens(*x)); }
                println!(" {:>9}", fmt_tokens(v.iter().sum()));
            }
            println!("Total {} tokens (input + output), cache reads {}", fmt_tokens(s.total), fmt_tokens(s.cache_read));
        }
        Cmd::Overview { days, harness, j } => {
            service::import_usage(&ctx)?;
            let o = service::overview(&ctx, days, harness.as_deref(), None)?;
            if j.json { return print_json(&o).map(|_| 0); }
            let money = |c: Option<f64>| c.map(|c| format!("${c:.2}")).unwrap_or_else(|| "-".into());
            println!("Cost (API list prices)  {}", money(o.cost));
            println!("Requests                {}", o.requests);
            println!("Tokens processed        {}", fmt_tokens(o.tokens));
            println!("Cache hit rate          {:.1}%", o.cache_hit_rate * 100.0);
            println!("Today                   {} · {} tokens", money(o.today_cost), fmt_tokens(o.today_tokens));
        }
        Cmd::Requests { days, harness, limit, j } => {
            service::import_usage(&ctx)?;
            let (total, rows) = service::request_log(&ctx, days, harness.as_deref(), limit, 0)?;
            if j.json { return print_json(&serde_json::json!({"total": total, "rows": rows})).map(|_| 0); }
            for r in rows {
                let t = chrono::DateTime::from_timestamp_millis(r.ts).map(|d| d.with_timezone(&chrono::Local).format("%m-%d %H:%M:%S").to_string()).unwrap_or_default();
                println!("{t}  {:<9} {:<22} {:<26} {:>9} {:>8} {:>8} {:>9}", r.harness, r.profile, r.model, r.cost.map(|c| format!("${c:.4}")).unwrap_or_else(|| "-".into()), r.input, r.output, r.cache_read);
            }
            println!("{total} requests in total");
        }
        Cmd::Quota { name, live, j } => {
            let reg = ctx.registry()?;
            let p = reg.get(&name)?;
            // Codex's limits are the reading its usage import kept: read what its logs gained first
            if !live && p.harness == "codex" { if let Err(e) = harness::of(p).import_usage(&ctx, p) { eprintln!("usage import: {e:#}"); } }
            let q = if live { Some(service::quota_live(&ctx, &name)?) } else { harness::of(p).quota(&ctx, p) };
            if j.json { return print_json(&q).map(|_| 0); }
            let notes = quota_notes(&p.harness, p.kind, q.as_ref(), ctx.settings.quota_max_age_minutes);
            match q {
                Some(q) if !q.tiers.is_empty() => for t in q.tiers { println!("{:<16} {:>3.0}%  resets {}", t.label, t.used, fmt_reset(t.resets_at)) },
                _ => println!("No limits known yet for {name}"),
            }
            if !notes.is_empty() { println!("{notes}"); }
        }
        Cmd::Sessions { group, harness: h, profile, days, search, text, open, project, tag, j } => {
            fresh_index(&ctx)?;
            let f = SessionFilter { harness: h, profile, days, query: search, text: text.then_some(true), open: open.then_some(true), project, tag, ..Default::default() };
            let groups = service::grouped_sessions(&ctx, &f, &group)?;
            if j.json { return print_json(&groups).map(|_| 0); }
            for g in groups {
                println!("{}  {}  ({} sessions, {} tokens)", g.name, g.root, g.sessions.len(), fmt_tokens(g.tokens));
                for s in g.sessions {
                    let when = chrono::DateTime::from_timestamp_millis(s.last_active_at).map(|d| d.with_timezone(&chrono::Local).format("%b %d %H:%M").to_string()).unwrap_or_default();
                    println!("  {:<8} {:<22} {:<12} {}{}  {}", s.harness, s.profile, when, if s.open { "* " } else { "" }, hrm_core::util::truncate(&s.title, 60), s.id);
                }
            }
        }
        Cmd::Session { profile, id, j } => {
            let t = service::transcript(&ctx, &profile, &id)?;
            if j.json { return print_json(&t).map(|_| 0); }
            println!("# {}\n{} · {} · {}\n", t.meta.title, t.meta.harness, t.meta.profile, t.meta.cwd);
            for turn in t.turns {
                if !turn.prompt.is_empty() { println!("> {}\n", turn.prompt); }
                for s in &turn.steps {
                    if s.kind == "thinking" { println!("  * thinking"); continue; }
                    let mark = match s.status.as_str() { "error" => "x", "ok" => "+", _ => "-" };
                    println!("  {mark} {}({}) {}", s.tool, s.input, s.result);
                }
                for a in &turn.answer { println!("\n{a}\n"); }
            }
        }
        // `hrm tag project github.com/o/r release` or `hrm tag session work-max/abc123 release bugfix`
        Cmd::Tag { kind, key, tags } => {
            service::tag_set(&ctx, &kind, &key, &tags)?;
            println!("{} {key}: {}", kind, if tags.is_empty() { "no tags".into() } else { tags.join(", ") });
        }
        Cmd::Link { child, parent } => { fresh_index(&ctx)?; service::session_link_set(&ctx, &child, &parent)?; println!("{child} is under {parent}"); }
        Cmd::Unlink { child } => { fresh_index(&ctx)?; service::session_link_clear(&ctx, &child)?; println!("{child} stands on its own"); }
        Cmd::Tags { j } => {
            let list = ctx.db.tag_list()?;
            if j.json { return print_json(&list.iter().map(|(t, s, p)| serde_json::json!({"tag": t, "sessions": s, "projects": p})).collect::<Vec<_>>()).map(|_| 0); }
            for (t, s, p) in list { println!("{t:<24} {s:>4} sessions  {p:>3} projects"); }
        }
        Cmd::Resume { profile, id, cwd, as_account: Some(to) } => {
            let r = hrm_core::transcripts::resume_as(&ctx, &profile, &id, &to, cwd.as_deref(), None)?;
            println!("Resumed {id} as {to} in {}: {}", r["cwd"].as_str().unwrap_or(""), r["note"].as_str().unwrap_or(""));
        }
        Cmd::Resume { profile, id, cwd, as_account: None } => {
            service::resume(&ctx, &profile, &id, cwd)?;
            println!("Resumed {id} in a new terminal");
        }
        Cmd::Rename { profile, id, name } => {
            service::rename_session(&ctx, &profile, &id, &name)?;
            println!("Renamed {id}");
        }
        Cmd::Family { session, j } => {
            let a = hrm_core::mail::resolve(&ctx, &session)?;
            let f = hrm_core::mail::family(&ctx, &a.key())?;
            if j.json { return print_json(&f).map(|_| 0); }
            for m in f["members"].as_array().into_iter().flatten() {
                let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
                let indent = "  ".repeat(m["depth"].as_u64().unwrap_or(0) as usize);
                let here = if m["here"] == true { String::new() } else { format!(" on {}", s("computer")) };
                println!("{indent}{}{} [{}{}] {}{here}{}", if m["you"] == true { "> " } else { "" }, s("key"), s("state"), if m["plan"] == true { ", plan mode" } else { "" }, hrm_core::util::truncate(&s("title"), 60),
                    if m["unread"].as_u64().unwrap_or(0) > 0 { format!(" ({} unread)", m["unread"]) } else { String::new() });
                if !s("reason").is_empty() { println!("{indent}    waiting: {}", s("reason")); }
                if let Some(r) = m["report"]["status"].as_str() { println!("{indent}    reported: {r}{}", m["report"]["milestone"].as_str().map(|x| format!(" ({x})")).unwrap_or_default()); }
                if !s("asked").is_empty() { println!("{indent}    asked: {}", hrm_core::util::truncate(&s("asked").replace('\n', " "), 120)); }
                if !s("answered").is_empty() { println!("{indent}    answered: {}", hrm_core::util::truncate(&s("answered").replace('\n', " "), 160)); }
            }
        }
        Cmd::Tell { session, text, j } => {
            // in the shell of a session Harness Manager runs, it is that session's message
            let m = hrm_core::mail::mcp::tell(&ctx, caller(&ctx).as_deref(), &session, &text)?;
            if j.json { return print_json(&m).map(|_| 0); }
            println!("{} {}{}{}", m.id, m.state, if m.route.is_empty() { String::new() } else { format!(" ({})", m.route) }, if m.note.is_empty() { String::new() } else { format!(": {}", m.note) });
            if m.state == "failed" { return Ok(1); }
        }
        Cmd::Mail { session, j } => {
            let key = session.map(|s| hrm_core::mail::resolve(&ctx, &s).map(|a| a.key())).transpose()?;
            let list = hrm_core::mail::list(&ctx, key.as_deref())?;
            if j.json { return print_json(&list).map(|_| 0); }
            if list.is_empty() { println!("no messages in the last day"); }
            for m in list {
                // acked: its session answered the sender
                println!("{} {:<9} {:<14} to {} from {}: {}", fmt_reset(Some(m.created)), if m.state == "acked" { "answered" } else { &m.state }, hrm_core::util::truncate(&m.route, 14), m.to,
                    if m.from_label.is_empty() { "you" } else { &m.from_label }, hrm_core::util::truncate(&m.text.replace('\n', " "), 80));
            }
        }
        Cmd::Projects { cmd } => match cmd {
            ProjectCmd::List { days, j } => {
                fresh_index(&ctx)?;
                let list = service::projects(&ctx, days, None)?;
                if j.json { return print_json(&list).map(|_| 0); }
                println!("{:<28} {:>5}  {:>10}  {:>10}  {}", "project", "sess", "tokens", "list $", "key");
                for p in list { println!("{:<28} {:>5}  {:>10}  {:>10}  {}{}", p.name, p.sessions, fmt_tokens(p.tokens), p.cost.map(|c| format!("{c:.2}")).unwrap_or_else(|| "-".into()), p.key, if p.live > 0 { format!("  ({} live)", p.live) } else { String::new() }); }
            }
            ProjectCmd::Rename { key, name } => { service::alias_project(&ctx, &key, Some(name), None)?; println!("Renamed"); }
            ProjectCmd::Merge { key, into } => { service::alias_project(&ctx, &key, None, Some(into))?; println!("Merged"); }
            ProjectCmd::Reset { key } => { service::alias_project(&ctx, &key, None, None)?; println!("Reset"); }
        },
        Cmd::Sync { relink, j } => {
            let reg = ctx.registry()?;
            let relinked = if relink { service::relink(&ctx)? } else { vec![] };
            let rep = items::sync(&ctx, &reg)?;
            if j.json { return print_json(&serde_json::json!({"relinked": relinked, "items": rep})).map(|_| 0); }
            for r in relinked { println!("relinked {r}"); }
            for w in &rep.written { println!("wrote    {w}"); }
            for w in &rep.removed { println!("removed  {w}"); }
            for w in &rep.conflicts { println!("conflict {w} (a different entry with that name exists; left alone)"); }
            for w in &rep.skipped { println!("skipped  {w}"); }
            println!("Accounts are in step.");
        }
        Cmd::Mcp { cmd } => return mcp(&ctx, cmd),
        Cmd::Skills { cmd } => return skills(&ctx, cmd),
        Cmd::Prompts { cmd } => return prompts(&ctx, cmd),
        Cmd::Provider { cmd } => {
            match cmd {
                ProviderCmd::List { j } => {
                    let reg = ctx.registry()?;
                    if j.json { return print_json(&reg.providers).map(|_| 0); }
                    for p in &reg.providers { println!("{:<16} {:<10} {}  [{}]", p.id, p.format, p.base_url, p.models.join(", ")); }
                    // presets not added yet, with the command that adds them
                    for p in hrm_core::registry::provider_presets().into_iter().filter(|p| !reg.providers.iter().any(|q| q.id == p.id)) {
                        println!("{:<16} {:<10} {}  [{}]  preset: hrm provider add {} --base-url {} --format {} --models {}", p.id, p.format, p.base_url, p.models.join(", "), p.id, p.base_url, p.format, p.models.join(","));
                    }
                }
                ProviderCmd::Add { id, base_url, format, models, name, no_test, no_key } => {
                    // checked before the key is asked for
                    service::provider_check(&id, &format, &base_url)?;
                    let key = if no_key { None } else { Some(secret_input(&format!("Key for {id}: "))?) };
                    let p = Provider { name: name.unwrap_or_else(|| id.clone()), id: id.clone(), base_url, format, models, no_key };
                    if !no_test { println!("{}", service::provider_test(&p, key.as_deref()).context("not added (add --no-test to save it anyway)")?); }
                    // only now, after the prompt and the test, and before its key is saved
                    let _l = ctx.lock_registry_to_change()?;
                    service::provider_add(&ctx, p, key.as_deref())?;
                    println!("Added provider {id}");
                }
                ProviderCmd::Test { id } => {
                    let p = ctx.registry()?.providers.into_iter().find(|p| p.id == id).with_context(|| format!("no provider '{id}'"))?;
                    println!("{}", service::provider_test(&p, None)?);
                }
                ProviderCmd::Remove { id } => {
                    service::provider_remove(&ctx, &id)?;
                    println!("Removed provider {id}");
                }
            }
        }
        Cmd::Route { cmd } => {
            match cmd {
                RouteCmd::List { j } => {
                    let reg = ctx.registry()?;
                    if j.json { return print_json(&reg.routes).map(|_| 0); }
                    for r in &reg.routes { println!("{:<16} {:<10} {}", r.id, r.mode, r.providers.join(" → ")); }
                }
                RouteCmd::Add { id, mode, providers, default } => {
                    service::route_add(&ctx, Route { id: id.clone(), mode, providers, default_provider: default, auto: false })?;
                    println!("Added route {id}");
                }
                RouteCmd::Remove { id } => { service::route_remove(&ctx, &id)?; println!("Removed route {id}"); }
            }
        }
        Cmd::Router { cmd } => return router_cmd::run(&ctx, cmd),
        Cmd::Import { path, j } => {
            let rep = service::import_powershell(&ctx, path)?;
            if j.json { return print_json(&rep).map(|_| 0); }
            println!("Imported {} accounts and {} keys", rep.accounts.len(), rep.keys.len());
            for s in rep.skipped { println!("  skipped {s}"); }
        }
        Cmd::Init { j } => {
            let rep = service::detect(&ctx)?;
            if j.json { return print_json(&rep).map(|_| 0); }
            println!("Main profiles added: {}", if rep.main_profiles.is_empty() { "none".into() } else { rep.main_profiles.join(", ") });
        }
        Cmd::Harnesses { j } => {
            let hs = service::harnesses();
            if j.json { return print_json(&hs).map(|_| 0); }
            for h in hs { println!("{:<10} {:<12} {}", h.id, h.label, if h.installed { "installed" } else { "not installed" }); }
        }
        Cmd::Settings { key, value } => {
            let v = serde_json::to_value(&ctx.settings)?;
            match (key, value) {
                (None, _) => println!("{}", serde_json::to_string_pretty(&v)?),
                (Some(k), None) => println!("{}", v.get(&k).context("no such setting")?),
                (Some(k), Some(val)) => {
                    // JSON, so true, 30 and ["codex"] are a switch, a number and a list; a text setting takes the words as typed
                    let json = if v[&k].is_string() { None } else { serde_json::from_str(&val).ok() };
                    service::settings_set(&ctx, &k, json.unwrap_or_else(|| serde_json::json!(val)))?;
                    println!("{k} = {val}");
                }
            }
        }
        Cmd::Open => {
            let app = hrm_core::cli_path::desktop_exe(&ctx)?;
            let mut c = std::process::Command::new(&app);
            #[cfg(windows)]
            let started = hrm_core::launch::spawn_apart(&mut c, 0);
            #[cfg(not(windows))]
            let started = c.spawn();
            started.with_context(|| format!("start {}", app.display()))?;
        }
        Cmd::Phones { cmd } => return phones(ctx, cmd),
        Cmd::Computers { cmd } => {
            let now = matches!(cmd, ComputersCmd::Now { .. });
            let (st, j) = match cmd {
                ComputersCmd::Status { j } => (hrm_core::journal::status(&ctx)?, j),
                ComputersCmd::Now { j } => (hrm_core::journal::round(&ctx)?, j),
                ComputersCmd::Set { name, mode, folder, transcripts, presence, direct, port, j } => {
                    let args = serde_json::json!({"device_name": name, "sync_mode": mode, "sync_folder": folder.map(|f| f.display().to_string()),
                        "sync_transcripts": on_off(&transcripts)?, "sync_presence": on_off(&presence)?, "direct_connection": on_off(&direct)?, "listen_port": port});
                    let st = service::computers_round(&service::computers_set(&ctx, &args)?)?;
                    if !j.json && st["folder_sealed"]["on"] == true { new_ring(&ctx, &st)?; }
                    (st, j)
                }
                ComputersCmd::Encrypt { j } => {
                    hrm_core::sync::sealed::turn_on(&ctx)?;
                    let st = hrm_core::journal::round(&ctx)?;
                    if !j.json {
                        match st["folder_sealed"]["left"].as_i64() {
                            Some(0) => println!("the sync folder is encrypted"),
                            n => println!("the sync folder is encrypted from now on; {} files are still to do, by the next rounds", n.unwrap_or(0)),
                        }
                        new_ring(&ctx, &st)?;
                    }
                    (st, j)
                }
                ComputersCmd::Forget { id } => (hrm_core::sync::peer::forget(&ctx, &id)?, Json { json: false }),
                ComputersCmd::Remember { id } => (hrm_core::sync::peer::remember(&ctx, &id)?, Json { json: false }),
                ComputersCmd::Peers { j } => {
                    let st = hrm_core::journal::status(&ctx)?;
                    if j.json { return print_json(&st["peers"]).map(|_| 0); }
                    for p in st["peers"].as_array().into_iter().flatten() {
                        let how = if p["direct"] == true { if p["connected"] == true { format!("connected by {}", p["path"].as_str().unwrap_or("")) } else { "paired, not reached".into() } } else if p["transport"] == "hub" { "through the hub".into() } else { "folder only".into() };
                        println!("{:<24} {:<38} {:<24} address {}", p["name"].as_str().unwrap_or(""), p["id"].as_str().unwrap_or(""), how, p["address"].as_str().filter(|a| !a.is_empty()).unwrap_or("-"));
                    }
                    return Ok(0);
                }
                ComputersCmd::Pair { host } => {
                    hrm_core::sync::peer::may_pair(&ctx)?;
                    let (rt, ctx) = peers_runtime(ctx)?;
                    let v = rt.pair_start(&ctx, host.as_deref().filter(|h| !h.is_empty()))?;
                    println!("code     {}", v["code"].as_str().unwrap_or(""));
                    println!("host     {}", v["host_hint"].as_str().unwrap_or(""));
                    println!("waiting two minutes for the other computer to join");
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    let mut n = 0;
                    let code = loop {
                        match rt.pair_result() {
                            Some(Some(r)) if r["ok"] == true => { rt.tick(&ctx); println!("paired with {}", r["peer"]["name"].as_str().unwrap_or("")); break 0 }
                            Some(Some(r)) => { eprintln!("{}", r["error"].as_str().unwrap_or("the pairing ended")); break 1 }
                            None => { eprintln!("the code expired"); break 1 }
                            Some(None) => {}
                        }
                        if n % 20 == 0 { rt.tick(&ctx); }
                        n += 1;
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    };
                    rt.stop();
                    return Ok(code);
                }
                ComputersCmd::Join { code, host } => {
                    hrm_core::sync::peer::may_pair(&ctx)?;
                    let (rt, ctx) = peers_runtime(ctx)?;
                    let st = rt.pair_join(&ctx, &code, host.as_deref())?;
                    let name = st["peers"].as_array().into_iter().flatten().filter(|p| p["paired_at"].is_i64()).max_by_key(|p| p["paired_at"].as_i64()).and_then(|p| p["name"].as_str()).unwrap_or("");
                    println!("paired with {name}");
                    rt.stop();
                    return Ok(0);
                }
                ComputersCmd::Keys { cmd } => return keys_cmd(ctx, cmd),
                ComputersCmd::Accounts { cmd } => return accounts_cmd(ctx, cmd),
                ComputersCmd::Serve { seconds } => {
                    let (rt, ctx) = peers_runtime(ctx)?;
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
                    rt.tick(&ctx);
                    println!("listening on port {} for {seconds} s", hrm_core::Ctx::open_at(&ctx.data, &ctx.home)?.settings.listen_port);
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    while std::time::Instant::now() < until {
                        std::thread::sleep(std::time::Duration::from_secs(10).min(until.saturating_duration_since(std::time::Instant::now())));
                        rt.tick(&ctx);
                    }
                    rt.stop();
                    return Ok(0);
                }
            };
            // a round keeps its error in the status: `now` is the command that was asked for the round itself
            let code = i32::from(now && st["error"].is_string());
            if j.json { return print_json(&st).map(|_| code); }
            let t = &st["this"];
            println!("{}  ({})  mode {}{}", t["name"].as_str().unwrap_or(""), t["id"].as_str().unwrap_or(""), st["mode"].as_str().unwrap_or("off"),
                st["folder"].as_str().filter(|f| !f.is_empty()).map(|f| format!("  folder {f}")).unwrap_or_default());
            println!("  journal    {} entries, {} published", t["last_seq"], t["published_seq"]);
            if let Some(e) = st["error"].as_str() { println!("  last run   {}", e); } else if let Some(at) = st["last_run"].as_i64() { println!("  last run   {}", fmt_reset(Some(at))); }
            for p in st["peers"].as_array().into_iter().flatten() {
                println!("  {:<24} {:<8} {:<8} seen {}  applied {}/{}  {} running", p["name"].as_str().unwrap_or(""), p["os"].as_str().unwrap_or(""), p["app_version"].as_str().unwrap_or(""),
                    fmt_reset(p["last_seen"].as_i64()), p["applied_seq"], p["last_seq"], p["running"].as_array().map(|r| r.len()).unwrap_or(0));
                if p["gap"].is_object() { println!("    Part of this computer's history is missing here."); }
                match p["mail_held"].as_str() {
                    Some("unsigned") => println!("    Messages from it through the sync folder are not taken: its version does not sign them. Update Harness Manager there."),
                    Some("new") => println!("    Messages from it through the sync folder are not taken: it is new here. If it is yours, turn Take messages from your other computers off and on again, or pair the two."),
                    _ => {}
                }
            }
            return Ok(code);
        }
        Cmd::ResumeHere { session, cwd } => {
            let parts: Vec<&str> = session.splitn(4, '/').collect();
            let [computer, harness, profile, id] = parts[..] else { bail!("give <computer>/<tool>/<account>/<session id>") };
            // the computer by name or id
            let names = hrm_core::journal::device_names(&ctx);
            let device = names.iter().find(|(id, n)| *id == computer || n.eq_ignore_ascii_case(computer)).map(|(id, _)| id.clone()).with_context(|| format!("no computer named {computer}"))?;
            let r = hrm_core::transcripts::resume_here(&ctx, &device, harness, profile, id, cwd.as_deref(), None)?;
            println!("Resumed {id} from {computer} in {}: {}", r["cwd"].as_str().unwrap_or(""), r["note"].as_str().unwrap_or(""));
        }
        Cmd::Transcripts { j } => {
            let st = hrm_core::transcripts::status(&ctx)?;
            if j.json { return print_json(&st).map(|_| 0); }
            println!("carried {} ({:.1} MB of {} MB); from the other computers {} known, {} fetched", st["carried"], st["bytes"].as_f64().unwrap_or(0.0) / 1048576.0, st["cap_bytes"].as_i64().unwrap_or(0) / 1048576, st["remote"], st["fetched"]);
            for s in st["skipped"].as_array().into_iter().flatten() { println!("  skipped {}  {}", s["key"].as_str().unwrap_or(""), s["why"].as_str().unwrap_or("")); }
        }
        Cmd::Hub { cmd } => match cmd {
            HubCmd::Join { url, code, admin } => {
                let fresh = if let Some(code) = code {
                    let mut guest = hrm_core::sync::door::Guest::start(&ctx, &url, &code)?;
                    println!("waiting for the other computer");
                    let mut told = false;
                    loop {
                        match guest.step(&ctx)? {
                            hrm_core::sync::door::Step::Joined(fresh) => break *fresh,
                            hrm_core::sync::door::Step::Waiting(v) if !told && v["words"].is_array() => { told = true; println!("approve this computer there if it shows   {}", words(&v)); }
                            _ => {}
                        }
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    }
                } else {
                    let admin = match admin { Some(a) if !a.is_empty() => a, _ => secret_line("admin token: ")? };
                    hrm_core::sync::hub::join(&ctx, &url, &admin)?
                };
                hub_joined(&fresh)?;
            }
            HubCmd::StartOver => {
                eprintln!("This removes every computer, phone and everything stored on {}. What each computer already has stays on it.", ctx.settings.hub_url);
                hub_joined(&hrm_core::sync::hub::start_over(&ctx, &secret_line("admin token: ")?)?)?;
                println!("join each other computer again: hrm hub invite");
            }
            HubCmd::Invite => {
                let mut host = hrm_core::sync::door::Host::start(&ctx)?;
                let v = host.status();
                println!("code     {}\non the other computer: hrm hub join {} --code {}", v["code"].as_str().unwrap_or(""), ctx.settings.hub_url, v["code"].as_str().unwrap_or(""));
                loop {
                    let v = host.step(&ctx)?;
                    match v["state"].as_str() {
                        Some("waiting") => std::thread::sleep(std::time::Duration::from_secs(1)),
                        Some("confirm") => {
                            println!("{} ({}) wants to join. It should show   {}", v["computer"]["name"].as_str().unwrap_or(""), v["computer"]["os"].as_str().unwrap_or(""), words(&v));
                            if ask_yes("Approve it?", false)? { host.approve(&ctx)?; println!("approved"); return Ok(0); }
                            host.refuse(&ctx)?;
                            println!("rejected; it gets nothing");
                            return Ok(1);
                        }
                        _ => bail!("{}", v["error"].as_str().unwrap_or("the invitation is over")),
                    }
                }
            }
            HubCmd::Status { j } => {
                let st = hrm_core::sync::hub::status(&ctx);
                if j.json { return print_json(&st).map(|_| 0); }
                let n = st["devices"].as_i64().unwrap_or(0);
                println!("{}  {}", st["url"].as_str().filter(|u| !u.is_empty()).unwrap_or("no hub"), if st["joined"] == true { format!("joined, {n} {}", if n == 1 { "computer" } else { "computers" }) } else { "not joined".into() });
                if st["rejoin"] == true { println!("  {}: hrm hub join {} --code <code from another computer>", hrm_core::sync::hub::REJOIN, st["url"].as_str().unwrap_or("<url>")); }
                // a removal an earlier leave could not make or confirm, as JSON status gives it
                if let Some(owed) = st["leave_owed"].as_str() { println!("  left, but  {owed}"); }
                println!("  ring key   {}", if st["ring"] == true { "on this computer" } else { "missing: hrm ring enter" });
                println!("  last push  {}   last pull  {}   events {}", fmt_reset(st["last_push"].as_i64()), fmt_reset(st["last_pull"].as_i64()), if st["ws"] == true { "live" } else { "polling" });
                if let Some(e) = st["error"].as_str() { println!("  last run   {e}"); }
            }
            HubCmd::Leave => match hrm_core::sync::hub::leave(&ctx)? {
                (_, None) => println!("left the hub; what was merged from the other computers stays"),
                // syncing stopped here; the removal on the hub did not happen or is not confirmed (the text says which): not a success
                (_, Some(still)) => { eprintln!("stopped syncing through the hub on this computer.
{still}"); return Ok(1); }
            },
        },
        Cmd::Ring { cmd } => match cmd {
            RingCmd::Show => println!("{}", hrm_core::sync::hub::ring_show(&ctx)?),
            RingCmd::Enter { key } => {
                let key = match key { Some(k) => k, None => secret_line("recovery key: ")? };
                hrm_core::sync::hub::ring_enter(&ctx, &key)?;
                println!("the ring key is set{}", match ctx.settings.sync_mode.as_str() { "hub" => "; the next round reads the hub", "folder" => "; the next round reads the folder", _ => "" });
            }
        },
        Cmd::Secrets { cmd: SecretsCmd::Check { j } } => {
            let s = hrm_core::secrets::check()?;
            if j.json { return print_json(&s).map(|_| 0); }
            println!("Credentials on this computer are kept in {}.{}", s.name, s.reason.map(|r| format!(" No system credential store was reachable: {r}.")).unwrap_or_default());
            println!("A probe credential was written, read back and deleted.");
        }
        Cmd::Cleanup { dry_run, j } => {
            let s = hrm_core::sweep::sweep(&ctx, dry_run);
            if j.json { return print_json(&s).map(|_| 0); }
            for p in &s.what { println!("  {p}"); }
            for r in &s.repaired { println!("  put right: the skill {r}"); }
            println!("{} {} leftovers of interrupted operations ({:.1} MB).", if dry_run { "Would remove" } else { "Removed" }, s.files, s.bytes as f64 / 1_048_576.0);
        }
        Cmd::Backup { with_transcripts, no_transcripts, j } => {
            // the flag asks for them; without it the Include transcripts setting decides, as for the window's button
            let (b, with) = hrm_core::backup::create_now(&ctx, None, if no_transcripts { Some(false) } else { with_transcripts.then_some(true) })?;
            if j.json { return print_json(&b).map(|_| 0); }
            println!("Backed up: {} ({:.1} MB){}", b.name, b.size as f64 / 1_048_576.0, if with { ", with transcripts" } else { "" });
        }
        Cmd::Restore { source, adopt, preview, j } => {
            let src = hrm_core::restore::Source::of_path(&source)?;
            let v = if preview { hrm_core::restore::preview(&ctx, &src)? } else { hrm_core::restore::run(&ctx, &src, adopt)? };
            if j.json { return print_json(&v).map(|_| 0); }
            if preview {
                println!("{} requests, {} tokens, {} sessions, {} accounts with limit history, {} archived transcripts, newest {}", v["requests"], fmt_tokens(v["tokens"].as_i64().unwrap_or(0)), v["sessions"], v["accounts"], v["archived"], fmt_reset(v["newest"].as_i64()));
                for c in v["computers"].as_array().into_iter().flatten() { println!("  {:<24} {} requests, {} sessions", c["name"].as_str().unwrap_or(""), c["requests"], c["sessions"]); }
                if let Some(n) = v["this"]["name"].as_str() { println!("  {n} is this computer's name: --adopt continues as it"); }
            } else {
                println!("Restored: {} requests, {} sessions, {} limit readings, {} tags, {} computers, {} archived transcripts, {} accounts added{}", v["usage"], v["sessions"], v["quota"], v["tags"], v["peers"], v["archived"], v["profiles"],
                    if v["adopted"] == true { format!("; this computer continues as {}", v["device"]["name"].as_str().unwrap_or("")) } else { String::new() });
            }
            for u in v["unreadable"].as_array().into_iter().flatten() { println!("  Passed over: {}", u.as_str().unwrap_or("")); }
            if v["skipped"].as_u64().unwrap_or(0) > 0 { println!("  Passed over: {} lines that are not rows", v["skipped"]); }
        }
        Cmd::Index { cmd } => match cmd {
            IndexCmd::Status { j } => {
                let v = hrm_core::index::status(&ctx)?;
                if j.json { return print_json(&v).map(|_| 0); }
                println!("{} sessions of this computer in the index, {} from other computers, {} archived, {} projects", v["sessions"], v["remote"], v["archived"], v["projects"]);
                for t in v["tools"].as_array().into_iter().flatten() { println!("  {:<10} {:>6} sessions, last active {}", t["harness"].as_str().unwrap_or(""), t["sessions"], fmt_reset(t["last_active_at"].as_i64())); }
                println!("last full refresh: {}; watcher: {}", v["refreshed_at"].as_i64().map(|t| fmt_reset(Some(t))).unwrap_or_else(|| "never".into()), if v["watcher"] == true { "on" } else { "off (it runs in the app)" });
            }
            IndexCmd::Refresh { all, j } => {
                let r = if all { hrm_core::index::rebuild(&ctx)? } else { hrm_core::index::refresh(&ctx, hrm_core::index::Scope::All)? };
                if j.json { return print_json(&r).map(|_| 0); }
                println!("{} accounts, {} sessions: {} written, {} removed, {} ms", r.profiles, r.sessions, r.changed, r.removed, r.ms);
            }
        },
        Cmd::Archive { cmd } => {
            let (v, j) = match cmd {
                ArchiveCmd::Status { j } => (hrm_core::archive::status(&ctx)?, j),
                ArchiveCmd::Now { j } => (hrm_core::archive::archive_now(&ctx)?, j),
                ArchiveCmd::Preview { days, j } => {
                    let v = hrm_core::archive::preview(&ctx, days)?;
                    if j.json { return print_json(&v).map(|_| 0); }
                    for r in v["list"].as_array().into_iter().flatten() { println!("{:<14} {:<38} {:<11} {:>8.1} MB  {}", r["profile"].as_str().unwrap_or(""), r["id"].as_str().unwrap_or(""), fmt_reset(r["last_active_at"].as_i64()), r["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0, r["title"].as_str().unwrap_or("")); }
                    println!("{} {} older than {} days would move, freeing {:.1} MB in the tools' folders{}", v["sessions"], if v["sessions"] == 1 { "session" } else { "sessions" }, v["days"], v["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0,
                        if v["on"] == false { "; the archive is off: hrm settings archive_days <days> turns it on" } else if v["has_location"] == false { "; no archive location yet" } else { "" });
                    return Ok(0);
                }
                ArchiveCmd::List { j } => {
                    let list: Vec<_> = service::sessions(&ctx, &Default::default())?.into_iter().filter(|s| s.archived).collect();
                    if j.json { return print_json(&list).map(|_| 0); }
                    if list.is_empty() { println!("no archived sessions"); }
                    for s in &list { println!("{:<14} {:<38} {:<11} {}  {}", s.profile, s.id, fmt_reset(Some(s.last_active_at)), s.title, s.resumable.as_ref().and_then(|r| r.as_str()).map(|r| format!("({r})")).unwrap_or_default()); }
                    return Ok(0);
                }
                ArchiveCmd::Restore { profile, id, cwd, resume, j } => {
                    let v = hrm_core::archive::restore(&ctx, &profile, &id, cwd.as_deref(), resume)?;
                    if j.json { return print_json(&v).map(|_| 0); }
                    println!("Restored {id} of {profile} in {}{}", v["cwd"].as_str().unwrap_or(""), if resume { "; resumed in a new terminal" } else { "" });
                    if !resume { println!("resume it with: hrm run {profile} -- {}", v["args"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).collect::<Vec<_>>().join(" ")); }
                    return Ok(0);
                }
            };
            if j.json { return print_json(&v).map(|_| 0); }
            if v.get("locations").is_some() {
                println!("{} archived ({:.1} MB); sessions older than {} days{}", v["archived"], v["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0, v["days"], if v["days"] == 0 { " (never)" } else { "" });
                for l in v["locations"].as_array().into_iter().flatten() { println!("  {:<12} {} ({} sessions, {:.1} MB){}", l["kind"].as_str().unwrap_or(""), l["path"].as_str().unwrap_or(""), l["sessions"], l["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0, if l["on"] == false { ", off" } else { "" }); }
                if let Some(at) = v["last"]["at"].as_i64() { println!("  last run {}: {} moved", fmt_reset(Some(at)), v["last"]["archived"]); }
                for r in v["cleanup"].as_array().into_iter().flatten() {
                    println!("  warning: {} keeps sessions {} days (Claude Code's cleanupPeriodDays): {}", r["profile"].as_str().unwrap_or(""), r["keeps_days"], r["why"].as_str().unwrap_or(""));
                }
            } else {
                println!("{} {} moved to the archive ({:.1} MB){}", v["archived"], if v["archived"] == 1 { "session" } else { "sessions" }, v["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0, v["why"].as_str().map(|w| format!("; {w}")).unwrap_or_default());
                if v["failed"].as_u64().unwrap_or(0) > 0 { println!("{} could not be archived and stay where they are; the log says why", v["failed"]); }
            }
        }
    }
    Ok(0)
}

fn on_off(s: &Option<String>) -> Result<Option<bool>> {
    Ok(match s.as_deref() { None => None, Some("on") => Some(true), Some("off") => Some(false), Some(x) => bail!("'{x}' is not on or off") })
}

/// The grants a phone has, by name: "summaries, transcripts" or "none".
fn grants_text(g: &serde_json::Value) -> String {
    let on: Vec<&str> = ["summaries", "transcripts", "control"].into_iter().filter(|k| g[*k] == true).collect();
    if on.is_empty() { "none".into() } else { on.join(", ") }
}

/// A paired phone (not revoked) by its id or name.
fn phone_of(ctx: &Ctx, id_or_name: &str) -> Result<serde_json::Value> {
    let list = hrm_core::phones::list(ctx)?;
    let hit: Vec<&serde_json::Value> = list.as_array().into_iter().flatten()
        .filter(|p| p["revoked_at"].is_null() && (p["phone_id"] == id_or_name || p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(id_or_name)))).collect();
    match hit.as_slice() {
        [p] => Ok((*p).clone()),
        [] => bail!("no paired phone is called {id_or_name}"),
        _ => bail!("{id_or_name} names more than one phone; give its id"),
    }
}

/// The three words both computers show.
fn words(v: &serde_json::Value) -> String { v["words"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect::<Vec<_>>().join(" ") }

/// The first round on the hub this computer just joined, and the recovery key when it was made here.
fn hub_joined(fresh: &hrm_core::Ctx) -> Result<()> {
    let st = hrm_core::journal::round(fresh)?;
    let n = st["hub"]["devices"].as_i64().unwrap_or(1);
    println!("joined {} ({n} {})", fresh.settings.hub_url, if n == 1 { "computer" } else { "computers" });
    if let Some(e) = st["error"].as_str() { println!("  {e}"); }
    new_ring(fresh, &st)
}

/// The recovery key, once, on the computer that made it.
fn new_ring(ctx: &hrm_core::Ctx, st: &serde_json::Value) -> Result<()> {
    if st["hub"]["ring"] == true && st["hub"]["ring_shown"] == false {
        println!("recovery key   {}\nKeep it in your password manager: you need it if you lose all your computers.", hrm_core::sync::hub::ring_show(ctx)?);
    }
    Ok(())
}

/// A yes or no typed at the console; Enter (or no console) takes the default.
fn ask_yes(prompt: &str, default: bool) -> Result<bool> {
    use std::io::Write;
    print!("{prompt} [{}] ", if default { "Y/n" } else { "y/N" });
    std::io::stdout().flush()?;
    let mut l = String::new();
    std::io::stdin().read_line(&mut l)?;
    Ok(match l.trim().to_ascii_lowercase().as_str() { "y" | "yes" => true, "n" | "no" => false, _ => default })
}

/// A revocation's acknowledgement: true confirmed, false not (yet), null not used by this phone.
fn ack(v: &serde_json::Value) -> &'static str { match v.as_bool() { Some(true) => "confirmed", Some(false) => "not confirmed", None => "not used yet" } }

/// "481920" -> "481 920", as the dialog shows it.
fn fmt_code(c: &str) -> String {
    match c.len() {
        6 if c.is_ascii() => format!("{} {}", &c[..3], &c[3..]),
        // a hub invite: the hub's six digits, then the computer's secret
        14 if c.is_ascii() => format!("{} {}  {} {}", &c[..3], &c[3..6], &c[6..10], &c[10..]),
        _ => c.into(),
    }
}

fn phones(ctx: Ctx, cmd: PhonesCmd) -> Result<i32> {
    match cmd {
        PhonesCmd::List { j } => {
            let list = hrm_core::phones::list(&ctx)?;
            if j.json { return print_json(&list).map(|_| 0); }
            let rows = list.as_array().cloned().unwrap_or_default();
            if rows.is_empty() { println!("no phone is paired; `hrm phones pair` shows a code to scan"); }
            for p in &rows {
                let state = match p["revoked_at"].as_i64() { Some(at) => format!("revoked {}", fmt_reset(Some(at))), None => format!("seen {}", fmt_reset(p["last_seen"].as_i64())) };
                let acks = if p["acks"].is_object() { format!("  connection {}, hub {}, push {}", ack(&p["acks"]["connection"]), ack(&p["acks"]["hub"]), ack(&p["acks"]["push"])) } else { String::new() };
                println!("{:<24} {:<8} {:<7} {:<16} grants {}{acks}", p["name"].as_str().unwrap_or(""), p["platform"].as_str().unwrap_or(""), p["route"].as_str().unwrap_or("-"), state, grants_text(&p["grants"]));
            }
            Ok(0)
        }
        PhonesCmd::Grants { phone, summaries, transcripts, control, j } => {
            let p = phone_of(&ctx, &phone)?;
            let mut g = p["grants"].clone();
            for (k, v) in [("summaries", summaries), ("transcripts", transcripts), ("control", control)] {
                if let Some(b) = on_off(&v)? { g[k] = serde_json::json!(b); }
            }
            let row = hrm_core::phones::set_grants(&ctx, p["phone_id"].as_str().unwrap_or(""), &g)?;
            if j.json { return print_json(&row).map(|_| 0); }
            println!("{}  grants {}", row["name"].as_str().unwrap_or(""), grants_text(&row["grants"]));
            Ok(0)
        }
        PhonesCmd::Revoke { phone, j } => {
            let p = phone_of(&ctx, &phone)?;
            let r = hrm_core::phones::revoke(&ctx, p["phone_id"].as_str().unwrap_or(""))?;
            if j.json { return print_json(&r).map(|_| 0); }
            println!("revoked {}", p["name"].as_str().unwrap_or(""));
            println!("  connection  {}\n  hub         {}\n  push        {}", ack(&r["acks"]["connection"]), ack(&r["acks"]["hub"]), ack(&r["acks"]["push"]));
            Ok(0)
        }
        PhonesCmd::Pair { hub: true, .. } => phones_pair_hub(ctx),
        PhonesCmd::Pair { host, .. } => {
            use qrcode::render::unicode::Dense1x2;
            use std::io::Write;
            let (rt, ctx) = peers_runtime(ctx)?;
            let v = rt.phone_pair_start(&ctx, host.as_deref().filter(|h| !h.is_empty()))?;
            // light modules as blocks: on a dark console the code then prints dark on light, as a camera wants it
            println!("{}", qrcode::QrCode::new(v["qr"].as_str().unwrap_or(""))?.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).build());
            println!("code     {}", fmt_code(v["code"].as_str().unwrap_or("")));
            // to type on the phone with the code: the first address, then the others the QR code also carries
            let hosts: Vec<&str> = v["hosts"].as_array().into_iter().flatten().filter_map(|h| h.as_str()).collect();
            println!("address  {}", hosts.first().copied().unwrap_or(""));
            if hosts.len() > 1 { println!("or       {}", hosts[1..].join("   ")); }
            println!("On the phone: Harness Manager > Pair with a computer, then scan the code, or type the six digits and the address.");
            println!("waiting two minutes for the phone");
            let _ = std::io::stdout().flush();
            let mut n = 0;
            let code = loop {
                let st = rt.phone_pair_status().unwrap_or_default();
                match st["state"].as_str() {
                    Some("waiting") => {}
                    Some("confirm") => {
                        // the decision names the attempt whose words were printed
                        let attempt = st["attempt"].as_str().unwrap_or("");
                        let words: Vec<&str> = st["words"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect();
                        println!("\n{} ({}) wants access.", st["phone"]["name"].as_str().unwrap_or("A phone"), st["phone"]["platform"].as_str().unwrap_or("phone"));
                        println!("Check the phone shows the same words:   {}\n", words.join("   "));
                        let grants = serde_json::json!({
                            "summaries": ask_yes("Summaries: limits, usage, and that a request waits (not what it asks)?", true)?,
                            "transcripts": ask_yes("Transcripts: what sessions said and did, and what a request asks?", true)?,
                            "control": ask_yes("Control: answer requests (needs Transcripts too)?", false)?,
                        });
                        let r = if ask_yes("Do the words match? Approve this phone?", false)? { rt.phone_pair_approve(&ctx, attempt, &grants)? } else { rt.phone_pair_refuse(attempt)? };
                        if matches!(r["state"].as_str(), Some("paired" | "refused")) {
                            // the port stays open until the phone fetched the decision (it asks once a second)
                            print!("waiting for the phone to collect the answer... ");
                            let _ = std::io::stdout().flush();
                            println!("{}", if rt.phone_pair_end(attempt, std::time::Duration::from_secs(30))? { "done" } else { "it did not ask within 30 s; if the phone says it was not paired, pair again" });
                        }
                        match r["state"].as_str() {
                            Some("paired") => { println!("paired with {}  grants {}", r["phone"]["name"].as_str().unwrap_or("the phone"), grants_text(&grants)); break 0 }
                            Some("refused") => { println!("refused: the phone gets nothing from this computer"); break 1 }
                            _ => { eprintln!("{}", r["error"].as_str().unwrap_or("the pairing ended")); break 1 }
                        }
                    }
                    Some("paired") => { println!("paired with {}", st["phone"]["name"].as_str().unwrap_or("the phone")); break 0 }
                    Some("refused") => { println!("refused"); break 1 }
                    Some("failed") => { eprintln!("{}", st["error"].as_str().unwrap_or("the pairing failed")); break 1 }
                    _ => { eprintln!("the code expired"); break 1 }
                }
                if n % 20 == 0 { rt.tick(&ctx); }
                n += 1;
                std::thread::sleep(std::time::Duration::from_millis(500));
            };
            let _ = rt.phone_pair_cancel(v["attempt"].as_str().unwrap_or(""));
            rt.stop();
            Ok(code)
        }
    }
}

/// `hrm phones pair --hub`: an invite through the owner's hub. The phone it pairs reaches this computer directly
/// when it can, and its limits and requests through the hub when it cannot. The app, running, serves that mailbox.
fn phones_pair_hub(ctx: Ctx) -> Result<i32> {
    use qrcode::render::unicode::Dense1x2;
    // the app serves a phone's mailbox only while the hub is this computer's way to its other computers
    if ctx.settings.sync_mode != "hub" || hrm_core::sync::hub::token(&ctx).is_none() { bail!("this computer is on no hub; join one first (hrm hub join)"); }
    // experimental and off until chosen: asking for a hub invite is choosing it
    let ctx = std::sync::Arc::new(if ctx.settings.phones_via_hub { ctx } else { hrm_core::journal::configure(&ctx.data, &ctx.home, &serde_json::json!({"phones_via_hub": true}))? });
    let h = hrm_core::companion::mailbox::pair_start(ctx, std::sync::Arc::new(|_: &str, _| {}))?;
    let v = h.status();
    println!("{}", qrcode::QrCode::new(v["qr"].as_str().unwrap_or(""))?.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).build());
    println!("code     {}", fmt_code(v["code"].as_str().unwrap_or("")));
    println!("hub      {}", v["hub_url"].as_str().unwrap_or(""));
    println!("On the phone: Harness Manager > Connect through my hub, then scan the code, or type its fourteen digits and the hub's address.");
    println!("waiting ten minutes for the phone");
    let code = loop {
        let st = h.status();
        match st["state"].as_str() {
            Some("waiting") => {}
            Some("confirm") => {
                let words: Vec<&str> = st["words"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect();
                println!("\n{} ({}) wants access.", st["phone"]["name"].as_str().unwrap_or("A phone"), st["phone"]["platform"].as_str().unwrap_or("phone"));
                println!("Check the phone shows the same words:   {}\n", words.join("   "));
                let grants = serde_json::json!({
                    "summaries": ask_yes("Summaries: limits, usage, and that a request waits (not what it asks)?", true)?,
                    "transcripts": ask_yes("Transcripts: what sessions said and did, and what a request asks?", true)?,
                    "control": ask_yes("Control: answer requests (needs Transcripts too)?", false)?,
                });
                let r = if ask_yes("Do the words match? Approve this phone?", false)? { h.approve(serde_json::from_value(grants)?)? } else { h.refuse()? };
                // the invite stays until the phone read the decision from the hub
                let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
                while !h.ended() && std::time::Instant::now() < until { std::thread::sleep(std::time::Duration::from_millis(200)); }
                match r["state"].as_str() {
                    Some("paired") => { println!("paired with {} through the hub; keep the app running here so the phone gets its limits and requests", r["phone"]["name"].as_str().unwrap_or("the phone")); break 0 }
                    _ => { println!("refused: the phone gets nothing from this computer"); break 1 }
                }
            }
            Some("failed") => { eprintln!("{}", st["error"].as_str().unwrap_or("the pairing failed")); break 1 }
            _ => { eprintln!("the invite expired"); break 1 }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    h.cancel();
    Ok(code)
}

/// The direct connection's runtime for one CLI command, bound to every interface; the setting is turned on.
fn peers_runtime(ctx: Ctx) -> Result<(hrm_core::sync::peer::Runtime, std::sync::Arc<Ctx>)> {
    let ctx = if ctx.settings.direct_connection { ctx } else { hrm_core::journal::configure(&ctx.data, &ctx.home, &serde_json::json!({"direct_connection": true}))? };
    let rt = hrm_core::sync::peer::Runtime::new(std::net::Ipv4Addr::UNSPECIFIED.into(), std::sync::Arc::new(|_, _| {}))?;
    Ok((rt, std::sync::Arc::new(ctx)))
}

/// A sign-in, with its course on record for the app's dialog: this window can close before anyone reads it.
fn login(ctx: &Ctx, name: &str) -> Result<i32> {
    let p = ctx.registry()?.get(name)?.clone();
    service::login_mark(ctx, name, "waiting", "")?;
    let r = login_run(ctx, &p);
    let (state, why) = match &r { Ok(0) => ("done", String::new()), Ok(_) => ("failed", String::new()), Err(e) => ("failed", format!("{e:#}")) };
    // a login found while Antigravity still ran is there however Antigravity ended
    if service::login_state(ctx, name)["state"] != "done" { service::login_mark(ctx, name, state, &why)?; }
    r
}

/// Antigravity stays open at its prompt after its sign-in, and its window may just be closed: the login is filed as
/// soon as it is there.
fn run_agy_login(ctx: &Ctx, p: &hrm_core::Profile, spec: &hrm_core::launch::LaunchSpec) -> Result<i32> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let ended = AtomicBool::new(false);
    std::thread::scope(|s| {
        // elsewhere its login is its own, and not emptied before a sign-in: there is nothing to file, or to tell a new one by
        s.spawn(|| while cfg!(windows) && !ended.load(Ordering::Relaxed) {
            if harness::agy::Agy.signed_in() && harness::agy::Agy.finish_login(ctx, p).unwrap_or(false) && service::login_mark(ctx, &p.name, "done", "").is_ok() { return; }
            std::thread::sleep(std::time::Duration::from_millis(500));
        });
        let code = spec.run();
        ended.store(true, Ordering::Relaxed);
        code
    })
}

fn login_run(ctx: &Ctx, p: &hrm_core::Profile) -> Result<i32> {
    let name = p.name.as_str();
    let h = harness::of(p);
    h.prepare(ctx, p)?;
    let code = if p.harness == "agy" {
        harness::agy::Agy.prepare_login(ctx)?;
        harness::agy::Agy.starting(ctx)?;
        let code = run_agy_login(ctx, p, &h.login(ctx, p)?)?;
        if !harness::agy::Agy.finish_login(ctx, p)? {
            eprintln!("Antigravity did not save a login; run `hrm login {name}` again.");
            return Ok(1);
        }
        code
    } else { h.login(ctx, p)?.run()? };
    let id = h.identity(ctx, p);
    if id.logged_in {
        println!("{name} is logged in{}", id.email.map(|e| format!(" as {e}")).unwrap_or_default());
        if let (Some(want), Some(got)) = (&p.email, &h.identity(ctx, p).email) {
            if !want.eq_ignore_ascii_case(got) { eprintln!("warning: you entered {want} but logged in as {got}"); }
        }
        return Ok(code);
    }
    eprintln!("{name} is not logged in");
    // the tool can end well with its sign-in left unfinished
    Ok(if code == 0 { 1 } else { code })
}

fn targets_for(reg: &hrm_core::Registry, kind: &str, item: &str) -> String {
    let t: Vec<String> = reg.targets.iter().filter(|t| t.kind == kind && t.item == item).map(|t| match &t.profile { Some(p) => format!("{}:{p}", t.harness), None => t.harness.clone() }).collect();
    if t.is_empty() { "off".into() } else { t.join(", ") }
}

fn mcp(ctx: &Ctx, cmd: McpCmd) -> Result<i32> {
    let mut reg = ctx.registry()?;
    match cmd {
        McpCmd::List { j, show_values } => {
            let mut servers = serde_json::to_value(&reg.mcp)?;
            if !show_values {
                for s in servers.as_array_mut().into_iter().flatten() {
                    for k in ["env", "headers"] { for v in s[k].as_object_mut().into_iter().flatten().map(|(_, v)| v) { *v = serde_json::json!(v.as_str().is_some_and(|v| !v.is_empty())); } }
                }
            }
            if j.json { return print_json(&serde_json::json!({"servers": servers, "targets": reg.targets.iter().filter(|t| t.kind == "mcp").collect::<Vec<_>>()})).map(|_| 0); }
            for s in &reg.mcp { println!("{:<20} {:<6} {:<40} {}", s.name, s.transport, s.command.clone().or(s.url.clone()).unwrap_or_default(), targets_for(&reg, "mcp", &s.name)); }
            return Ok(0);
        }
        McpCmd::Add { name, command, args, url, transport, env, headers } => {
            // a name the list has is replaced, where the window refuses it and offers Edit: a script gives a server again to change it
            let rep = service::mcp_save(ctx, McpServer { name: name.clone(), transport, command, args, env: parse_pairs(&env, '=')?, url, headers: parse_pairs(&headers, ':')?, ..Default::default() }, true, None)?;
            println!("Added {name}. Enable it with `hrm mcp enable {name} <tool>`.");
            return Ok(sync_notes(rep));
        }
        McpCmd::Remove { name } => { let rep = service::item_remove(ctx, "mcp", &name)?; println!("Removed {name}"); return Ok(sync_notes(rep)); }
        McpCmd::Enable { name, harness: h, profile } => { items::set_target(&mut reg, "mcp", &name, &h, profile.as_deref(), true)?; }
        McpCmd::Disable { name, harness: h, profile } => { items::set_target(&mut reg, "mcp", &name, &h, profile.as_deref(), false)?; }
        McpCmd::Import { harness: h } => {
            let (added, kept) = items::import_mcp(ctx, &mut reg, &h)?;
            println!("Imported {} server(s): {}", added.len(), added.join(", "));
            if !kept.is_empty() { println!("Left alone, the library has a different server with that name: {}", kept.join(", ")); }
        }
        McpCmd::Serve => unreachable!("answered before the lock"),
    }
    ctx.save_registry(&reg)?;
    Ok(sync_notes(items::sync(ctx, &reg)?))
}

/// What a sync after an MCP change could not write, on stderr.
fn sync_notes(rep: items::SyncReport) -> i32 {
    for c in rep.conflicts { eprintln!("conflict: {c} (a different entry with that name exists; left alone)"); }
    for s in rep.skipped { eprintln!("skipped: {s}"); }
    0
}

fn skills(ctx: &Ctx, cmd: SkillCmd) -> Result<i32> {
    let mut reg = ctx.registry()?;
    match cmd {
        SkillCmd::List { j } => {
            if j.json { return print_json(&serde_json::json!({"skills": reg.skills, "targets": reg.targets.iter().filter(|t| t.kind == "skill").collect::<Vec<_>>()})).map(|_| 0); }
            for s in &reg.skills { println!("{:<24} {:<50} {}", s.name, hrm_core::util::truncate(&s.source, 50), targets_for(&reg, "skill", &s.name)); }
            return Ok(0);
        }
        // no tool is ticked here, where the window's Install into ticks them: `hrm skills enable` does that
        SkillCmd::Install { source, name } => { let (s, rep) = service::skill_install(ctx, &source, name.as_deref(), &[])?; println!("Installed {}", s.name); return Ok(skill_notes(rep?)); }
        SkillCmd::Remove { name } => {
            service::item_remove(ctx, "skill", &name)?;
            println!("Removed {name}");
            return Ok(0);
        }
        SkillCmd::Enable { name, harness: h, profile } => { items::set_target(&mut reg, "skill", &name, &h, profile.as_deref(), true)?; }
        SkillCmd::Disable { name, harness: h, profile } => { items::set_target(&mut reg, "skill", &name, &h, profile.as_deref(), false)?; }
        SkillCmd::Import { harness: h } => {
            let (a, kept, rep) = service::skill_import(ctx, &h)?;
            println!("Imported {} skill(s): {}", a.len(), a.join(", "));
            if !kept.is_empty() { println!("Left alone, a different skill with that name is already installed: {}", kept.join(", ")); }
            return Ok(skill_notes(rep));
        }
        SkillCmd::Check => {
            for (n, upd) in items::check_skill_updates(ctx, &reg) { println!("{n:<24} {}", match upd { Some(true) => "update available", Some(false) => "up to date", None => "could not check (source not reachable)" }); }
            return Ok(0);
        }
    }
    ctx.save_registry(&reg)?;
    Ok(skill_notes(items::sync(ctx, &reg)?))
}

/// What a sync after a skill change left alone, on stderr.
fn skill_notes(rep: items::SyncReport) -> i32 {
    for c in rep.conflicts { eprintln!("conflict: {c}"); }
    0
}

fn prompts(ctx: &Ctx, cmd: PromptCmd) -> Result<i32> {
    let mut reg = ctx.registry()?;
    match cmd {
        PromptCmd::List { j } => {
            if j.json { return print_json(&reg.prompts).map(|_| 0); }
            for p in &reg.prompts { println!("{:<18} {:<10} {:<4} {}", p.id, p.harness, if p.enabled { "on" } else { "" }, p.title); }
            return Ok(0);
        }
        PromptCmd::Add { harness: h, title, file } => { let id = items::add_prompt(&mut reg, &h, &title, &std::fs::read_to_string(file)?)?; println!("Added {id}"); }
        PromptCmd::Enable { id } => { items::enable_prompt(ctx, &mut reg, &id)?; println!("Enabled {id}"); }
        PromptCmd::Show { id } => { std::println!("{}", reg.prompts.iter().find(|p| p.id == id).context("no such prompt")?.body); return Ok(0); }
    }
    ctx.save_registry(&reg)?;
    Ok(0)
}

/// The CLI has no background walk: the index is refreshed first when it is older than the app's refresh interval.
fn fresh_index(ctx: &Ctx) -> Result<()> { hrm_core::index::refresh_if_older(ctx, ctx.settings.refresh_minutes.max(1) as i64 * 60_000) }
