//! Starting a harness as a profile: in this console (`hrm run`) or in a new terminal window.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use serde::Serialize;

use crate::util::which;

/// Everything needed to start a harness for one profile. Secrets go in `env_set` only inside the
/// `hrm run` process, never on a command line.
#[derive(Clone, Default)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env_set: Vec<(String, String)>,
    pub env_unset: Vec<String>,
    /// The tool is answered at its own prompts, read from its screen: it runs in a terminal of Harness Manager's
    /// where there is one (Windows), whatever `own_terminal` says.
    pub screen: bool,
}

impl LaunchSpec {
    pub fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        for k in &self.env_unset {
            c.env_remove(k);
        }
        for (k, v) in &self.env_set {
            c.env(k, v);
        }
        c
    }

    /// An npm `.cmd` shim only runs `node <script>`: run that directly. Windows refuses a batch file an
    /// argument with a line break and caps its command line at 8191 characters. False when it is no such shim.
    pub fn unwrap_npm_shim(&mut self) -> bool {
        let Some(dir) = self.program.parent().filter(|_| is_batch(&self.program)) else { return false };
        let Ok(text) = std::fs::read_to_string(&self.program) else { return false };
        // npm's cmd-shim ends with: "%_prog%"  "%dp0%\node_modules\<pkg>\bin\<script>.js" %*
        let Some(rel) = text.rsplit_once("\"%dp0%\\").and_then(|(_, r)| r.split_once('"')).map(|(p, _)| p) else { return false };
        let script = dir.join(rel);
        let local = dir.join("node.exe");
        let Some(node) = local.is_file().then_some(local).or_else(|| which("node")) else { return false };
        if !script.is_file() { return false; }
        self.args.insert(0, script.display().to_string());
        self.program = node;
        true
    }

    /// Run in this console and return the exit code. Ctrl+C belongs to the child.
    pub fn run(&self) -> Result<i32> {
        ignore_ctrl_c();
        let status = self.command().stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit())
            .status().with_context(|| format!("start {}", self.program.display()))?;
        Ok(status.code().unwrap_or(1))
    }

    /// Opt-in launch from `hrm run`. Sign-in and other callers keep using the inherited console.
    pub fn run_session(&self, ctx: &crate::Ctx, run: Option<&str>) -> Result<i32> {
        #[cfg(windows)]
        if let Some(run) = run.filter(|_| ctx.settings.own_terminal || (self.screen && std::io::IsTerminal::is_terminal(&std::io::stdin()) && std::io::IsTerminal::is_terminal(&std::io::stdout()))) {
            return crate::terminal::run(ctx, run, self);
        }
        // Other platforms continue using the inherited terminal.
        let _ = (ctx, run);
        self.run()
    }
}

/// A `.cmd` or `.bat` file, which Windows runs through cmd.exe.
pub fn is_batch(p: &Path) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("cmd") || s.eq_ignore_ascii_case("bat"))
}

#[cfg(windows)]
pub(crate) fn ignore_ctrl_c() {
    // The harness handles Ctrl+C itself; hrm must stay alive until it exits.
    unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 1) };
}
#[cfg(not(windows))]
pub(crate) fn ignore_ctrl_c() {}

/// Resolve a harness binary: `HRM_BIN_<ID>` (tests point this at the fake harness), else PATH, else the folders its installers use.
pub fn resolve_program(harness_id: &str, default_name: &str) -> Result<PathBuf> {
    let var = format!("HRM_BIN_{}", harness_id.to_ascii_uppercase());
    if let Some(p) = crate::testenv::var(&var) {
        return Ok(PathBuf::from(p));
    }
    match which(default_name).or_else(|| crate::apps::installed_off_path(harness_id, default_name)) {
        Some(p) => Ok(p),
        None => bail!("{default_name} is not installed or not on PATH"),
    }
}

/// The `hrm` executable that terminals run: `HRM_EXE`, else `hrm.exe` next to the current executable.
pub fn hrm_exe() -> PathBuf {
    if let Some(p) = crate::testenv::var("HRM_EXE") {
        return PathBuf::from(p);
    }
    let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("hrm"));
    let name = if cfg!(windows) { "hrm.exe" } else { "hrm" };
    if me.file_name().map(|n| n == name).unwrap_or(false) {
        return me;
    }
    let sibling = me.with_file_name(name);
    if sibling.exists() { sibling } else { which("hrm").unwrap_or_else(|| PathBuf::from(name)) }
}

#[derive(Serialize)]
struct Recorded<'a> {
    title: &'a str,
    args: &'a [String],
    cwd: Option<&'a Path>,
}

/// The 8.3 form of an existing path (`C:\Users\me\AppData\Local\HARNES~1\hrm.exe`), which has no spaces;
/// the path itself when it has no spaces or the drive keeps no short names.
pub fn short_path(p: &Path) -> PathBuf {
    #[cfg(windows)]
    if p.to_string_lossy().contains(' ') {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut buf = vec![0u16; 1024];
        let n = unsafe { GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n > 0 && n < buf.len() {
            let short = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
            if !short.to_string_lossy().contains(' ') { return short; }
        }
    }
    p.to_path_buf()
}

/// Open a new terminal window running `hrm <args>`. `terminal` is "wt" or "console".
/// `HRM_TERMINAL_LOG` records the request instead (end-to-end tests).
pub fn open_terminal(terminal: &str, title: &str, hrm_args: &[String], cwd: Option<&Path>) -> Result<()> {
    if let Some(log) = crate::testenv::var("HRM_TERMINAL_LOG") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log)?;
        writeln!(f, "{}", serde_json::to_string(&Recorded { title, args: hrm_args, cwd })?)?;
        return Ok(());
    }
    // Windows Terminal re-reads the command line and can lose the quotes around a path with a space
    // (the installed `...\Harness Manager\hrm.exe`), then looks for `...\Harness`: give it the short form
    let hrm = short_path(&hrm_exe());
    // a new console opens in Windows Terminal by itself when it is Windows' default terminal, with our exact
    // arguments; wt.exe re-parses its command line and sometimes runs "hrm.exe run x" as one file name
    if terminal == "wt" && !wt_is_default_terminal() {
        if let Some(wt) = which("wt") {
            let mut c = Command::new(wt);
            let esc = |s: &str| s.replace(';', "\\;");
            c.args(["-w", "new", "new-tab", "--title", &esc(title)]);
            if let Some(d) = cwd {
                c.arg("-d").arg(esc(&d.display().to_string()));
            }
            c.arg(&hrm).args(hrm_args.iter().map(|a| a.replace(';', "\\;")));
            #[cfg(windows)]
            spawn_apart(&mut c, 0).context("start Windows Terminal")?;
            #[cfg(not(windows))]
            c.spawn().context("start Windows Terminal")?;
            return Ok(());
        }
    }
    new_console(&hrm, hrm_args, cwd)
}

/// Start `c` outside the job of a session that owns its terminal: typed in that session, `hrm start` would otherwise
/// open a window that ends with it. A job of another program can refuse that; then `c` starts inside it.
#[cfg(windows)]
pub fn spawn_apart(c: &mut Command, flags: u32) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    c.creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB).spawn().or_else(|_| c.creation_flags(flags).spawn())
}

#[cfg(windows)]
fn new_console(hrm: &Path, args: &[String], cwd: Option<&Path>) -> Result<()> {
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    let mut c = Command::new(hrm);
    c.args(args);
    // not the app's own folder (System32 when Explorer starts it): the home folder, as a terminal profile would
    if let Some(d) = cwd.map(Path::to_path_buf).or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from)) {
        c.current_dir(d);
    }
    spawn_apart(&mut c, CREATE_NEW_CONSOLE).context("open a console window")?;
    Ok(())
}

/// Windows 11's "Default terminal application" is Windows Terminal (Settings > System > For developers > Terminal).
#[cfg(windows)]
pub fn wt_is_default_terminal() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut buf = [0u16; 64];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w(r"Console\%%Startup").as_ptr(), w("DelegationTerminal").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    } == 0;
    // the GUIDs of Windows Terminal and Windows Terminal Preview; {00000000-...} means "let Windows decide" (conhost)
    let v = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]).to_ascii_uppercase();
    ok && (v == "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}" || v == "{86633F1F-6454-40EC-89CE-DA4EBA977EE2}")
}
#[cfg(not(windows))]
pub fn wt_is_default_terminal() -> bool { false }

#[cfg(not(windows))]
fn new_console(hrm: &Path, args: &[String], cwd: Option<&Path>) -> Result<()> {
    let run = std::iter::once(hrm.to_string_lossy().into_owned()).chain(args.iter().cloned()).map(|a| sh_quote(&a)).collect::<Vec<_>>().join(" ");
    let cd = cwd.or(std::env::var_os("HOME").as_deref().map(Path::new)).map(|d| format!("cd {} && ", sh_quote(&d.to_string_lossy()))).unwrap_or_default();
    shell_window(&format!("{cd}exec {run}"))
}

/// `s` as one word for sh.
#[cfg(not(windows))]
pub fn sh_quote(s: &str) -> String { format!("'{}'", s.replace('\'', r"'\''")) }

/// A new terminal window running a sh command line. On macOS, Terminal.app opens a `.command` file it is given
/// (no Automation permission needed); the file removes itself when it starts.
#[cfg(target_os = "macos")]
pub fn shell_window(line: &str) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let f = std::env::temp_dir().join(format!("hrm-{}-{}.command", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::write(&f, format!("#!/bin/bash\nrm -f \"$0\"\n{line}\n"))?;
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o700))?;
    Command::new("open").args(["-a", "Terminal"]).arg(&f).spawn().context("open Terminal")?;
    Ok(())
}
#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn shell_window(line: &str) -> Result<()> {
    Command::new("x-terminal-emulator").args(["-e", "bash", "-c", line]).spawn().context("open a terminal")?;
    Ok(())
}

/// The Windows sign-in entry that starts Harness Manager in the tray (HKCU\...\Run). Tests point
/// HRM_AUTOSTART_KEY at a key of their own.
#[cfg(windows)]
pub mod autostart {
    use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
    const VALUE: &str = "HarnessManager";
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
    fn key() -> String { crate::testenv::var("HRM_AUTOSTART_KEY").unwrap_or_else(|| r"Software\Microsoft\Windows\CurrentVersion\Run".into()) }

    /// The command Windows runs at sign-in, if the entry is there.
    pub fn get() -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, w(&key()).as_ptr(), w(VALUE).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) } == 0;
        ok.then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    }

    /// On: start `exe --tray` at sign-in. Off: remove the entry.
    pub fn set(on: bool, exe: &std::path::Path) -> anyhow::Result<()> {
        let r = if on {
            let cmd = w(&format!("\"{}\" --tray", exe.display()));
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, w(&key()).as_ptr(), w(VALUE).as_ptr(), REG_SZ, cmd.as_ptr().cast(), (cmd.len() * 2) as u32) }
        } else {
            let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, w(&key()).as_ptr(), w(VALUE).as_ptr()) };
            if r == 2 { 0 } else { r } // already gone
        };
        if r != 0 { anyhow::bail!("could not change the sign-in entry (error {r})"); }
        Ok(())
    }
}

/// shortcut: launch at sign-in is Windows-only; add a LaunchAgent / XDG autostart entry when macOS or Linux is supported.
#[cfg(not(windows))]
pub mod autostart {
    pub fn get() -> Option<String> { None }
    pub fn set(_on: bool, _exe: &std::path::Path) -> anyhow::Result<()> {
        anyhow::bail!("launch at sign-in is only available on Windows for now")
    }
}

#[cfg(all(test, not(windows)))]
mod unix_tests {
    #[test]
    fn unix_sh_quote_keeps_spaces_and_quotes_in_one_word() {
        let q = super::sh_quote("/Applications/Harness Manager.app/it's");
        let out = std::process::Command::new("sh").args(["-c", &format!("printf %s {q}")]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "/Applications/Harness Manager.app/it's");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)] // npm writes .cmd shims on Windows only
    fn npm_shim_runs_its_script_with_node() {
        let d = tempfile::tempdir().unwrap();
        let script = d.path().join(r"node_modules/@openai/codex/bin/codex.js");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, "").unwrap();
        std::fs::write(d.path().join("node.exe"), "").unwrap();
        let shim = d.path().join("codex.cmd");
        std::fs::write(&shim, "@ECHO off\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n").unwrap();
        let mut s = LaunchSpec { program: shim.clone(), args: vec!["queue".into(), "a\nb".into()], ..Default::default() };
        assert!(s.unwrap_npm_shim());
        assert_eq!(s.program, d.path().join("node.exe"));
        assert!(Path::new(&s.args[0]).is_file(), "{:?}", s.args);
        assert_eq!(&s.args[1..], ["queue", "a\nb"]);

        // another batch file, or a program that is not one, is left alone
        std::fs::write(&shim, "@echo off\r\n\"%~dp0codex.exe\" %*\r\n").unwrap();
        let mut s = LaunchSpec { program: shim, ..Default::default() };
        assert!(!s.unwrap_npm_shim());
        let mut s = LaunchSpec { program: d.path().join("codex.exe"), ..Default::default() };
        assert!(!s.unwrap_npm_shim());
    }
}
