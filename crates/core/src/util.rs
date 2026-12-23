use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

/// Write via a temp file in the same folder and rename, so readers never see half a file. On unix a file that is
/// there keeps its mode, and one that is a symbolic link stays one: the file it leads to is written.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> { write_file(&link_target(path)?, bytes, 0o666, true) }

/// `write_atomic` for a config that can hold a login or an MCP server's secret values: a new one is made for its
/// owner alone (mode 0600). One that is there keeps the mode its tool or its owner gave it.
pub fn write_atomic_config(path: &Path, bytes: &[u8]) -> Result<()> { write_file(&link_target(path)?, bytes, 0o600, true) }

/// `write_atomic` for a key or a token kept as a file: on unix the file is its owner's alone (mode 0600) from the
/// moment it exists. On Windows it is a plain file, under the user's own profile.
pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> Result<()> { write_file(&link_target(path)?, bytes, 0o600, false) }

// replaces a link: what it led to may be another program's file
#[cfg(target_os = "linux")]
pub(crate) fn write_atomic_executable(path: &Path, bytes: &[u8]) -> Result<()> { write_file(path, bytes, 0o755, false) }

/// Where a write to `path` belongs: the end of its symbolic links (a dotfiles setup), also when nothing is there yet.
#[cfg(unix)]
fn link_target(path: &Path) -> Result<PathBuf> {
    let mut p = path.to_path_buf();
    for _ in 0..40 {
        let Ok(to) = std::fs::read_link(&p) else { return Ok(p) };
        p = p.parent().unwrap_or(Path::new("")).join(to); // an absolute target takes the place of the whole path
    }
    bail!("{} is a symbolic link that leads back to itself", path.display())
}
#[cfg(not(unix))]
fn link_target(path: &Path) -> Result<PathBuf> { Ok(path.to_path_buf()) }

/// A folder for its owner alone, made when it is not there: on unix its mode is 0700, also when an earlier version
/// made it for every user to enter. On Windows it is a plain folder, under the user's own profile.
pub fn private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // a file system without modes, or a folder of another user: it stays as it is
        if std::fs::metadata(dir).is_ok_and(|m| m.permissions().mode() & 0o077 != 0) { let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)); }
    }
    Ok(())
}

/// A key file an earlier version wrote for every user to read, made its owner's alone; nothing to do on Windows.
pub fn make_private(path: &Path) {
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)); }
    #[cfg(not(unix))]
    let _ = path;
}

/// `mode` is a new file's, on unix; with `keep`, a file that is there keeps its own.
fn write_file(path: &Path, bytes: &[u8], mode: u32, keep: bool) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // pid plus a counter: two threads of one process never share a temp file
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("hrm-tmp-{}-{n}", std::process::id()));
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    let kept = { use std::os::unix::fs::PermissionsExt; std::fs::metadata(path).ok().filter(|_| keep).map(|m| m.permissions().mode() & 0o777) };
    #[cfg(unix)]
    { std::os::unix::fs::OpenOptionsExt::mode(&mut o, kept.unwrap_or(mode)); }
    #[cfg(not(unix))]
    let _ = (mode, keep);
    let mut f = o.open(&tmp).with_context(|| format!("create {}", tmp.display()))?;
    // the umask took bits off the kept mode: put back (where that is refused, the file is only narrower)
    #[cfg(unix)]
    if let Some(m) = kept { use std::os::unix::fs::PermissionsExt; let _ = f.set_permissions(std::fs::Permissions::from_mode(m)); }
    let written = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = written.with_context(|| format!("write {}", tmp.display())).and_then(|_| {
        std::fs::rename(&tmp, path).with_context(|| format!("replace {}", path.display()))
    }) {
        let _ = std::fs::remove_file(&tmp); // no stray temp files after a failed save
        return Err(e);
    }
    Ok(())
}

/// What a reader gives, when it is no more than `max` bytes: what another computer sends is refused by the length
/// it declares (when it declares one), and never read past the cap, so nothing larger than this app sends is held.
pub fn read_capped(r: impl std::io::Read, declared: Option<u64>, max: u64, what: &str) -> Result<Vec<u8>> {
    use std::io::Read as _;
    let mut b = vec![];
    if declared.is_some_and(|n| n > max) || r.take(max + 1).read_to_end(&mut b)? as u64 > max { bail!("{what} is over {} MB; not taken", max >> 20); }
    Ok(b)
}

/// An HTTP answer's body through `read_capped`.
pub fn body_capped(r: reqwest::blocking::Response, max: u64, what: &str) -> Result<Vec<u8>> {
    let declared = r.content_length();
    read_capped(r, declared, max, what)
}

/// A file's text, or "" when it does not exist. Any other failure (locked, not yet downloaded by OneDrive)
/// is an error, so callers never mistake an unreadable file for an empty one and write over it.
pub fn read_or_empty(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("could not read {}; left unchanged", path.display())),
    }
}

/// A system-wide named mutex shared by every Harness Manager process (and thread); released on drop.
/// Re-taking it on a thread that already holds it does not block. Off Windows it is a locked file. The second
/// field: whether this thread holds it, which it does not after the 10 s wait ran out; the third marks that wait.
pub struct NamedLock(#[cfg(windows)] windows_sys::Win32::Foundation::HANDLE, #[cfg(not(windows))] Option<(std::fs::File, String)>, bool, #[allow(dead_code)] Option<Missed>);

// the names this thread waited for in vain and goes on without
thread_local! { static MISSED: std::cell::RefCell<Vec<String>> = Default::default(); }
struct Missed(String);
impl Missed {
    fn mark(name: &str) -> Missed { MISSED.with(|m| m.borrow_mut().push(name.into())); Missed(name.into()) }
}
impl Drop for Missed {
    fn drop(&mut self) { let _ = MISSED.try_with(|m| { let mut m = m.borrow_mut(); if let Some(i) = m.iter().rposition(|n| *n == self.0) { m.remove(i); } }); }
}

// the names this thread holds: a file lock taken twice through two handles would wait for itself
#[cfg(not(windows))]
thread_local! { static HELD: std::cell::RefCell<std::collections::HashSet<String>> = Default::default(); }

impl NamedLock {
    pub fn take(name: &str) -> NamedLock {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
            let w: Vec<u16> = format!(r"Local\HarnessManager-{name}").encode_utf16().chain(std::iter::once(0)).collect();
            let h = unsafe { CreateMutexW(std::ptr::null(), 0, w.as_ptr()) };
            // shortcut: after 10 s we go on without the lock rather than hang; a holder that slow is stuck
            // held when the wait ended with the mutex (0), also one its last holder left without releasing (0x80)
            let got = if h.is_null() { u32::MAX } else { unsafe { WaitForSingleObject(h, 10_000) } };
            NamedLock(h, matches!(got, 0 | 0x80), (got == 0x102).then(|| Missed::mark(name)))
        }
        // an advisory lock on a file in /tmp, never the temp folder TMPDIR names: that differs between processes of one
        // user (a nix-shell, a sandbox, the macOS app), and two files would be no lock. Closing the file (the drop)
        // releases it, and so does the end of a process that held it
        #[cfg(not(windows))]
        {
            if !HELD.with(|h| h.borrow_mut().insert(name.to_string())) { return NamedLock(None, true, None); }
            let path = Path::new("/tmp").join(format!("HarnessManager-{name}.lock"));
            // shortcut: on a shared /tmp every user locks the same file (another user's opens for reading, which is
            // enough), so two users wait for each other, 10 s at most; a folder per user if that ever shows
            let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path).or_else(|_| std::fs::File::open(&path)).ok();
            let (mut held, mut busy) = (false, false);
            if let Some(f) = &file {
                // the same 10 s as on Windows, then on without the lock
                let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
                loop {
                    match f.try_lock() {
                        Err(std::fs::TryLockError::WouldBlock) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(20)),
                        r => { (held, busy) = (r.is_ok(), matches!(r, Err(std::fs::TryLockError::WouldBlock))); break; }
                    }
                }
            }
            NamedLock(file.map(|f| (f, name.to_string())).or_else(|| { HELD.with(|h| h.borrow_mut().remove(name)); None }), held, busy.then(|| Missed::mark(name)))
        }
    }
}

impl NamedLock {
    /// Whether the lock was taken: what must not run beside another holder asks, the rest goes on as before.
    pub fn held(&self) -> bool { self.1 }

    /// This thread goes on without the lock `name`, because another holder kept it past the wait: what it read since
    /// may be old by now, so it must not write that back. (A lock that cannot be made at all is not counted.)
    pub fn missed(name: &str) -> bool { MISSED.with(|m| m.borrow().iter().any(|n| n == name)) }
}

#[cfg(not(windows))]
impl Drop for NamedLock {
    fn drop(&mut self) {
        if let Some((_, name)) = &self.0 { HELD.with(|h| h.borrow_mut().remove(name)); }
    }
}

#[cfg(windows)]
impl Drop for NamedLock {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        if !self.0.is_null() { unsafe { if self.1 { ReleaseMutex(self.0); } CloseHandle(self.0); } }
    }
}

pub fn read_json(path: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn now_ms() -> i64 { chrono::Utc::now().timestamp_millis() }

/// The start of a window `hours` long ending now; 0 hours is today, since this computer's local midnight.
pub fn since_hours(hours: i64) -> i64 {
    if hours > 0 { return now_ms() - hours * 3_600_000; }
    today_start()
}

/// When today began on this computer's clock.
pub fn today_start() -> i64 { day_start(chrono::Local::now().date_naive(), |t| t.and_local_timezone(chrono::Local)).unwrap_or_else(now_ms) }

/// The first moment of `day`: where the clocks go forward at midnight there is no 00:00, and the day begins later.
fn day_start<T: chrono::TimeZone>(day: chrono::NaiveDate, local: impl Fn(chrono::NaiveDateTime) -> chrono::LocalResult<chrono::DateTime<T>>) -> Option<i64> {
    (0..=12).find_map(|q| local(day.and_hms_opt(q / 4, q % 4 * 15, 0)?).earliest()).map(|t| t.timestamp_millis())
}


/// A random id in the UUID v4 form, from the system's random source.
pub fn uuid4() -> String {
    let h = crate::service::random_token();
    let mut b: Vec<u8> = hex::decode(&h[..32]).unwrap_or_default();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let x = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &x[..8], &x[8..12], &x[12..16], &x[16..20], &x[20..])
}

/// This computer's name, as the OS knows it.
pub fn hostname() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok().filter(|s| !s.trim().is_empty())
        .or_else(|| std::process::Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "this computer".into())
}

/// The SHA-256 of `bytes`, as hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(bytes))
}

/// Find an executable on PATH, honouring PATHEXT on Windows (claude, codex and opencode are `.cmd` shims).
pub fn which(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    which_on(name, &std::env::var_os("PATH")?)
}

pub(crate) fn which_on(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').map(|e| e.to_ascii_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    // an empty or relative entry would search the current folder, where a downloaded project can put a program
    for dir in std::env::split_paths(path).filter(|d| d.is_absolute()) {
        for ext in &exts {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// A Mac app started from the Dock or Finder gets launchd's PATH (`/usr/bin:/bin:...`), not the one the user's
/// shell sets up, so tools installed by npm, Homebrew or their own installers are not found, and neither is the
/// node they run on. Take the login shell's PATH, then the usual install folders, once at startup.
#[cfg(not(windows))]
pub fn adopt_shell_path() {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(p) = terminal_path() { dirs.extend(std::env::split_paths(&p)); }
    if let Some(p) = std::env::var_os("PATH") { dirs.extend(std::env::split_paths(&p)); }
    if let Some(h) = &home {
        dirs.extend([".local/bin", ".npm-global/bin", ".bun/bin", ".opencode/bin", ".volta/bin"].map(|d| h.join(d)));
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| !d.as_os_str().is_empty() && seen.insert(d.clone()));
    if let Ok(p) = std::env::join_paths(dirs) { std::env::set_var("PATH", p); }
}

#[cfg(not(windows))]
pub(crate) fn terminal_path() -> Option<std::ffi::OsString> {
    // A desktop app can add its own tool folders below. Don't pass that augmented PATH to the login shell.
    static INHERITED: std::sync::OnceLock<Option<std::ffi::OsString>> = std::sync::OnceLock::new();
    let inherited = INHERITED.get_or_init(|| std::env::var_os("PATH"));
    login_shell_path(inherited.as_deref()).map(Into::into).or_else(|| inherited.clone())
}

/// PATH as the user's shell has it. Interactive too: nvm and most PATH lines live in .zshrc or .bashrc.
#[cfg(not(windows))]
fn login_shell_path(inherited: Option<&std::ffi::OsStr>) -> Option<String> {
    use std::io::Read;
    const MARK: &str = "__HRM_PATH__";
    let shell = std::env::var("SHELL").unwrap_or_else(|_| if cfg!(target_os = "macos") { "/bin/zsh".into() } else { "/bin/sh".into() });
    let mut cmd = std::process::Command::new(shell);
    if let Some(path) = inherited { cmd.env("PATH", path); } else { cmd.env_remove("PATH"); }
    let mut child = cmd.args(["-ilc", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    // read beside the wait, up to the second mark: a profile that prints much would fill the pipe and never end, and
    // a helper it starts in the background keeps the pipe open after the shell ends
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut out, mut buf) = (Vec::new(), [0u8; 4096]);
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            out.extend_from_slice(&buf[..n]);
            if out.windows(MARK.len()).filter(|w| *w == MARK.as_bytes()).count() >= 2 { break; }
        }
        let _ = tx.send(String::from_utf8_lossy(&out).into_owned());
    });
    // a shell profile that waits for something must not stop the app from starting: 5 s in all
    let out = rx.recv_timeout(std::time::Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    out.ok()?.split(MARK).nth(1).filter(|p| !p.is_empty()).map(String::from)
}

/// CON, NUL, COM1 ... name devices on Windows, not files or folders.
fn device_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    matches!(l.as_str(), "con" | "prn" | "aux" | "nul")
        || (l.len() == 4 && (l.starts_with("com") || l.starts_with("lpt")) && l.as_bytes()[3].is_ascii_digit() && l.as_bytes()[3] != b'0')
}

/// Valid profile and item names: letters, digits, `-` and `_`, as they also become folder names.
pub fn valid_name(name: &str) -> bool {
    !device_name(name) && !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A name another computer sent, before it becomes part of a path or an argument here: ASCII letters, digits,
/// `-`, `_` and `.`, up to 128 of them, not starting with `-` (an option) or `.` (a parent folder, a hidden file),
/// and no device. No separator, drive or stream is made of these, on any system.
pub fn safe_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && !s.starts_with(['-', '.']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !device_name(s.split('.').next().unwrap_or(""))
}

pub fn file_sig(path: &Path) -> Option<(i64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let mtime = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    Some((mtime, m.len()))
}

/// Whether a file's time and size (`file_sig`; None: no such file) can stand for what was read of it: it was last
/// written over two seconds ago. A second write within the clock's step of the first moves neither (a database's log
/// is rewritten in place), so what is read of a file written just now is not remembered by them.
pub fn still(sig: Option<(i64, u64)>) -> bool { sig.is_none_or(|(mtime, _)| now_ms() - mtime > 2_000) }

/// `walk_files` with each file's modification time (ms) and size, taken from the directory listing: on Windows a
/// metadata call opens the file (half a millisecond each with the antivirus looking on), the listing is free.
pub fn walk_files_sig(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<(PathBuf, i64, u64)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk_files_sig(&p, keep, out),
            Ok(_) if keep(&p) => {
                if let Ok(m) = e.metadata() {
                    let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
                    out.push((p, mtime, m.len()));
                }
            }
            _ => {}
        }
    }
}

/// Collect files under `dir` whose name satisfies `keep`, recursively.
pub fn walk_files(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk_files(&p, keep, out),
            Ok(_) if keep(&p) => out.push(p),
            _ => {}
        }
    }
}

pub fn truncate(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) }
}

#[cfg(all(test, not(windows)))]
mod unix_tests {
    #[test]
    fn unix_shell_path_adds_the_install_folders_and_keeps_the_system_ones() {
        // as the Dock starts an app
        std::env::set_var("PATH", "/usr/bin:/bin");
        super::adopt_shell_path();
        let p = std::env::var("PATH").unwrap();
        let dirs: Vec<_> = p.split(':').collect();
        let home = std::env::var("HOME").unwrap();
        for d in ["/usr/bin", "/bin", "/opt/homebrew/bin", "/usr/local/bin", &format!("{home}/.local/bin")] {
            assert!(dirs.contains(&d), "{d} missing from {p}");
        }
        assert_eq!(dirs.len(), dirs.iter().collect::<std::collections::HashSet<_>>().len(), "no folder twice: {p}");
        // the login shell answered: whatever it adds (nvm, Homebrew, npm's prefix) comes first
        println!("PATH after: {p}");
    }

    #[test]
    fn unix_a_helper_the_shell_profile_leaves_running_does_not_hold_up_the_path() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let shell = t.path().join("sh");
        std::fs::write(&shell, "#!/bin/sh\nsleep 20 &\neval \"$2\"\n").unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        let was = std::env::var_os("SHELL");
        std::env::set_var("SHELL", &shell);
        let start = std::time::Instant::now();
        let p = super::login_shell_path(Some(std::ffi::OsStr::new("/usr/bin:/bin")));
        if let Some(w) = was { std::env::set_var("SHELL", w); }
        assert_eq!(p.as_deref(), Some("/usr/bin:/bin"));
        assert!(start.elapsed() < std::time::Duration::from_secs(5), "{:?}", start.elapsed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_or_relative_path_entry_never_finds_a_program_in_the_current_folder() {
        // the tests run in the crate's folder, where Cargo.toml is a file
        let sep = if cfg!(windows) { ";" } else { ":" };
        assert_eq!(which_on("Cargo.toml", std::ffi::OsStr::new(&format!("{sep}.{sep}"))), None);
    }

    #[test]
    fn a_day_without_a_midnight_begins_at_its_first_moment() {
        use chrono::{FixedOffset, LocalResult, NaiveDate, Timelike};
        let zone = FixedOffset::east_opt(3 * 3600).unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 4, 24).unwrap();
        let at = |h| day.and_hms_opt(h, 0, 0).unwrap().and_local_timezone(zone).unwrap().timestamp_millis();
        assert_eq!(day_start(day, |t| if t.hour() < 1 { LocalResult::None } else { t.and_local_timezone(zone) }), Some(at(1)), "the clocks went from 00:00 to 01:00");
        assert_eq!(day_start(day, |t| LocalResult::Ambiguous(t.and_local_timezone(zone).unwrap(), (t + chrono::Duration::hours(1)).and_local_timezone(zone).unwrap())), Some(at(0)), "the first of two midnights");
    }

    #[test]
    fn unix_a_named_lock_lets_one_thread_in_at_a_time_and_the_same_one_again() {
        let name = format!("test-{}", std::process::id());
        let (held, again) = (NamedLock::take(&name), NamedLock::take(&name));
        // the one file every process of this user finds, whatever its TMPDIR
        #[cfg(not(windows))]
        assert!(Path::new(&format!("/tmp/HarnessManager-{name}.lock")).exists());
        let (tx, rx) = std::sync::mpsc::channel();
        let other = { let name = name.clone(); std::thread::spawn(move || { let _l = NamedLock::take(&name); tx.send(()).unwrap(); }) };
        assert!(rx.recv_timeout(std::time::Duration::from_millis(400)).is_err(), "another thread waits while it is held");
        drop(again);
        drop(held);
        assert!(rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(), "and gets it once it is released");
        other.join().unwrap();
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(format!("/tmp/HarnessManager-{name}.lock"));
    }

    #[test]
    fn a_thread_that_waited_for_a_lock_in_vain_knows_it_until_it_lets_go() {
        let name = format!("test-missed-{}", std::process::id());
        let held = NamedLock::take(&name);
        assert!(!NamedLock::missed(&name));
        let other = { let name = name.clone(); std::thread::spawn(move || {
            let l = NamedLock::take(&name); // waits its 10 s
            let during = (l.held(), NamedLock::missed(&name));
            drop(l);
            (during, NamedLock::missed(&name))
        }) };
        assert_eq!(other.join().unwrap(), ((false, true), false));
        assert!(!NamedLock::missed(&name), "the holder is not the one that missed it");
        drop(held);
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(format!("/tmp/HarnessManager-{name}.lock"));
    }

    #[test]
    fn unix_a_key_kept_as_a_file_is_its_owners_alone() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("keys").join("device.key");
        write_atomic_private(&f, b"seed").unwrap();
        write_atomic_private(&f, b"seed again").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"seed again");
        assert_eq!(std::fs::read_dir(f.parent().unwrap()).unwrap().count(), 1, "no temp file is left");
        make_private(&f);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = || std::fs::metadata(&f).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(), 0o600);
            // one an earlier version wrote for every user to read
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
            make_private(&f);
            assert_eq!(mode(), 0o600);
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_a_config_keeps_its_mode_and_a_new_one_is_its_owners_alone() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let f = t.path().join("config.toml");
        std::fs::write(&f, "old").unwrap();
        for m in [0o600, 0o664] {
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(m)).unwrap();
            write_atomic(&f, b"new").unwrap();
            assert_eq!(mode(&f), m);
            write_atomic_config(&f, b"newer").unwrap();
            assert_eq!(mode(&f), m);
        }
        write_atomic_config(&t.path().join("mcp.json"), b"{}").unwrap();
        assert_eq!(mode(&t.path().join("mcp.json")), 0o600);
        let d = t.path().join("data");
        std::fs::create_dir(&d).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        private_dir(&d).unwrap();
        assert_eq!(mode(&d), 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn unix_a_config_that_is_a_link_stays_one_and_its_target_is_written() {
        let t = tempfile::tempdir().unwrap();
        let (dots, home) = (t.path().join("dotfiles"), t.path().join("home"));
        for d in [&dots, &home] { std::fs::create_dir(d).unwrap(); }
        std::fs::write(dots.join("AGENTS.md"), "old").unwrap();
        // a relative link, one through another link, and one whose target is not there yet
        std::os::unix::fs::symlink("../dotfiles/AGENTS.md", home.join("AGENTS.md")).unwrap();
        std::os::unix::fs::symlink(home.join("AGENTS.md"), home.join("CLAUDE.md")).unwrap();
        std::os::unix::fs::symlink(dots.join("new.toml"), home.join("config.toml")).unwrap();
        for (link, target) in [("AGENTS.md", "AGENTS.md"), ("CLAUDE.md", "AGENTS.md"), ("config.toml", "new.toml")] {
            write_atomic(&home.join(link), link.as_bytes()).unwrap();
            assert!(std::fs::symlink_metadata(home.join(link)).unwrap().file_type().is_symlink(), "{link}");
            assert_eq!(std::fs::read_to_string(dots.join(target)).unwrap(), link);
        }
        std::os::unix::fs::symlink("loop", home.join("loop")).unwrap();
        assert!(write_atomic(&home.join("loop"), b"x").is_err());
    }

    #[test]
    fn a_capped_read_stops_at_the_cap() {
        assert_eq!(read_capped(&b"12345"[..], Some(5), 5, "it").unwrap(), b"12345");
        assert!(read_capped(&b"123456"[..], None, 5, "it").is_err(), "one byte over, with no length declared");
        assert!(read_capped(std::io::empty(), Some(6), 5, "it").is_err(), "refused by the length it declares alone");
        assert!(read_capped(std::io::repeat(0), None, 1_000, "it").is_err(), "an endless answer is left after the cap");
    }

    #[test]
    fn a_safe_name_is_one_plain_path_part_on_any_system() {
        for ok in ["s1", "0b1c2d3e-aaaa-bbbb-cccc-1234567890ab", "ses_5f3a.1", "rollout-2026-11-01T10-00-00-cx-1.jsonl", "a", &"a".repeat(128)] { assert!(safe_name(ok), "{ok}"); }
        for bad in ["", ".", "..", ".hidden", "-x", "--resume", "a/b", "a\\b", "C:evil", "a:stream", "a b", "é", "a\n", "a\0", "NUL", "nul.jsonl", "COM1.txt", &"a".repeat(129)] { assert!(!safe_name(bad), "{bad:?}"); }
    }
}
