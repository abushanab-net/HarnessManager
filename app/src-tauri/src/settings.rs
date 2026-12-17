//! Settings and the system around the app: backups, restore, the archive, imports, the log, folders and links.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use hrm_core::{items, service, Ctx};
use serde_json::{json, Value};

use crate::{open_path, opt, s, AppState};

pub fn settings_set(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let fresh = service::settings_set(ctx, &s(a, "key")?, a["value"].clone())?;
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(fresh);
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(json!(true))
}

pub fn live_quota_set(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { ctx.db.kv_set("live_quota", if a["on"] == true { "1" } else { "0" })?; Ok(json!(true)) }

pub fn autostart_set(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let exe = std::env::current_exe()?;
    hrm_core::launch::autostart::set(a["on"] == true, &exe)?;
    Ok(json!(hrm_core::launch::autostart::get().is_some()))
}

pub fn path_status(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    Ok(json!(hrm_core::cli_path::status(ctx)?))
}

pub fn path_set(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    hrm_core::cli_path::set(ctx, a["add"].as_bool().context("choose Add or Remove")?)?;
    Ok(json!(true))
}

#[cfg(target_os = "macos")]
pub fn offer_cli_path(window: &tauri::WebviewWindow, ctx: Arc<Ctx>) -> Result<()> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    if !hrm_core::cli_path::status(&ctx)?.offer { return Ok(()); }
    hrm_core::cli_path::dismiss_offer(&ctx)?;
    let window = window.clone();
    window.dialog().message("Add hrm to /usr/local/bin for use in new terminals? macOS will ask for an administrator password. You can also do this in Settings.")
        .title("Add hrm to the PATH")
        .parent(&window)
        .buttons(MessageDialogButtons::OkCancelCustom("Add".into(), "Not now".into()))
        .show(move |add| {
            if add {
                std::thread::spawn(move || {
                    if let Err(e) = hrm_core::cli_path::set(&ctx, true) {
                        window.dialog().message(format!("{e:#}")).title("Could not add hrm to the PATH").show(|_| {});
                    }
                });
            }
        });
    Ok(())
}

pub fn import_ps(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { Ok(json!(service::import_powershell(ctx, opt(a, "path").map(PathBuf::from))?)) }

pub fn detect(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { Ok(json!(service::detect(ctx)?)) }

pub fn backups(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    Ok(json!({"list": hrm_core::backup::list(ctx), "dir": hrm_core::backup::dir(ctx), "data": ctx.data, "log": hrm_core::log::file(&ctx.data), "in_sync_folder": hrm_core::backup::in_sync_folder(ctx)}))
}

pub fn backup_create(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    Ok(json!(hrm_core::backup::create_now(ctx, a["label"].as_str(), a["transcripts"].as_bool())?.0))
}

pub fn backup_delete(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::backup::delete(ctx, &s(a, "name")?)?; Ok(json!(true)) }

pub fn backup_rename(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { Ok(json!(hrm_core::backup::rename(ctx, &s(a, "name")?, &s(a, "label")?)?)) }

pub fn backup_export(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::backup::export(ctx, std::path::Path::new(&s(a, "path")?))?; Ok(json!(true)) }

// a backup file from elsewhere is kept with the others, then put back
fn backup_restore_or_backup_import(state: &AppState, ctx: &Ctx, a: &Value, op: &str) -> Result<Value> {
    let r = if op == "backup_import" {
        let from = PathBuf::from(s(a, "path")?);
        let b = hrm_core::backup::create(ctx, "Imported")?;
        std::fs::copy(&from, hrm_core::backup::dir(ctx).join(&b.name)).with_context(|| format!("read {}", from.display()))?;
        hrm_core::backup::restore(ctx, &b.name)?
    } else {
        hrm_core::backup::restore(ctx, &s(a, "name")?)?
    };
    // its settings take effect now, and the tools follow the restored list
    let fresh = Arc::new(Ctx::open_at(&ctx.data, &ctx.home)?);
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = fresh.clone();
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let synced = serde_json::to_value(items::sync(&fresh, &fresh.registry()?)?)?;
    Ok(json!({"restored": r, "sync": synced}))
}
pub fn backup_restore(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { backup_restore_or_backup_import(state, ctx, a, "backup_restore") }
pub fn backup_import(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { backup_restore_or_backup_import(state, ctx, a, "backup_import") }

pub fn log_open(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    let f = hrm_core::log::file(&ctx.data);
    if !f.exists() { std::fs::create_dir_all(f.parent().unwrap())?; }
    open_path(&f)?;
    Ok(json!(true))
}

// phase 4: restore as a merge (a backup zip or a sync folder), Welcome back, and the archive
pub fn restore_preview(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::restore::preview(ctx, &hrm_core::restore::Source::parse(a)?) }

pub fn restore_run(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let r = hrm_core::restore::run(ctx, &hrm_core::restore::Source::parse(a)?, a["adopt"] == true)?;
    // with adopt the settings changed: the identity follows now
    let fresh = Arc::new(Ctx::open_at(&ctx.data, &ctx.home)?);
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = fresh;
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(r)
}

pub fn restore_welcome(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    Ok(if a["done"] == true { hrm_core::restore::welcome_done(ctx)?; json!(true) } else { hrm_core::restore::welcome(ctx)? })
}

pub fn archive_status(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::archive::status(ctx) }

pub fn archive_now(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::archive::archive_now(ctx) }

pub fn archive_preview(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::archive::preview(ctx, a["days"].as_u64().map(|d| d as u32)) }

// a record written by the version before an update offers the version now running: not an offer
pub fn self_latest(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    Ok(ctx.db.kv_get("self:latest")?.and_then(|v| serde_json::from_str::<Value>(&v).ok()).filter(|v| v["current"] == env!("CARGO_PKG_VERSION")).map(|v| crate::with_auto(state, v)).unwrap_or(Value::Null))
}

/// CHANGELOG.md as it was when this copy was built: What's new reads it, so it needs no network.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// What changed in the versions after the one whose changes were last read; `seen` records that they were.
pub fn whats_new(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    if a["seen"] == true { hrm_core::selfupdate::whats_new_seen(ctx, env!("CARGO_PKG_VERSION"))?; return Ok(json!(true)); }
    hrm_core::selfupdate::whats_new(ctx, CHANGELOG, env!("CARGO_PKG_VERSION"))
}

pub fn open_folder(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let p = s(a, "path")?;
    if !std::path::Path::new(&p).is_dir() { bail!("{p} is not a folder"); }
    open_path(std::path::Path::new(&p))?;
    Ok(json!(true))
}

pub fn open_url(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let url = s(a, "url")?;
    if !url.starts_with("https://") { bail!("only https links open"); }
    if let Some(log) = hrm_core::testenv::var("HRM_URL_LOG") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log)?;
        writeln!(f, "{}", json!(url))?;
        return Ok(json!(true));
    }
    // explorer opens a folder window for a link it does not take as one (the long sign-in link); the URL handler hands any to the browser
    #[cfg(windows)]
    std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn()?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(&url).spawn()?;
    #[cfg(all(unix, not(target_os = "macos")))]
    std::process::Command::new("xdg-open").arg(&url).spawn()?;
    Ok(json!(true))
}

#[cfg(test)]
mod tests {
    /// A release without an entry would show its users nothing after the update: CHANGELOG.md says how it is kept.
    #[test]
    fn the_changelog_has_the_version_being_built() {
        let all = hrm_core::selfupdate::releases(super::CHANGELOG);
        assert!(all.iter().any(|r| r.version == env!("CARGO_PKG_VERSION")), "CHANGELOG.md has no `## {}` entry", env!("CARGO_PKG_VERSION"));
        for r in &all { assert!(r.groups.iter().any(|(_, items)| !items.is_empty()), "{} has no item", r.version); }
        // newest first, as What's new lists them
        assert!(all.windows(2).all(|w| hrm_core::apps::newer(&w[0].version, &w[1].version)), "the versions are not in order, newest first");
    }
}
