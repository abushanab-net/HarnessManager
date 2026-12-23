//! Across computers: the shared folder, the direct connection and its pairing, the hub and the ring key, and key sync;
//! and the phones: their pairing (a QR code, the three words, the grants), the phones paired, their grants and revoking one.

use std::sync::Arc;

use anyhow::{Context, Result};
use hrm_core::sync::door::{Guest, Host, Step};
use hrm_core::Ctx;
use serde_json::{json, Value};

use crate::{opt, s, AppState};

// across computers: the shared folder, this computer and the others
pub fn computers_status(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::journal::status(ctx) }

pub fn computers_now(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::journal::round(ctx) }

pub fn computers_set(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let mut fresh = Arc::new(hrm_core::service::computers_set(ctx, a)?);
    // the listener follows the setting at once (and may pick and save its port)
    if let Some(p) = state.peers.get() { fresh = p.ensure(&fresh)?; }
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = fresh.clone();
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    hrm_core::service::computers_round(&fresh)
}

// the direct connection: pairing with a six-digit code, the computers paired
pub fn computers_pair_start(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> { let v = state.peers()?.pair_start(&state.ctx(), opt(a, "host").as_deref())?; state.refresh(); Ok(v) }

pub fn computers_pair_cancel(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { state.peers()?.pair_cancel(ctx) }

pub fn computers_pair_join(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let v = state.peers()?.pair_join(&state.ctx(), &s(a, "code")?, opt(a, "host").as_deref())?;
    state.refresh();
    Ok(v)
}

pub fn computers_forget(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::sync::peer::forget(ctx, &s(a, "id")?) }

pub fn computers_remember(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::sync::peer::remember(ctx, &s(a, "id")?) }

pub fn computers_set_peer(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::sync::peer::set_peer(ctx, &s(a, "id")?, a["address"].as_str(), a["name"].as_str()) }

// the hub (phase 5): setting it up with its admin token, joining with a code and an approval, leaving, starting over
/// The context after the hub changed, and the first round on it.
fn hub_moved(state: &AppState, fresh: Ctx) -> Result<Value> {
    let fresh = settings_changed(state, fresh);
    if hrm_core::journal::on(&fresh) { hrm_core::journal::round(&fresh) } else { hrm_core::journal::status(&fresh) }
}

pub fn hub_join(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_moved(state, hrm_core::sync::hub::join(ctx, &s(a, "url")?, &s(a, "admin_token")?)?) }

pub fn hub_start_over(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_moved(state, hrm_core::sync::hub::start_over(ctx, &s(a, "admin_token")?)?) }

pub fn hub_leave(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    let (fresh, still) = hrm_core::sync::hub::leave(ctx)?;
    let mut st = hub_moved(state, fresh)?;
    // the hub still lists this computer: the page says so, and how to remove it, instead of "Left the hub"
    st["still_listed"] = json!(still);
    Ok(st)
}

// the new computer: the code typed, then a step a second until the other one approved it
pub fn hub_guest_start(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let g = Guest::start(ctx, &s(a, "url")?, &s(a, "code")?)?;
    let v = g.status();
    *state.hub_guest.lock().unwrap_or_else(|e| e.into_inner()) = Some(g);
    Ok(v)
}

/// `{state: "waiting", words?}`, or `{state: "joined", status}`; an error may be the network's, so the wait goes on.
pub fn hub_guest_step(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    let mut guest = state.hub_guest.lock().unwrap_or_else(|e| e.into_inner());
    match guest.as_mut().context("this computer is not waiting to join")?.step(ctx)? {
        Step::Waiting(v) => Ok(v),
        Step::Joined(fresh) => { *guest = None; drop(guest); Ok(json!({"state": "joined", "status": hub_moved(state, *fresh)?})) }
    }
}

pub fn hub_guest_cancel(state: &AppState, _: &Ctx, _: &Value) -> Result<Value> {
    if let Some(g) = state.hub_guest.lock().unwrap_or_else(|e| e.into_inner()).take() { g.cancel(); }
    Ok(Value::Null)
}

// the computer that shows the code; the owner's decision names the attempt on screen
pub fn hub_invite(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    let h = Host::start(ctx)?;
    let v = h.status();
    *state.hub_host.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    Ok(v)
}

fn hub_host(state: &AppState, a: &Value, f: impl FnOnce(&mut Host) -> Result<Value>) -> Result<Value> {
    let attempt = s(a, "attempt")?;
    f(state.hub_host.lock().unwrap_or_else(|e| e.into_inner()).as_mut().filter(|h| h.attempt() == attempt).context("that code is no longer shown")?)
}

pub fn hub_invite_step(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_host(state, a, |h| h.step(ctx)) }

pub fn hub_invite_approve(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_host(state, a, |h| h.approve(ctx)) }

pub fn hub_invite_refuse(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_host(state, a, |h| h.refuse(ctx)) }

pub fn hub_invite_cancel(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hub_host(state, a, |h| { h.close(ctx); Ok(Value::Null) }) }

/// Encrypt the sync folder; the recovery key, when it is made here, is shown by `ring_key_show`.
pub fn folder_seal(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> {
    hrm_core::sync::sealed::turn_on(ctx)?;
    hrm_core::journal::round(ctx)
}

pub fn ring_key_show(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { Ok(json!({"key": hrm_core::sync::hub::ring_show(ctx)?})) }

// key sync: API keys and provider keys between the computers that turn it on, sealed with the vault key
fn settings_changed(state: &AppState, fresh: hrm_core::Ctx) -> Arc<hrm_core::Ctx> {
    let fresh = Arc::new(fresh);
    *state.ctx.lock().unwrap_or_else(|e| e.into_inner()) = fresh.clone();
    *state.settings_mtime.lock().unwrap_or_else(|e| e.into_inner()) = None;
    fresh
}

/// On, with `{key?}` from another computer; answers the status, and `shown_key` once when this computer made the key.
pub fn keys_on(state: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    let (fresh, shown) = hrm_core::sync::vault::turn_on(ctx, opt(a, "key").as_deref())?;
    let mut st = hrm_core::service::computers_round(&settings_changed(state, fresh))?;
    st["shown_key"] = json!(shown);
    Ok(st)
}

pub fn keys_off(state: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::journal::status(&settings_changed(state, hrm_core::sync::vault::turn_off(ctx)?)) }

pub fn keys_show(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { Ok(json!({"key": hrm_core::sync::vault::show(ctx)?})) }

pub fn keys_rotate(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { Ok(json!({"key": hrm_core::sync::vault::rotate(ctx)?})) }

pub fn ring_key_enter(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> {
    hrm_core::sync::hub::ring_enter(ctx, &s(a, "key")?)?;
    Ok(if matches!(ctx.settings.sync_mode.as_str(), "hub" | "folder") { hrm_core::journal::round(ctx)? } else { hrm_core::journal::status(ctx)? })
}

// phones: paired with a QR code (or its six digits) and approved here with the three words and the grants
pub fn phones_list(_: &AppState, ctx: &Ctx, _: &Value) -> Result<Value> { hrm_core::phones::list(ctx) }

pub fn phones_set_grants(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::phones::set_grants(ctx, &s(a, "id")?, &a["grants"]) }

pub fn phones_revoke(_: &AppState, ctx: &Ctx, a: &Value) -> Result<Value> { hrm_core::phones::revoke(ctx, &s(a, "id")?) }

/// The code for two minutes, with its QR code drawn as SVG (`qr_svg`) for the dialog.
pub fn phones_pair_start(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> {
    let mut v = state.peers()?.phone_pair_start(&state.ctx(), opt(a, "host").as_deref())?;
    state.refresh();
    if let Some(q) = v["qr"].as_str() { v["qr_svg"] = json!(qr_svg(q)?); }
    Ok(v)
}

pub fn phones_pair_status(state: &AppState, _: &Ctx, _: &Value) -> Result<Value> { Ok(state.peers()?.phone_pair_status().unwrap_or(Value::Null)) }

// each decision names the attempt (one showing of a code) the owner is looking at; the core refuses any other
pub fn phones_pair_approve(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> { state.peers()?.phone_pair_approve(&state.ctx(), &s(a, "attempt")?, &a["grants"]) }

pub fn phones_pair_refuse(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> { state.peers()?.phone_pair_refuse(&s(a, "attempt")?) }

pub fn phones_pair_cancel(state: &AppState, _: &Ctx, a: &Value) -> Result<Value> { state.peers()?.phone_pair_cancel(&s(a, "attempt")?) }

/// Whether Windows Firewall likely refuses phones and computers on this network (`firewall::verdict`); `{fresh}` reads
/// the rules again.
pub fn firewall_check(_: &AppState, _: &Ctx, a: &Value) -> Result<Value> { crate::firewall::check(a["fresh"] == true) }

/// The owner pressed Allow on this network…: the rule for this app on Private networks, then the check again.
pub fn firewall_allow(_: &AppState, _: &Ctx, _: &Value) -> Result<Value> { crate::firewall::allow() }

/// `text` as a QR code in SVG, black on white with its quiet zone (a phone camera reads it in either theme).
fn qr_svg(text: &str) -> Result<String> {
    let svg = qrcode::QrCode::new(text)?.render::<qrcode::render::svg::Color>().min_dimensions(176, 176).build();
    // the XML declaration has no place inside the page
    Ok(svg.find("<svg").map_or(svg.clone(), |i| svg[i..].to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn qr_svg_is_an_svg_element() {
        let s = super::qr_svg("hm-phone:1?h=10.0.0.2:47100&c=481920&f=ab12&a=PC.local:47100,PC:47100").unwrap();
        assert!(s.starts_with("<svg") && s.ends_with("</svg>") && s.contains("<path"), "{s}");
    }
}
