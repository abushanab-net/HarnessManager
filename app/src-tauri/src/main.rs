//! Harness Manager desktop app: the window is a view over hrm-core. Every action goes through one
//! command, `call(op, args)`, which runs the same core functions the `hrm` CLI uses.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use hrm_core::{items, service, Ctx};
use serde_json::{json, Value};
use tauri::{Emitter, Manager};

mod accounts;
mod computers;
mod firewall;
mod ops;
mod sessions;
mod settings;
mod setup;
mod usage;

struct AppState {
    ctx: Mutex<Arc<Ctx>>,
    /// The pages' data, kept: see `cached`.
    pages: Mutex<HashMap<String, Page>>,
    /// Moves on with every change made through the window: an answer computed across one is never kept.
    epoch: AtomicU64,
    first_run: Mutex<Option<Value>>,
    settings_mtime: Mutex<Option<std::time::SystemTime>>,
    /// The direct connection's listener, mDNS and pairing; set once the window exists to tell.
    peers: std::sync::OnceLock<Arc<hrm_core::sync::peer::Runtime>>,
    /// Where the automatic install of a downloaded update stands (`watch_self_update`): null, or its state
    /// ("waiting" or "installing"), the version and why it waits.
    self_auto: Mutex<Value>,
    /// Adding a computer through the hub: this one showing a code, or this one waiting for the approval.
    hub_host: Mutex<Option<hrm_core::sync::door::Host>>,
    hub_guest: Mutex<Option<hrm_core::sync::door::Guest>>,
}

/// Work the app is in the middle of: a background round, a change asked through the window. An automatic update
/// waits while there is any (`install_blockers`).
static WORKING: AtomicUsize = AtomicUsize::new(0);
struct Working;
impl Working { fn start() -> Working { WORKING.fetch_add(1, Ordering::SeqCst); Working } }
impl Drop for Working { fn drop(&mut self) { WORKING.fetch_sub(1, Ordering::SeqCst); } }

impl AppState {
    fn peers(&self) -> Result<&Arc<hrm_core::sync::peer::Runtime>> { self.peers.get().context("the direct connection is not up yet") }

    /// Settings were saved by a core function: take them on the next call.
    fn refresh(&self) { *self.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None; }

    /// The context, reopened when settings.json changed on disk (for example through `hrm settings`).
    fn ctx(&self) -> Arc<Ctx> {
        let mut cur = self.ctx.lock().unwrap_or_else(|e| e.into_inner());
        let m = std::fs::metadata(cur.data.join("settings.json")).and_then(|m| m.modified()).ok();
        let mut seen = self.settings_mtime.lock().unwrap_or_else(|e| e.into_inner());
        if m != *seen {
            // one that failed (the file or the database held a moment) is tried again at the next call
            match Ctx::open_at(&cur.data, &cur.home) {
                Ok(fresh) => { *cur = Arc::new(fresh); *seen = m; }
                Err(e) => {
                    // said once for each version of the file, not at every call
                    static SAID: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);
                    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
                    if *said != m { hrm_core::log::warn(&format!("settings: {e:#}")); *said = m; }
                }
            }
        }
        cur.clone()
    }
}

/// One page's data as last computed, and whether a fresher one is being computed now.
struct Page { value: Value, at: Instant, stamp: Stamp, busy: bool }

/// What the pages are computed from, as of now: the database (tracked by the page cache generation) and the
/// account list and settings files. None when it cannot be told: nothing is kept then.
type Stamp = Option<(i64, Option<std::time::SystemTime>, Option<std::time::SystemTime>)>;
fn stamp(st: &AppState) -> Stamp {
    let ctx = st.ctx();
    let mtime = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    Some((ctx.db.data_version()?, mtime(ctx.registry_path()), mtime(ctx.data.join("settings.json"))))
}

/// How old a kept page answer (see `ops::PAGE`) may be before it is also redone in the background.
const PAGE_FRESH: Duration = Duration::from_secs(10);

fn page_key(op: &str, args: &Value) -> String { format!("{op} {args}") }

/// A page call through the kept answers (see `ops::PAGE`).
fn cached(st: &Arc<AppState>, op: &str, args: &Value) -> Result<Value> {
    // the first-run report is handed over once: never kept, never computed in the background
    if op == "state" && st.first_run.lock().unwrap_or_else(|e| e.into_inner()).is_some() { return dispatch(st, op, args); }
    let key = page_key(op, args);
    let now = stamp(st);
    if now.is_none() { return dispatch(st, op, args); }
    let kept = {
        let mut pages = st.pages.lock().unwrap_or_else(|e| e.into_inner());
        match pages.get_mut(&key) {
            // anything changed since it was kept: computed now, so the redraw that follows new data shows it
            Some(p) if p.stamp != now => None,
            Some(p) => {
                let redo = p.at.elapsed() > PAGE_FRESH && !p.busy;
                if redo { p.busy = true; }
                Some((p.value.clone(), redo))
            }
            None => None,
        }
    };
    match kept {
        Some((v, redo)) => {
            if redo { let (st, op, args) = (st.clone(), op.to_string(), args.clone()); std::thread::spawn(move || { let _ = compute_page(&st, &op, &args); }); }
            Ok(v)
        }
        None => compute_page(st, op, args),
    }
}

/// Compute a page call and keep it, with the data generation it started from.
fn compute_page(st: &Arc<AppState>, op: &str, args: &Value) -> Result<Value> {
    let (stamp, epoch) = (stamp(st), st.epoch.load(Ordering::SeqCst));
    let r = dispatch(st, op, args);
    let mut pages = st.pages.lock().unwrap_or_else(|e| e.into_inner());
    match &r {
        Ok(_) if st.epoch.load(Ordering::SeqCst) != epoch => {}
        Ok(v) => {
            let first = !pages.contains_key(&page_key(op, args));
            pages.insert(page_key(op, args), Page { value: v.clone(), at: Instant::now(), stamp, busy: false });
            drop(pages);
            // a write: it must not hold the answer behind whatever is writing now
            if first { let (st, op, args) = (st.clone(), op.to_string(), args.clone()); std::thread::spawn(move || remember_page_call(&st, &op, &args)); }
        }
        Err(_) => { if let Some(p) = pages.get_mut(&page_key(op, args)) { p.busy = false; } }
    }
    r
}

/// The page calls this window makes, kept between launches (the last twelve), so they are ready at the next start.
fn remember_page_call(st: &AppState, op: &str, args: &Value) {
    // one at a time: two pages opened together must not each write back a list without the other
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = st.ctx();
    let mut list: Vec<Value> = ctx.db.kv_get("pages:calls").ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    let item = json!([op, args]);
    // shortcut: a listed call keeps its place, so the oldest listed goes first, not the least used; a commit here would mark every kept page stale at each launch
    if list.contains(&item) { return; }
    list.insert(0, item);
    list.truncate(12);
    let _ = ctx.db.kv_set("pages:calls", &Value::Array(list).to_string());
}

/// At launch: the page calls of the last session computed ahead, so the first page opens with its data ready.
fn prefetch_pages(st: &Arc<AppState>) {
    let list: Vec<Value> = st.ctx().db.kv_get("pages:calls").ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    for c in list {
        if let (Some(op), Some(args)) = (c[0].as_str(), c.get(1)) {
            if ops::flags(op) & ops::PAGE != 0 { let _ = cached(st, op, args); }
        }
    }
}


fn s(args: &Value, k: &str) -> Result<String> {
    args[k].as_str().map(String::from).with_context(|| format!("missing {k}"))
}
fn opt(args: &Value, k: &str) -> Option<String> { args[k].as_str().map(String::from).filter(|s| !s.is_empty()) }

/// The system's file manager on `p`: a folder opened; a file shown in its folder, selected where the file manager
/// can (xdg-open would open the file itself); a file not there yet, its folder.
fn open_cmd(p: &std::path::Path) -> std::process::Command {
    let mut c = std::process::Command::new(if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    if p.is_dir() { c.arg(p); }
    else if cfg!(windows) && p.exists() { c.arg(format!("/select,{}", p.display())); }
    else if cfg!(target_os = "macos") && p.exists() { c.arg("-R").arg(p); }
    else { c.arg(p.parent().unwrap_or(p)); }
    c
}

fn open_path(p: &std::path::Path) -> Result<()> {
    let mut c = open_cmd(p);
    c.spawn().with_context(|| format!("could not start {} to open {}", c.get_program().to_string_lossy(), p.display()))?;
    Ok(())
}

fn sync_items(ctx: &Ctx) -> Result<Value> {
    let reg = ctx.registry()?;
    Ok(serde_json::to_value(items::sync(ctx, &reg)?)?)
}

/// The MCP servers every tool already has, into the list and written back in step; the report of which files
/// were read is kept for the MCP page.
fn import_mcp_now(ctx: &Ctx) -> Result<Vec<Value>> {
    let mut reg = ctx.registry()?;
    let report = items::import_mcp_all(ctx, &mut reg);
    ctx.save_registry(&reg)?;
    sync_items(ctx)?;
    ctx.db.kv_set("mcp:last_import", &json!({"at": hrm_core::util::now_ms(), "report": report}).to_string())?;
    Ok(report)
}

/// The sync report, or `{"error": ...}`: after a change is saved, a link that fails must not undo the answer.
fn sync_soft(ctx: &Ctx) -> Value {
    sync_items(ctx).unwrap_or_else(|e| json!({"error": format!("{e:#}")}))
}

/// Run one operation of the table (`ops::OPS`), under the registry lock unless it is marked to run without.
fn dispatch(state: &AppState, op: &str, a: &Value) -> Result<Value> {
    let Some(o) = ops::find(op) else { bail!("unknown operation {op}") };
    let ctx = state.ctx();
    let ctx = ctx.as_ref();
    // an operation not marked NO_LOCK loads, changes and saves the registry: one at a time across threads and processes
    let _reg_lock = (o.flags & ops::NO_LOCK == 0).then(|| ctx.lock_registry_to_change()).transpose()?;
    (o.run)(state, ctx, a)
}

/// Harness Manager's own newer version, from the newest release's latest.json (HRM_UPDATE_URL in tests): what the
/// window is told, and the update itself when there is one.
async fn self_check(app: &tauri::AppHandle) -> Result<(Value, Option<tauri_plugin_updater::Update>)> {
    use tauri_plugin_updater::UpdaterExt;
    let mut b = app.updater_builder();
    if let Some(u) = hrm_core::testenv::var("HRM_UPDATE_URL") { b = b.endpoints(vec![u.parse()?])?; }
    let current = app.package_info().version.to_string();
    // a connection that stalls without closing must end: the hourly watch waits for this answer. The download gets
    // the longer limit (some 20 MB, also over a slow line)
    let mut found = b.timeout(CHECK_LIMIT).build()?.check().await?;
    if let Some(up) = &mut found { up.timeout = Some(DOWNLOAD_LIMIT); }
    let seen = json!({"at": hrm_core::util::now_ms(), "current": current, "version": found.as_ref().map(|u| u.version.clone()), "notes": found.as_ref().and_then(|u| u.body.clone())});
    let _ = app.state::<Arc<AppState>>().ctx().db.kv_set("self:latest", &seen.to_string());
    Ok((match &found { Some(up) => json!({"current": current, "version": up.version, "notes": up.body}), None => json!({"current": current}) }, found))
}

const CHECK_LIMIT: Duration = Duration::from_secs(30);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(20 * 60);

/// The check the window asks for. `install` downloads and installs what it finds, then restarts (the Windows
/// installer closes the app itself). It installs as the automatic update does (`install_downloaded`), after what the
/// app is in the middle of (a restore, an archive run, a sync round) has ended, for a minute at most.
async fn self_update(app: &tauri::AppHandle, install: bool) -> Result<Value> {
    let (v, found) = self_check(app).await?;
    // the hourly watch looks again at its next step, so what it tells the window agrees with this answer
    CHECK_NOW.store(true, Ordering::SeqCst);
    if let (true, Some(up)) = (install, found) {
        let bytes = up.download(|_, _| {}, || {}).await?;
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            wait_until(Duration::from_secs(60), || WORKING.load(Ordering::SeqCst) == 0);
            let ctx = app.state::<Arc<AppState>>().ctx();
            install_downloaded(&app, &ctx, &up, &bytes)
        }).await??;
    }
    Ok(with_auto(&app.state::<Arc<AppState>>(), v))
}
static CHECK_NOW: AtomicBool = AtomicBool::new(false);

/// Wait for `done`, for `limit` at most; whether it came.
fn wait_until(limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + limit;
    while !done() {
        if Instant::now() >= end { return false; }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// A check's answer with where the automatic install stands.
fn with_auto(st: &AppState, mut v: Value) -> Value {
    v["auto"] = st.self_auto.lock().unwrap_or_else(|e| e.into_inner()).clone();
    v
}

/// The port the tests drive the window through (HRM_DEVTOOLS_PORT): a number only, so the value can never carry
/// browser flags of its own.
fn devtools_port() -> Option<u16> { hrm_core::testenv::var("HRM_DEVTOOLS_PORT")?.parse().ok() }

/// Why an automatic install must wait, each reason as the window says it; empty when nothing is in the way.
fn install_blockers(app: &tauri::AppHandle, ctx: &Ctx) -> Vec<String> {
    would_cut(&app.state::<Arc<AppState>>(), ctx, app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(true)))
}

/// What an install now would cut short, as `selfupdate::blockers` says it. Update and restart names it before it goes
/// on, without the window in front: it was pressed there.
fn would_cut(st: &AppState, ctx: &Ctx, window_in_use: bool) -> Vec<String> {
    use hrm_core::selfupdate;
    // what cannot be read counts as in the way
    let mut b = match selfupdate::busy(ctx) { Ok(b) => b, Err(e) => return vec![format!("what is running could not be read ({e:#})")] };
    b.commands = selfupdate::hrm_commands(ctx);
    b.working = WORKING.load(Ordering::SeqCst);
    b.window_in_use = window_in_use;
    let hub = [st.hub_host.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|h| h.status()), st.hub_guest.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|g| g.status())];
    b.pairings = hrm_core::service::logins_open() + hub.iter().flatten().filter(|s| selfupdate::open(s)).count() + st.peers.get().map_or(0, |p| p.pairings_open());
    selfupdate::blockers(&b)
}

/// Install a downloaded update and start again. It returns only when the install failed.
fn install_downloaded(app: &tauri::AppHandle, ctx: &Ctx, up: &tauri_plugin_updater::Update, bytes: &[u8]) -> Result<()> {
    // held to the end of the process: no write of the account list and no journal chunk is half-way when it ends
    // (a round of the hub's events thread is not counted in WORKING; each lock is waited for 10 s at most)
    let _registry = ctx.lock_registry();
    let _journal = hrm_core::util::NamedLock::take(&format!("journal-{}", ctx.settings.device_id));
    // on Windows the installer takes over here and ends this process itself
    up.install(bytes)?;
    app.restart()
}

/// Look for a new Harness Manager at launch and then every hour; the window offers it, or drops an old offer.
/// With Install updates automatically on (Settings > Updates), the version found is downloaded here and installed
/// once nothing would be cut short (`selfupdate::blockers`), looked at every minute; until then the window says
/// what it waits for. Nothing is stopped to make room. The tests' copy looks only when they give it a release to find.
fn watch_self_update(app: tauri::AppHandle) {
    use hrm_core::selfupdate;
    if devtools_port().is_some() && hrm_core::testenv::var("HRM_UPDATE_URL").is_none() { return; }
    // the tests' dry run (HRM_UPDATE_DRY, the seconds between two looks): nothing is downloaded and nothing installed
    let dry = hrm_core::testenv::var("HRM_UPDATE_DRY").and_then(|s| s.parse::<u64>().ok());
    std::thread::spawn(move || {
        let st = app.state::<Arc<AppState>>().inner().clone();
        // the version on offer, its installer once downloaded, and whether the last look found nothing in the way
        // shortcut: the installer waits in memory (some 20 MB), for days if the computer is never idle; a file in the data folder if that ever matters
        let (mut offer, mut bytes, mut clear) = (None::<tauri_plugin_updater::Update>, None::<Vec<u8>>, false);
        // when the release was last asked for, its answer, and what the window was last told
        let (mut checked, mut seen, mut told) = (None::<Instant>, Value::Null, Value::Null);
        loop {
            if CHECK_NOW.swap(false, Ordering::SeqCst) || checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(3600)) {
                checked = Some(Instant::now());
                match tauri::async_runtime::block_on(self_check(&app)) {
                    Ok((v, found)) => {
                        // another version than the one downloaded: that download is of no use any more
                        if found.as_ref().map(|u| &u.version) != offer.as_ref().map(|u| &u.version) { bytes = None; clear = false; }
                        (seen, offer) = (v, found);
                    }
                    Err(e) => hrm_core::log::warn(&format!("update check: {e:#}")),
                }
            }
            let ctx = st.ctx();
            let (mut auto, mut install) = (Value::Null, false);
            if !ctx.settings.auto_update { clear = false; }
            else if let Some(up) = offer.clone() {
                if bytes.is_none() {
                    match if dry.is_some() { Ok(vec![]) } else { tauri::async_runtime::block_on(up.download(|_, _| {}, || {})) } {
                        Ok(b) => bytes = Some(b),
                        // tried again after the next hourly look, not every minute; Update and restart stays on offer
                        Err(e) => { hrm_core::log::warn(&format!("update download: {e:#}")); offer = None; }
                    }
                }
                if bytes.is_some() {
                    let why = install_blockers(&app, &ctx);
                    install = selfupdate::install_now(&why, clear);
                    clear = why.is_empty();
                    auto = json!({"state": if install { "installing" } else { "waiting" }, "version": up.version, "why": why});
                }
            }
            *st.self_auto.lock().unwrap_or_else(|e| e.into_inner()) = auto;
            let say = with_auto(&st, seen.clone());
            if !seen.is_null() && say != told { let _ = app.emit("self-update", &say); told = say; }
            if let (true, None, Some(up), Some(b)) = (install, dry, &offer, &bytes) {
                // the window has a moment to say that it closes
                std::thread::sleep(Duration::from_secs(3));
                // something started in that moment: it waits again, and the next look says why
                if !install_blockers(&app, &ctx).is_empty() { clear = false; }
                else {
                    hrm_core::log::info(&format!("update: installing {}", up.version));
                    if let Err(e) = install_downloaded(&app, &ctx, up, b) { hrm_core::log::warn(&format!("update install: {e:#}")); }
                    // it failed: Update and restart stays on offer, and the next hourly look starts over
                    (offer, bytes, clear) = (None, None, false);
                }
            }
            drop(ctx);
            std::thread::sleep(Duration::from_secs(dry.unwrap_or(60)));
        }
    });
}

#[tauri::command]
async fn call(app: tauri::AppHandle, state: tauri::State<'_, Arc<AppState>>, op: String, args: Value) -> Result<Value, String> {
    if op == "self_update_check" || op == "self_update_install" {
        return self_update(&app, op == "self_update_install").await.map_err(|e| format!("{e:#}"));
    }
    if op == "self_update_why" {
        let (st, ctx) = (state.inner().clone(), state.ctx());
        return tauri::async_runtime::spawn_blocking(move || json!(would_cut(&st, &ctx, false))).await.map_err(|e| e.to_string());
    }
    // the limits popup: a ring opens the window at that account
    if op == "open_main" {
        show_main(&app);
        if let Some(h) = args["hash"].as_str() { let _ = app.emit_to("main", "navigate", h); }
        return Ok(Value::Null);
    }
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let flags = ops::flags(&op);
        // a change in progress: an automatic update waits for it
        let _working = (flags & ops::NO_CHANGE == 0).then(Working::start);
        let drop_pages = || if flags & ops::NO_CHANGE == 0 { st.epoch.fetch_add(1, Ordering::SeqCst); st.pages.lock().unwrap_or_else(|e| e.into_inner()).clear(); };
        drop_pages();
        let r = if flags & ops::PAGE != 0 { cached(&st, &op, &args) } else { dispatch(&st, &op, &args) };
        // and what was computed while it ran, from before the change
        drop_pages();
        r.map_err(|e| format!("{e:#}"))
    })
        .await
        .map_err(|e| e.to_string())?
}

/// The app has no console, so a startup error is shown in a message box instead of vanishing.
fn fatal(msg: &str) -> ! {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        unsafe { MessageBoxW(std::ptr::null_mut(), w(msg).as_ptr(), w("Harness Manager").as_ptr(), MB_OK | MB_ICONERROR) };
    }
    eprintln!("{msg}");
    std::process::exit(1)
}

/// Bring the main window back from the tray (or from behind other windows).
fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// The limits popup: every account's ring in a small frameless window by the tray icon. A click on the icon opens
/// it and a second one closes it; so does losing the focus. The window itself opens from the icon's menu or a double-click.
fn limits_popup(app: &tauri::AppHandle, at: tauri::PhysicalPosition<f64>, icon: tauri::Rect) {
    use std::time::{Duration, Instant};
    use tauri::{PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent};
    static HID: Mutex<Option<Instant>> = Mutex::new(None);
    // the click that took its focus (and so hid it) must not open it again
    if HID.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_millis(400)) { return; }
    let w = match app.get_webview_window("limits") {
        Some(w) => { if w.is_visible().unwrap_or(false) { let _ = w.hide(); return; } w }
        None => {
            let w = match WebviewWindowBuilder::new(app, "limits", WebviewUrl::App("limits.html".into()))
                .title("Limits").decorations(false).resizable(false).always_on_top(true).skip_taskbar(true).visible(false)
                .inner_size(372.0, 139.0).build() {
                Ok(w) => w,
                Err(e) => { hrm_core::log::warn(&format!("limits popup: {e:#}")); return }
            };
            let w2 = w.clone();
            w.on_window_event(move |e| if let WindowEvent::Focused(false) = e { let _ = w2.hide(); *HID.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now()); });
            w
        }
    };
    // off the window's thread: the account list may be in a slow folder, and reading it asks the credential store
    let app = app.clone();
    std::thread::spawn(move || {
        // by the icon: above a tray at the foot of the screen (Windows), under one at the top (macOS), and within the screen
        let m = app.monitor_from_point(at.x, at.y).ok().flatten();
        let scale = m.as_ref().map_or(1.0, |m| m.scale_factor());
        // sized at every open, by the accounts shown now: an account to a line (app.css .tray-rings-grid: 42 px and a
        // gap of 4), under the title and the two lines of "Use next", all of it scaled as Text size zooms the page
        let (n, z) = { let ctx = app.state::<Arc<AppState>>().ctx(); let hidden = &ctx.settings.hidden_tools;
            let tools: Vec<String> = service::harnesses().into_iter().filter(|h| h.installed && !hidden.contains(&h.id)).map(|h| h.id).collect();
            (ctx.registry().map(|r| r.profiles.iter().filter(|p| tools.contains(&p.harness)).count()).unwrap_or(0), match ctx.settings.text_size.as_str() { "compact" => 0.92, "large" => 1.12, _ => 1.0 }) };
        let (lw, lh) = (372.0 * z, (90.0 + n.max(1) as f64 * 46.0) * z);
        let _ = w.set_size(tauri::LogicalSize::new(lw, lh));
        let (sw, sh) = (lw * scale, lh * scale);
        let (mx, my, mw, mh) = m.map(|m| (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64)).unwrap_or((0.0, 0.0, at.x + sw, at.y + sh));
        let top = match icon.position { tauri::Position::Physical(p) => p.y as f64, tauri::Position::Logical(p) => p.y * scale };
        let bottom = top + match icon.size { tauri::Size::Physical(s) => s.height as f64, tauri::Size::Logical(s) => s.height * scale };
        let x = (at.x - sw / 2.0).clamp(mx, (mx + mw - sw).max(mx));
        let y = (if at.y > my + mh / 2.0 { top - sh - 6.0 } else { bottom + 6.0 }).clamp(my, (my + mh - sh).max(my));
        let _ = w.set_position(PhysicalPosition::new(x, y));
        let _ = w.show();
        let _ = w.set_focus();
    });
}

/// The sessions' states as last read (hooks.rs), for the tray's entries.
static RUNS: Mutex<Vec<hrm_core::hooks::Run>> = Mutex::new(Vec::new());

/// "Needs you": the few rows `hrm hook` writes, read every second; on a change the window is told and the tray
/// says how many sessions wait, with an entry for each that brings its console to the front.
fn watch_runs(app: tauri::AppHandle, st: Arc<AppState>) {
    // what happened at a limit since the app started (switch.rs): the window says each once
    let mut switched = hrm_core::util::now_ms();
    std::thread::spawn(move || loop {
        hrm_core::log::round("session states", || {
            let ctx = st.ctx();
            if let Err(e) = hrm_core::hooks::heartbeat(&ctx) { hrm_core::log::warn(&format!("session heartbeat: {e:#}")); }
            // once a minute: the limit wakes owed to the phones (an account low, a low window reset)
            static LIMITS_MINUTE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
            let minute = hrm_core::util::now_ms() / 60_000;
            if !ctx.settings.push_relay_url.is_empty() && LIMITS_MINUTE.swap(minute, std::sync::atomic::Ordering::Relaxed) != minute {
                let ctx = ctx.clone();
                tauri::async_runtime::spawn(async move { if let Err(e) = hrm_core::companion::push::notify_limits(ctx).await { hrm_core::log::warn(&format!("limit alerts: {e:#}")); } });
            }
            for (ts, level, text) in hrm_core::switch::notices(&ctx, switched).unwrap_or_default() {
                switched = ts;
                let _ = app.emit("switched", json!({"text": text, "ok": level == "ok"}));
                // a session that moved wakes the phones; one that stayed is in the overview they read
                if level == "ok" && !ctx.settings.push_relay_url.is_empty() {
                    let ctx = ctx.clone();
                    tauri::async_runtime::spawn(async move { if let Err(e) = hrm_core::companion::push::notify_switch(ctx, ts).await { hrm_core::log::warn(&format!("switch alert: {e:#}")); } });
                }
            }
            let Ok(now) = hrm_core::hooks::runs(&ctx) else { return };
            {
                let mut last = RUNS.lock().unwrap_or_else(|e| e.into_inner());
                if *last == now { return; }
                if !ctx.settings.push_relay_url.is_empty() {
                    let ids = hrm_core::companion::push::new_requests(&last, &now);
                    if !ids.is_empty() { tauri::async_runtime::spawn(hrm_core::companion::push::notify(ctx.clone(), ids)); }
                }
                *last = now.clone();
            }
            let _ = app.emit("needs", &now);
            let Some(t) = app.tray_by_id("main") else { return };
            let waiting: Vec<&hrm_core::hooks::Run> = now.iter().filter(|r| r.state == "waiting").collect();
            let _ = t.set_tooltip(Some(match waiting.len() { 0 => "Harness Manager".to_string(), 1 => "Harness Manager · 1 session needs you".into(), n => format!("Harness Manager · {n} sessions need you") }));
            match tray_menu(&app, &ctx, &waiting) { Ok(m) => { let _ = t.set_menu(Some(m)); } Err(e) => hrm_core::log::warn(&format!("tray: {e:#}")) }
        });
        std::thread::sleep(Duration::from_secs(1));
    });
}

/// The tray's menu: a line per session waiting for you, then Open and Quit.
fn tray_menu<M: Manager<tauri::Wry>>(app: &M, ctx: &Ctx, waiting: &[&hrm_core::hooks::Run]) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
    let reg = ctx.registry().ok();
    let label = |n: &str| reg.as_ref().and_then(|r| r.get(n).ok()).and_then(|p| p.label.clone()).unwrap_or_else(|| n.to_string());
    let mut items: Vec<Box<dyn IsMenuItem<tauri::Wry>>> = vec![];
    for r in waiting {
        let text = hrm_core::util::truncate(&format!("{} needs you{}", label(&r.profile), if r.reason.is_empty() { String::new() } else { format!(": {}", r.reason) }), 60);
        items.push(Box::new(MenuItem::with_id(app, format!("run:{}", r.run), text, true, None::<&str>)?));
    }
    if !waiting.is_empty() { items.push(Box::new(PredefinedMenuItem::separator(app)?)); }
    items.push(Box::new(MenuItem::with_id(app, "open", "Open Harness Manager", true, None::<&str>)?));
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?));
    Menu::with_items(app, &items.iter().map(|b| b.as_ref()).collect::<Vec<_>>())
}

/// The tray icon: a click shows the limits, a double-click the window; its menu opens the window or quits, and
/// brings a session that waits for you to the front.
fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let menu = tray_menu(app, &app.state::<Arc<AppState>>().ctx(), &[])?;
    let mut t = TrayIconBuilder::with_id("main").tooltip("Harness Manager").menu(&menu).show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            id => if let Some(run) = id.strip_prefix("run:") {
                let r = RUNS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|r| r.run == run).cloned();
                // off the menu's thread, which is the window's: raising a console can take PowerShell a second
                if let Some(r) = r {
                    let app = app.clone();
                    std::thread::spawn(move || if !sessions::focus_console(r.hwnd, r.pid) { show_main(&app); });
                }
            },
        })
        .on_tray_icon_event(|t, e| match e {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, rect, .. } => limits_popup(t.app_handle(), position, rect),
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => show_main(t.app_handle()),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() { t = t.icon(icon.clone()); }
    t.build(app)?;
    Ok(())
}

fn main() {
    hrm_core::log::log_panics();
    // before any thread starts: set_var is not safe while others read the environment
    #[cfg(not(windows))]
    hrm_core::util::adopt_shell_path();
    let ctx = Arc::new(Ctx::open().unwrap_or_else(|e| fatal(&format!("Harness Manager could not start:\n\n{e:#}"))));
    // a list busy for so long is there already
    let first = ctx.lock_registry_to_change().ok().and_then(|_l| hrm_core::import::first_run(&ctx).ok().flatten()).map(|r| serde_json::to_value(r).unwrap());
    // before the update check writes its record: the version that ran before this one is still in the last one
    if let Err(e) = hrm_core::selfupdate::remember_version(&ctx, env!("CARGO_PKG_VERSION")) { hrm_core::log::warn(&format!("what's new: {e:#}")); }
    let state = Arc::new(AppState { ctx: Mutex::new(ctx), pages: Mutex::new(HashMap::new()), epoch: AtomicU64::new(0), first_run: Mutex::new(first), settings_mtime: Mutex::new(None), peers: std::sync::OnceLock::new(), self_auto: Mutex::new(Value::Null), hub_host: Mutex::new(None), hub_guest: Mutex::new(None) });
    let mut builder = tauri::Builder::default();
    // one copy runs: opening it again (Start menu, a shortcut) shows the window the tray keeps. The tests' copy
    // skips this, so they can run while the installed app sits in the tray.
    if devtools_port().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state.clone())
        // closing hides the window; the app keeps refreshing in the tray until Quit
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                // the limits popup closes itself only, never the app
                if w.label() != "main" || w.app_handle().state::<Arc<AppState>>().ctx().settings.close_to_tray {
                    api.prevent_close();
                    let _ = w.hide();
                } else {
                    w.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![call])
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            if let Err(e) = hrm_core::cli_path::appimage_start(&state.ctx()) {
                hrm_core::log::warn(&format!("hrm on the PATH: {e:#}"));
            }
            // background refresh: new usage and (opted-in) live limits, then tell the window
            let handle = app.handle().clone();
            let st = state.clone();
            let mut first = true;
            // each loop's round is guarded: a panic is logged and the next round runs, where it once ended the thread
            std::thread::spawn(move || loop {
                hrm_core::log::round("background refresh", || {
                    let _working = Working::start();
                    let ctx = st.ctx();
                    // the servers the tools already have are in the list from the first start, without an Import click
                    if std::mem::take(&mut first) {
                        let _l = ctx.lock_registry();
                        if let Err(e) = import_mcp_now(&ctx) { hrm_core::log::warn(&format!("reading the tools' MCP servers: {e:#}")); }
                        // a router left running by an older version or a dev build is replaced by this build's
                        if service::router_running(&ctx) { if let Err(e) = service::ensure_router(&ctx) { hrm_core::log::warn(&format!("router: {e:#}")); } }
                    }
                    let n = service::import_usage(&ctx).unwrap_or(0);
                    let _ = service::refresh_quotas(&ctx, false);
                    if let Err(e) = hrm_core::backup::auto(&ctx) { hrm_core::log::warn(&format!("automatic backup: {e:#}")); }
                    // what failed or interrupted operations left behind, at the first round and then hourly
                    hrm_core::sweep::hourly(&ctx);
                    if let Err(e) = hrm_core::archive::daily(&ctx) { hrm_core::log::warn(&format!("archive: {e:#}")); }
                    // the index the pages read: every account's folders walked (the watcher's safety net)
                    if let Err(e) = hrm_core::index::refresh(&ctx, hrm_core::index::Scope::All) { hrm_core::log::warn(&format!("index: {e:#}")); }
                    // across computers: out with what is new here, in with what the others published
                    if let Err(e) = hrm_core::sync::sealed::by_default(&ctx) { hrm_core::log::warn(&format!("sync folder: it could not be encrypted: {e:#}")); }
                    if hrm_core::journal::on(&ctx) {
                        match hrm_core::journal::round(&ctx) {
                            Ok(v) => { let _ = handle.emit("computers", v); }
                            Err(e) => hrm_core::log::warn(&format!("computers: {e:#}")),
                        }
                    }
                    let _ = handle.emit("refreshed", json!({"new_rows": n}));
                });
                let mins = st.ctx().settings.refresh_minutes.max(1) as u64;
                std::thread::sleep(std::time::Duration::from_secs(mins * 60));
            });
            // what runs here, for the other computers' live views, once a minute
            let st2 = state.clone();
            std::thread::spawn(move || loop {
                hrm_core::log::round("presence", || {
                    if let Err(e) = hrm_core::journal::presence_tick(&st2.ctx()) { hrm_core::log::warn(&format!("presence: {e:#}")); }
                    if let Err(e) = hrm_core::index::mark_open(&st2.ctx()) { hrm_core::log::warn(&format!("index: open sessions: {e:#}")); }
                });
                std::thread::sleep(std::time::Duration::from_secs(60));
            });
            // the folder watcher: a changed session file is in the index within a second, and the pages redraw
            let (h6, st6) = (app.handle().clone(), state.clone());
            hrm_core::watch::start(Arc::new(move || st6.ctx()), Arc::new(move |r| { let _ = h6.emit("refreshed", json!({"new_rows": 0, "index": r})); }));
            // the pages the window opened last time, computed while it starts
            let st8 = state.clone();
            std::thread::spawn(move || prefetch_pages(&st8));
            // the direct connection: the listener while it is on, the paired computers pulled every ten seconds
            let (h3, st3) = (app.handle().clone(), state.clone());
            let on_event: hrm_core::sync::peer::OnEvent = Arc::new(move |name, v| { let _ = h3.emit(name, v); });
            match hrm_core::sync::peer::Runtime::new(std::net::Ipv4Addr::UNSPECIFIED.into(), on_event) {
                Ok(rt) => {
                    let rt = Arc::new(rt);
                    let _ = state.peers.set(rt.clone());
                    let h4 = app.handle().clone();
                    std::thread::spawn(move || loop {
                        hrm_core::log::round("direct connection", || {
                            let _working = Working::start();
                            let ctx = st3.ctx();
                            rt.tick(&ctx);
                            if ctx.settings.direct_connection {
                                if let Ok(v) = hrm_core::journal::status(&st3.ctx()) { let _ = h4.emit("computers", v); }
                            }
                        });
                        std::thread::sleep(std::time::Duration::from_secs(10));
                    });
                }
                Err(e) => hrm_core::log::warn(&format!("computers: the direct connection could not start: {e:#}")),
            }
            // the hub's events socket while the app runs (phase 5): a round on each change, the window told
            let (h5, st5) = (app.handle().clone(), state.clone());
            hrm_core::sync::hub::watch(Arc::new(move || st5.ctx()), Arc::new(move |v| { let _ = h5.emit("computers", v); }));
            let mut win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
                .title("Harness Manager")
                .inner_size(1280.0, 820.0)
                .min_inner_size(980.0, 640.0)
                // started at sign-in (--tray): the window waits in the tray
                .visible(!std::env::args().any(|a| a == "--tray"));
            // end-to-end tests drive the window over the DevTools protocol; only when they ask for it
            if let Some(port) = devtools_port() {
                // scale 1 for the tests only: on a display at 125% a 1 px line measures 0.8 px and the design tests fail
                win = win.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --force-device-scale-factor=1 --remote-debugging-port={port}"))
                    // its own browser profile: WebView2 cannot start a second, differently configured browser in the
                    // profile an open Harness Manager window is using, and the test would never get its window
                    .data_directory(state.ctx().data.join("webview"));
            }
            let w = win.build()?;
            if w.is_visible().unwrap_or(false) { w.set_focus()?; }
            #[cfg(target_os = "macos")]
            if let Err(e) = settings::offer_cli_path(&w, state.ctx()) {
                hrm_core::log::warn(&format!("hrm on the PATH: {e:#}"));
            }
            tray(app)?;
            watch_runs(app.handle().clone(), state.clone());
            watch_self_update(app.handle().clone());
            // newer versions of the tools, when asked to look: at launch and every hour, as for Harness Manager itself
            let (handle, st) = (app.handle().clone(), state.clone());
            std::thread::spawn(move || loop {
                let ctx = st.ctx();
                if ctx.settings.check_updates_at_launch {
                    if let Ok(v) = hrm_core::apps::check(&ctx) { let _ = handle.emit("app-updates", v["updates"].clone()); }
                }
                drop(ctx);
                std::thread::sleep(std::time::Duration::from_secs(3600));
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run Harness Manager");
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_install_waits_for_the_work_in_progress_but_not_for_ever() {
        use std::time::{Duration, Instant};
        let work = super::Working::start();
        let idle = || super::WORKING.load(std::sync::atomic::Ordering::SeqCst) == 0;
        assert!(!super::wait_until(Duration::from_millis(150), idle), "a change is still going");
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(200)); drop(work); });
        let t = Instant::now();
        assert!(super::wait_until(Duration::from_secs(20), idle));
        assert!(t.elapsed() < Duration::from_secs(10), "it goes on once the change has ended");
    }

    #[test]
    fn the_file_manager_opens_a_folder_and_shows_a_file_in_its_folder() {
        let args = |p: &std::path::Path| super::open_cmd(p).get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let file = std::env::current_exe().unwrap();
        let dir = file.parent().unwrap();
        assert_eq!(super::open_cmd(&dir).get_program(), if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        assert_eq!(args(&dir), [dir.display().to_string()]);
        assert_eq!(args(&dir.join("hrm-no-such.log")), [dir.display().to_string()], "a file not there yet: its folder");
        let shown = if cfg!(windows) { vec![format!("/select,{}", file.display())] } else if cfg!(target_os = "macos") { vec!["-R".into(), file.display().to_string()] } else { vec![file.parent().unwrap().display().to_string()] };
        assert_eq!(args(&file), shown);
    }
}
