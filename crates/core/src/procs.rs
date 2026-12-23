//! Process checks: is a PID alive, and which processes of a harness are running.

#[cfg(windows)]
pub fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE as u32
    }
}

// asked of the system's process table: macOS has no /proc to look in
#[cfg(not(windows))]
pub fn alive(pid: u32) -> bool { start_ms(pid).is_some() }

/// Processes with one of these names (and, when given, this program file): (pid, start ms, working folder).
pub fn by_name(names: &[&str], exe: Option<&std::path::Path>) -> Vec<(u32, i64, Option<String>)> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let hits: Vec<Pid> = names_now().iter().filter(|(_, n, _)| names.iter().any(|x| n == x)).map(|(p, _, _)| Pid::from_u32(*p)).collect();
    if hits.is_empty() { return vec![]; }
    // the folder and the program file only for the few that match: reading them for every process of a busy
    // computer (1,600 of them) took seconds, once per account
    let Ok(mut sys) = System::new() else { return vec![] };
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&hits), true, ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always).with_exe(UpdateKind::Always));
    hits.iter()
        .filter_map(|pid| sys.process(*pid))
        .filter(|p| exe.map(|e| p.exe().map(|x| x.to_string_lossy().eq_ignore_ascii_case(&e.to_string_lossy())).unwrap_or(false)).unwrap_or(true))
        .map(|p| (p.pid().as_u32(), p.start_time() as i64 * 1000, p.cwd().map(|c| c.display().to_string())))
        .collect()
}

type Names = std::sync::Arc<Vec<(u32, String, Option<u32>)>>;

/// Every process as (pid, lowercase name without .exe, parent pid), from one scan shared for two seconds: the accounts
/// of a page all ask at once, and a scan opens every process.
fn names_now() -> Names {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    static LAST: Mutex<Option<(Instant, Names)>> = Mutex::new(None);
    // held while scanning, so the accounts asking together wait for one scan instead of each making their own
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = last.as_ref() { if at.elapsed() < Duration::from_secs(2) { return v.clone(); } }
    let v: Names = Arc::new(System::new().map(|mut sys| {
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        sys.processes().values().map(|p| (p.pid().as_u32(), p.name().to_string_lossy().to_ascii_lowercase().trim_end_matches(".exe").to_string(), p.parent().map(|q| q.as_u32()))).collect()
    }).unwrap_or_default());
    *last = Some((Instant::now(), v.clone()));
    v
}

/// Whether this process lost its parent: it ended (a process holding its id now started later), or, on Unix, init
/// or a session's systemd adopted this one. Its process tree then no longer tells which session started it.
/// shortcut: a Unix subreaper other than systemd and launchd is taken for a living parent; name more if one shows up.
pub fn orphaned() -> bool {
    let names = names_now();
    let me = std::process::id();
    let Some(up) = names.iter().find(|(p, ..)| *p == me).and_then(|(_, _, up)| *up) else { return false };
    match names.iter().find(|(p, ..)| *p == up) {
        None => true,
        Some((_, name, _)) if cfg!(not(windows)) && (up == 1 || name == "systemd" || name == "launchd") => true,
        Some(_) => matches!((start_ms(up), start_ms(me)), (Some(p), Some(c)) if p > c),
    }
}

/// For a few processes, one variable of each one's environment (the name in any case; read for these alone, the
/// costly part), and every process's parent (from the shared scan).
/// shortcut: a parent that exited and whose pid was given to another program is taken as the parent; a start-time check would need every process's times.
pub fn lineage(pids: &[u32], var: &str) -> (std::collections::HashMap<u32, String>, std::collections::HashMap<u32, u32>) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let parents = names_now().iter().filter_map(|(p, _, up)| up.map(|u| (*p, u))).collect();
    let hits: Vec<Pid> = pids.iter().map(|p| Pid::from_u32(*p)).collect();
    let Ok(mut sys) = System::new() else { return (Default::default(), parents) };
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&hits), true, ProcessRefreshKind::nothing().with_environ(UpdateKind::Always));
    let env = hits.iter().filter_map(|pid| sys.process(*pid)).filter_map(|p| p.environ().iter().find_map(|e| {
        let e = e.to_string_lossy();
        e.split_once('=').filter(|(n, _)| n.eq_ignore_ascii_case(var)).map(|(_, v)| (p.pid().as_u32(), v.to_string()))
    })).collect();
    (env, parents)
}

/// When a running process started (epoch ms), to tell a reused pid from the process that wrote a pid file.
/// Asked of that one process: sysinfo lists every process to find it, half a second on a busy computer.
#[cfg(windows)]
pub fn start_ms(pid: u32) -> Option<i64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let zero = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut exited, mut kernel, mut user) = (zero(), zero(), zero(), zero());
        let ok = GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user) != 0;
        CloseHandle(h);
        // FILETIME: 100 ns since 1601
        ok.then(|| (((created.dwHighDateTime as i64) << 32) | created.dwLowDateTime as i64) / 10_000 - 11_644_473_600_000)
    }
}

#[cfg(not(windows))]
pub fn start_ms(pid: u32) -> Option<i64> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    sys.process(pid).map(|p| p.start_time() as i64 * 1000)
}

/// Working folder of a running process, when the OS lets us read it.
pub fn cwd_of(pid: u32) -> Option<String> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always));
    sys.process(pid).and_then(|p| p.cwd()).map(|c| c.display().to_string()).filter(|s| !s.is_empty())
}

/// A variable of a running process's environment (the name in any case), when the OS lets us read it.
pub fn env_of(pid: u32, name: &str) -> Option<String> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_environ(UpdateKind::Always));
    sys.process(pid)?.environ().iter().find_map(|e| {
        let e = e.to_string_lossy();
        e.split_once('=').filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.to_string())
    })
}

pub fn kill(pid: u32) -> anyhow::Result<()> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() { anyhow::bail!("cannot open process {pid}"); }
        let ok = TerminateProcess(h, 0) != 0;
        CloseHandle(h);
        if !ok { anyhow::bail!("cannot stop process {pid}"); }
    }
    #[cfg(not(windows))]
    { std::process::Command::new("kill").arg(pid.to_string()).status()?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_process_is_alive_and_a_pid_nobody_has_is_not() {
        assert!(super::alive(std::process::id()));
        assert!(!super::alive(i32::MAX as u32));
        assert!(!super::orphaned(), "the test runner still runs");
    }
}
