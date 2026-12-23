//! A fake phone paired with a real Runtime on loopback, end to end over real TLS: the phone is companion-proto's own
//! clients (`join` for pairing, `Client` and `Events` for the companion API), as the app will be. The pairing, every
//! `/c1` route, the grant boundaries, revocation and the action contract's cases that need no terminal.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use companion_proto::api::{Action, ActionKind, Grants, Refused, Status, Target, Update};
use companion_proto::join::{self, Joining, Outcome};
use companion_proto::pairing::DesktopPayload;
use companion_proto::{pairing, Client, PhoneIdentity};
use rusqlite::params;
use serde_json::{json, Value};

use crate::sync::peer::{identity, Runtime};
use crate::util::now_ms;
use crate::Ctx;

struct Desk {
    ctx: Arc<Ctx>,
    rt: Runtime,
    events: Arc<Mutex<Vec<(String, Value)>>>,
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.rt.stop();
        let _ = crate::secrets::delete(&identity::target(&self.ctx.settings.device_id));
    }
}

fn desk(dir: &std::path::Path, name: &str) -> Desk {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let data = dir.join(name);
    let mut ctx = Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap();
    ctx.settings.device_name = name.into();
    ctx.settings.direct_connection = true;
    ctx.save_settings().unwrap();
    let ctx = Arc::new(Ctx::open_at(&data, &dir.join(format!("home-{name}"))).unwrap());
    let events = Arc::new(Mutex::new(vec![]));
    let ev = events.clone();
    let rt = Runtime::new(Ipv4Addr::LOCALHOST.into(), Arc::new(move |k: &str, v| ev.lock().unwrap().push((k.to_string(), v)))).unwrap();
    let ctx = rt.ensure(&ctx).unwrap();
    Desk { ctx, rt, events }
}

/// The phone's own runtime, as the app's wrapper gives it one.
fn phone_rt() -> tokio::runtime::Runtime { tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap() }

/// A phone as the app will be: its identity, the computer it paired with and its client.
struct Phone {
    me: PhoneIdentity,
    desk: DesktopPayload,
    c: Client,
}

impl Phone {
    /// A raw request with the phone's own TLS client, for routes the phone's client does not call (`/v1`).
    fn status_of(&self, path: &str) -> u16 {
        let cfg = companion_proto::net::tls_config(&self.me, &self.desk.cert_pem).unwrap();
        let http = reqwest::blocking::Client::builder().no_proxy().use_preconfigured_tls((*cfg).clone()).timeout(Duration::from_secs(20)).build().unwrap();
        http.get(format!("https://{}{path}", self.desk.address_hints[0])).send().unwrap().status().as_u16()
    }
}

/// The status a refused call answered with.
fn refused<T: std::fmt::Debug>(r: anyhow::Result<T>) -> u16 { r.unwrap_err().downcast::<Refused>().expect("an answer from the computer").status }

/// The phone joined with the QR code, up to the owner's decision; the computer shows the same words.
fn joined(rt: &tokio::runtime::Runtime, d: &Desk) -> (PhoneIdentity, Joining) { joined_as(rt, d, PhoneIdentity::generate().unwrap()) }

fn joined_as(rt: &tokio::runtime::Runtime, d: &Desk, me: PhoneIdentity) -> (PhoneIdentity, Joining) {
    let v = d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap();
    let qr = v["qr"].as_str().unwrap().to_string();
    let (hosts, code, _) = pairing::parse_qr(&qr).unwrap();
    assert_eq!((hosts, code.as_str()), (vec![format!("127.0.0.1:{}", v["port"])], v["code"].as_str().unwrap()));
    let j = rt.block_on(join::join_qr(&qr, &me, "Pixel 9", "android")).unwrap();
    let st = d.rt.phone_pair_status().unwrap();
    assert_eq!((st["state"].as_str(), st["phone"]["name"].as_str()), (Some("confirm"), Some("Pixel 9")));
    assert_eq!(st["words"], json!(j.words()), "both sides show the same three words");
    assert_eq!((j.desktop_id.as_str(), j.desktop_name.as_str()), (d.ctx.settings.device_id.as_str(), d.ctx.settings.device_name.as_str()));
    (me, j)
}

/// A phone paired with `d` and approved with `grants`.
fn pair(rt: &tokio::runtime::Runtime, d: &Desk, grants: Value) -> Phone { pair_as(rt, d, PhoneIdentity::generate().unwrap(), grants) }

fn pair_as(rt: &tokio::runtime::Runtime, d: &Desk, me: PhoneIdentity, grants: Value) -> Phone {
    let (me, j) = joined_as(rt, d, me);
    assert!(matches!(rt.block_on(j.result()).unwrap(), Outcome::Pending(ms) if ms > 0), "nothing sealed before the owner approves");
    d.rt.phone_pair_approve(&d.ctx, &attempt(d), &grants).unwrap();
    let Outcome::Approved(desk) = rt.block_on(j.wait(Duration::from_millis(100))).unwrap() else { panic!("not approved") };
    assert_eq!(desk.address_hints[0], format!("127.0.0.1:{}", d.ctx.settings.listen_port));
    let c = Client::new(&me, &desk.cert_pem, &desk.address_hints[0]).unwrap();
    Phone { me, desk, c }
}

/// The attempt the computer shows, as the owner's window passes it back.
fn attempt(d: &Desk) -> String { d.rt.phone_pair_status().unwrap()["attempt"].as_str().unwrap().to_string() }

fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| Ok(c.query_row(sql, [], |r| r.get(0))?)).unwrap() }

#[test]
fn a_phone_pairs_with_the_owners_approval_and_is_never_a_peer() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({"control": true}));
    assert_eq!(p.desk.grants, Grants { summaries: true, transcripts: true, control: true });
    assert_eq!((p.desk.hub_url.as_deref(), p.desk.hub_token.as_deref()), (None, None));
    // the payload is typed: a ring key has no field to travel in, and the phone is no peer
    assert_eq!((count(&d.ctx, "select count(*) from peers"), count(&d.ctx, "select count(*) from phones")), (0, 1));
    let list = crate::phones::list(&d.ctx).unwrap();
    assert_eq!((list[0]["phone_id"].as_str(), list[0]["platform"].as_str()), (Some(p.me.id.as_str()), Some("android")));
    assert_eq!(crate::phones::question_seconds(&d.ctx), 60, "a phone with Control lengthens the question window");
    let states: Vec<String> = d.events.lock().unwrap().iter().filter(|(k, _)| k == "phones-pairing").map(|(_, v)| format!("{}{}", v["state"].as_str().unwrap(), if v["fetched"] == true { " fetched" } else { "" })).collect();
    assert_eq!(states, ["confirm", "paired", "paired fetched"], "the window is told when the phone has its answer");
    // the phone reaches the companion API over mutual TLS, keeps its connection, and opens a fresh one on resume
    let h = rt.block_on(p.c.hello()).unwrap();
    assert_eq!((h.api, h.computer.name.as_str(), h.grants), (1, "A", p.desk.grants));
    assert_eq!(rt.block_on(p.c.hello()).unwrap().computer.id, d.ctx.settings.device_id);
    assert_eq!(crate::phones::list(&d.ctx).unwrap()[0]["route"], "direct", "the kept connection is open");
    assert_eq!(rt.block_on(p.c.resume()).unwrap().api, 1);
    // the computer's listener restarts under the kept connection: the next call opens a new one by itself
    d.rt.stop();
    d.rt.ensure(&d.ctx).unwrap();
    assert_eq!(rt.block_on(p.c.overview()).unwrap().computer.name, "A");
    assert!(crate::phones::list(&d.ctx).unwrap()[0]["last_seen"].is_i64(), "heard from");
    // a stranger's certificate, or a computer not the one pinned, gets no further than the handshake
    let stranger = Client::new(&PhoneIdentity::generate().unwrap(), &p.desk.cert_pem, &p.desk.address_hints[0]).unwrap();
    assert!(rt.block_on(stranger.hello()).unwrap_err().downcast_ref::<Refused>().is_none());
    let other = PhoneIdentity::generate().unwrap();
    let wrong_pin = Client::new(&p.me, &other.cert().unwrap().0, &p.desk.address_hints[0]).unwrap();
    assert!(rt.block_on(wrong_pin.hello()).is_err());
}

#[test]
fn three_wrong_codes_end_the_phone_pairing_and_the_owner_can_refuse() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let v = d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap();
    let wrong = format!("{:06}", (v["code"].as_str().unwrap().parse::<u32>().unwrap() + 1) % 1_000_000);
    let me = PhoneIdentity::generate().unwrap();
    for i in 0..3 {
        let e = rt.block_on(join::join(v["host_hint"].as_str().unwrap(), &wrong, None, &me, "Pixel 9", "android")).err().unwrap_or_else(|| panic!("try {i} paired"));
        assert_eq!(format!("{e:#}"), "the code did not match; check it and try again", "try {i}");
    }
    let st = d.rt.phone_pair_status().unwrap();
    assert_eq!((st["state"].as_str(), st["error"].as_str()), (Some("failed"), Some("three wrong codes; show a new one")));
    assert!(d.rt.phone_pair_approve(&d.ctx, &attempt(&d), &json!({})).is_err());
    // a new code; the owner refuses the phone shown
    let (_, j) = joined(&rt, &d);
    assert_eq!(d.rt.phone_pair_refuse(&attempt(&d)).unwrap()["state"], "refused");
    assert_eq!(rt.block_on(j.wait(Duration::from_millis(100))).unwrap(), Outcome::Refused);
    assert_eq!(count(&d.ctx, "select count(*) from phones"), 0);
    assert_eq!(d.rt.phone_pair_cancel(&attempt(&d)).unwrap(), Value::Null);
    assert!(d.rt.phone_pair_status().is_none());
}

#[test]
fn a_phone_that_scanned_another_computers_code_does_not_trust_this_one() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (desk(t.path(), "A"), desk(t.path(), "B"));
    let rt = phone_rt();
    let va = a.rt.phone_pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    let vb = b.rt.phone_pair_start(&b.ctx, Some("127.0.0.1")).unwrap();
    // A's address and code, with B's fingerprint: the payload opens, but names a certificate the QR code did not
    let (_, _, fb) = pairing::parse_qr(vb["qr"].as_str().unwrap()).unwrap();
    let me = PhoneIdentity::generate().unwrap();
    let j = rt.block_on(join::join(va["host_hint"].as_str().unwrap(), va["code"].as_str().unwrap(), Some(&fb), &me, "Pixel 9", "android")).unwrap();
    a.rt.phone_pair_approve(&a.ctx, &attempt(&a), &json!({})).unwrap();
    let e = rt.block_on(j.result()).unwrap_err();
    assert_eq!(format!("{e:#}"), "that is not the computer the QR code named");
}

#[test]
fn every_route_answers_a_phone_with_its_grants_and_nothing_outside_them() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    // one account with one session on this computer, for the lists and a transcript; its tool counts as installed
    // here whatever the machine running the test has (the lists leave out tools this computer cannot run)
    crate::recommend::INSTALLED_FOR_TEST.lock().unwrap().push((d.ctx.data.clone(), "claude".into()));
    let mut reg = d.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
        base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    d.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("app");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = d.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s1.jsonl");
    let stamp = chrono::Utc::now().to_rfc3339();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, [json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": stamp, "message": {"role": "user", "content": "fix the build"}}),
        json!({"type": "assistant", "sessionId": "s1", "cwd": cwd, "timestamp": stamp, "message": {"id": "m1", "model": "claude-opus-5-5", "usage": {"input_tokens": 10, "output_tokens": 5}, "content": [{"type": "text", "text": "done"}]}})]
        .iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    // a sub-agent of it: a row of its own in the flat list, naming its parent, and the parent counts it (KL-10)
    let sub = f.with_extension("").join("subagents").join("agent-x1.jsonl");
    std::fs::create_dir_all(sub.parent().unwrap()).unwrap();
    std::fs::write(&sub, format!("{}\n", json!({"type": "user", "sessionId": "s1", "agentId": "x1", "isSidechain": true, "cwd": cwd, "timestamp": stamp, "message": {"role": "user", "content": "look"}}))).unwrap();

    let full = pair(&rt, &d, json!({"control": true}));
    let c = &full.c;
    let reset = now_ms() - 60_000;
    d.ctx.db.quota_point("claude-main", "week", 100.0, Some(reset), reset - 30_000).unwrap();
    let o = rt.block_on(c.overview()).unwrap();
    assert_eq!((o.needs_you, o.computer.id.as_str()), (0, d.ctx.settings.device_id.as_str()));
    assert_eq!(o.request_days.as_ref().unwrap().len(), 60);
    assert!(o.today["tokens"].is_i64() && o.observed_at > 0, "{o:?}");
    let a = rt.block_on(c.accounts()).unwrap();
    assert_eq!(a.computer.name, "A");
    let fixture = a.accounts.iter().find(|a| a.profile == "claude-main").unwrap();
    assert_eq!(fixture.past_resets.as_ref().unwrap()[0].left, Some(0.0));
    assert_eq!(fixture.run_outs.as_ref().unwrap()[0].at, reset - 30_000);
    for acct in &a.accounts { assert_eq!(rt.block_on(c.account(&acct.profile)).unwrap().account, *acct); }
    assert_eq!(refused(rt.block_on(c.account("nobody"))), 404);
    let page = rt.block_on(c.sessions(None)).unwrap();
    let one = page.sessions.iter().find(|x| x.session.id == "s1").unwrap_or_else(|| panic!("{page:?}"));
    assert_eq!((one.session.computer.name.as_str(), one.session.profile.as_str(), page.next_cursor), ("A", "claude-main", None));
    let child = page.sessions.iter().find(|x| x.session.id == "s1.agent-x1").unwrap_or_else(|| panic!("{page:?}"));
    assert_eq!((child.session.parent.as_deref(), child.session.children.as_ref()), (Some("claude/claude-main/s1"), None));
    assert_eq!((one.session.parent.as_deref(), one.session.children.clone()), (None, Some(companion_proto::api::Family { n: 1, running: 0 })));
    // what this phone may do to each: a reply to the session, none to its sub-agent, and no Stop for a session
    // Harness Manager does not run
    let (may, sub) = (one.actions.as_ref().unwrap(), child.actions.as_ref().unwrap());
    assert_eq!((may.reply.ok, may.stop.ok, may.stop.reason.as_deref()), (true, false, Some(super::actions::NOT_RUNNING)));
    assert!(!sub.reply.ok && sub.reply.reason.as_deref().is_some_and(|w| w.contains("sub-agent")), "{sub:?}");
    let reply = Action { action_id: "walk-reply".into(), kind: ActionKind::Reply, target: Target { run: String::new(), ask_id: None, session: Some("claude/claude-main/s1".into()) }, state_version: 0, expires_at: now_ms() + 30_000, payload: json!({"text": "run the tests"}) };
    let sent = rt.block_on(c.act(&reply)).unwrap();
    assert_eq!((sent.status, sent.delivery.as_deref()), (Status::Accepted, Some("queued")), "{sent:?}");
    assert_eq!(rt.block_on(c.receipt("walk-reply")).unwrap(), Some(sent));
    // absent when none: an older phone reads the same items as before
    let plain = serde_json::to_value(&child.session).unwrap();
    assert!(plain.get("children").is_none() && serde_json::to_value(&one.session).unwrap().get("parent").is_none(), "{plain}");
    assert!(rt.block_on(c.sessions(Some(1))).unwrap().sessions.is_empty(), "past the last page");
    let tr = rt.block_on(c.transcript("claude", "claude-main", "s1", None)).unwrap();
    assert_eq!((tr.turns[0]["prompt"].as_str(), tr.next, tr.total), (Some("fix the build"), None, 1));
    assert!(rt.block_on(c.transcript("claude", "claude-main", "s1", Some(1))).unwrap().turns.is_empty());
    assert_eq!(refused(rt.block_on(c.transcript("codex", "claude-main", "s1", None))), 404, "another tool's session of that id");
    assert_eq!(refused(rt.block_on(c.transcript("claude", "claude-main", "../s1", None))), 404, "a name with a slash is one segment");
    let r = rt.block_on(c.requests()).unwrap();
    assert_eq!((r.requests.len(), r.actions.answer.ok), (0, true));
    let handle = "ab".repeat(24);
    assert_eq!(refused(rt.block_on(c.push_register("h-1"))), 400);
    assert_eq!(refused(rt.block_on(c.push_register(&"xy".repeat(24)))), 400);
    rt.block_on(c.push_register(&handle)).unwrap();
    let error = rt.block_on(c.push_register_signed(&handle, "bad-key")).unwrap_err().downcast::<Refused>().unwrap();
    assert_eq!((error.status, error.error.as_str()), (400, "the relay secret must be 64 hex digits"));
    let secret = "23".repeat(32);
    rt.block_on(c.push_register_signed(&handle, &secret)).unwrap();
    let slot: String = d.ctx.db.read(|c| Ok(c.query_row("select push_key_id from phones", [], |r| r.get(0))?)).unwrap();
    assert_eq!(crate::secrets::get_key(&crate::phones::push_target(&slot)), Some(secret));
    assert_eq!(d.ctx.db.read(|c| Ok(c.query_row("select relay_handle from phones", [], |r| r.get::<_, String>(0))?)).unwrap(), handle);
    assert_eq!(refused(rt.block_on(c.push_register(" "))), 400);
    rt.block_on(c.push_remove()).unwrap();
    assert_eq!(count(&d.ctx, "select count(*) from phones where relay_handle is not null"), 0);
    assert_eq!(crate::secrets::get_key(&crate::phones::push_target(&slot)), None);
    assert!(!rt.block_on(c.hello()).unwrap().push_needs_reregistering);
    assert_eq!(rt.block_on(c.receipt("never-sent")).unwrap(), None);
    // a phone is refused on every computer route
    let me = d.ctx.settings.device_id.clone();
    for path in ["/v1/hello".to_string(), format!("/v1/chunks/{me}"), format!("/v1/chunk/{me}/x.jsonl"), "/v1/presence".into(), format!("/v1/transcript/{me}/claude/claude-main/s1"), "/v1/vault".into()] {
        assert_eq!(full.status_of(&path), 403, "{path}");
    }

    // summaries only: no transcripts, no actions, no computer routes
    let small = pair(&rt, &d, json!({"summaries": true, "transcripts": false, "control": false}));
    assert!(rt.block_on(small.c.overview()).is_ok());
    let key = one.session.project_key.as_deref().unwrap();
    let project = rt.block_on(small.c.project(key)).unwrap();
    assert_eq!((project.key.as_str(), project.computer.name.as_str(), project.daily_tokens.len()), (key, "A", 30));
    assert_eq!(refused(rt.block_on(small.c.project("missing"))), 404);
    // A new reader can still distinguish a desktop predating these histories from one reporting no events.
    let mut old = serde_json::to_value(fixture).unwrap();
    for field in ["past_resets", "run_outs"] { old.as_object_mut().unwrap().remove(field); }
    let old: companion_proto::api::Account = serde_json::from_value(old).unwrap();
    assert_eq!((old.past_resets, old.run_outs), (None, None));
    assert!(!rt.block_on(small.c.requests()).unwrap().actions.answer.ok);
    assert_eq!(refused(rt.block_on(small.c.transcript("claude", "claude-main", "s1", None))), 403);
    let act = Action { action_id: "x".into(), kind: ActionKind::Stop, target: Target { run: "1:2".into(), ask_id: None, session: None }, state_version: 0, expires_at: now_ms() + 30_000, payload: json!({}) };
    assert_eq!(refused(rt.block_on(small.c.act(&act))), 403);
    assert_eq!(refused(rt.block_on(small.c.receipt("x"))), 403);
    for path in ["/v1/hello".to_string(), format!("/v1/chunks/{me}"), "/v1/presence".into(), "/v1/vault".into()] { assert_eq!(small.status_of(&path), 403, "{path}"); }
    // nothing granted: hello and the push handle only
    let none = pair(&rt, &d, json!({"summaries": false, "transcripts": false, "control": false}));
    assert!(rt.block_on(none.c.hello()).is_ok());
    rt.block_on(none.c.push_register(&"cd".repeat(24))).unwrap();
    assert_eq!(refused(rt.block_on(none.c.overview())), 403);
    assert_eq!(refused(rt.block_on(none.c.accounts())), 403);
    assert_eq!(refused(rt.block_on(none.c.project(key))), 403);
    assert_eq!(refused(rt.block_on(none.c.sessions(None))), 403);
    assert_eq!(refused(rt.block_on(none.c.requests())), 403);
    assert!(rt.block_on(none.c.events()).is_err(), "no events without Summaries");
    // a grant switched off holds at the next request, on the same kept connection
    crate::phones::set_grants(&d.ctx, &full.me.id, &json!({"transcripts": false})).unwrap();
    assert_eq!(refused(rt.block_on(c.transcript("claude", "claude-main", "s1", None))), 403);
}

#[test]
fn a_paired_computer_is_refused_on_the_companion_api() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (desk(t.path(), "A"), desk(t.path(), "B"));
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    b.rt.pair_join(&b.ctx, v["code"].as_str().unwrap(), v["host_hint"].as_str()).unwrap();
    let peer = crate::journal::peers(&b.ctx).unwrap().remove(0);
    let c = crate::sync::peer::client::Client::connect(&identity::load(&b.ctx).unwrap(), &peer.cert_pem, "127.0.0.1", a.ctx.settings.listen_port).unwrap();
    assert!(c.json("/v1/hello").unwrap().is_some(), "the computer routes answer it");
    for path in ["/c1/hello", "/c1/overview", "/c1/requests"] {
        let e = c.json(path).unwrap_err();
        assert!(format!("{e:#}").contains("403"), "{path}: {e:#}");
    }
}

#[test]
fn revoking_a_phone_closes_its_open_events_and_refuses_it_from_then_on() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    rt.block_on(async {
        let mut ev = p.c.events().await.expect("the socket opens");
        let (first, update) = tokio::time::timeout(Duration::from_secs(5), ev.next()).await.unwrap().unwrap().unwrap();
        assert_eq!((first.kind.as_str(), update), ("needs", Update::Needs(vec![])));
        assert_eq!(crate::phones::list(&d.ctx).unwrap()[0]["route"], "direct");
        let (ctx, id) = (d.ctx.clone(), p.me.id.clone());
        let v = tokio::task::spawn_blocking(move || crate::phones::revoke(&ctx, &id).unwrap()).await.unwrap();
        assert_eq!(v["acks"], json!({"connection": true, "hub": null, "push": null}));
        // the socket ends at once: cut under its TLS session, or told `revoked` first
        let end = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match ev.next().await {
                    Some(Ok((_, Update::Revoked))) => continue,
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => return,
                }
            }
        }).await;
        assert!(end.is_ok(), "the socket stayed open after revoke");
        let e = p.c.resume().await.unwrap_err();
        assert!(e.downcast_ref::<Refused>().is_none(), "refused at the handshake, not by a route: {e:#}");
    });
    assert_eq!(crate::phones::list(&d.ctx).unwrap()[0]["route"], Value::Null);
}

// ---------- actions: a run and its open request as `hrm run` and its hook leave them, the hook being this process ----------

/// A live run waiting on a permission request; answers (run, ask id, state version).
pub(super) fn waiting(ctx: &Ctx, expires_in: i64) -> (String, String, i64) {
    let pid = std::process::id();
    let started = crate::procs::start_ms(pid).unwrap();
    let (run, ask) = (format!("{pid}:{}", crate::util::uuid4()), crate::util::uuid4());
    ctx.db.with(|c| {
        c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state, version) values(?, ?, ?, 'work', 'claude', 's-1', 'waiting', 3)", params![run, pid, started])?;
        c.execute("insert into run_ask(id, run, kind, tool, what, created, expires, hook_pid, hook_started) values(?, ?, 'permission', 'Bash', 'npm test', ?, ?, ?, ?)",
            params![ask, run, now_ms(), now_ms() + expires_in, pid, started])?;
        Ok(())
    }).unwrap();
    (run, ask, 3)
}

pub(super) fn answer(run: &str, ask: &str, version: i64, id: &str) -> Action {
    Action { action_id: id.into(), kind: ActionKind::Answer, target: Target { run: run.into(), ask_id: Some(ask.into()), session: None }, state_version: version, expires_at: now_ms() + 30_000, payload: json!({"behavior": "allow"}) }
}

pub(super) fn ask_state(ctx: &Ctx, ask: &str) -> (String, String) { ctx.db.read(|c| Ok(c.query_row("select state, answer from run_ask where id = ?", [ask], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap() }

#[test]
fn desktop_snapshots_wake_once_and_report_permanent_rejection_to_the_enrolled_phone() {
    use axum::{body::Bytes, http::{HeaderMap, StatusCode}, routing::post, Router};
    use companion_proto::push as wire;
    use std::sync::atomic::{AtomicU16, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let d = desk(dir.path(), "desktop");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let ctx = Arc::new(crate::service::settings_set(&d.ctx, "push_relay_url", json!(format!("http://{}", listener.local_addr().unwrap()))).unwrap());
    let reply = Arc::new(AtomicU16::new(204));
    let status = reply.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let server = Router::new().route(wire::WAKE_PATH, post(move |headers: HeaderMap, body: Bytes| {
        tx.send((headers, body)).unwrap();
        let code = status.load(Ordering::SeqCst);
        async move { StatusCode::from_u16(code).unwrap() }
    }));
    rt.spawn(async move { axum::serve(listener, server).await.unwrap() });
    let key = [7u8; 32];
    let handle = "ab".repeat(24);
    let mut last = vec![];
    for code in [204, 503, 404, 410] {
        rt.block_on(p.c.push_register_signed(&handle, &hex::encode(key))).unwrap();
        assert!(!rt.block_on(p.c.hello()).unwrap().push_needs_reregistering);
        let slot: String = ctx.db.read(|c| Ok(c.query_row("select push_key_id from phones", [], |r| r.get(0))?)).unwrap();
        reply.store(code, Ordering::SeqCst);
        let (_, ask, _) = waiting(&ctx, 60_000);
        let now = crate::hooks::runs(&ctx).unwrap();
        rt.block_on(super::push::notify(ctx.clone(), super::push::new_requests(&last, &now))).unwrap();
        rt.block_on(super::push::notify(ctx.clone(), super::push::new_requests(&now, &now))).unwrap();
        rt.block_on(super::push::notify(ctx.clone(), super::push::new_requests(&[], &now))).unwrap();
        last = now;
        let (headers, body) = rx.try_recv().unwrap();
        assert!(rx.try_recv().is_err());
        let ts = headers[wire::TIMESTAMP].to_str().unwrap().parse().unwrap();
        assert_eq!(headers[wire::SIGNATURE].to_str().unwrap(), wire::signature(&key,"POST",wire::WAKE_PATH,ts,&body));
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"relay_handle":handle,"kind":"needs","collapse_id":ask}));
        let rejected = matches!(code, 404 | 410);
        assert_eq!(rt.block_on(p.c.hello()).unwrap().push_needs_reregistering, rejected);
        assert_eq!(crate::secrets::get_key(&crate::phones::push_target(&slot)).is_none(), rejected);
        assert_eq!(count(&ctx,"select count(*) from phones where relay_handle is null and push_key_id is null"), i64::from(rejected));
        if rejected {
            rt.block_on(p.c.push_register_signed(&handle,&hex::encode(key))).unwrap();
            crate::phones::rejected_push(&ctx,&slot).unwrap();
            assert!(!rt.block_on(p.c.hello()).unwrap().push_needs_reregistering, "a late response cannot clear a replacement");
        }
    }
    rt.block_on(p.c.push_remove()).unwrap();
}

#[test]
fn limit_wakes_reach_the_phones_with_summaries_once_and_the_hello_names_the_relay() {
    use axum::{body::Bytes, routing::post, Router};
    use companion_proto::push as wire;
    let dir = tempfile::tempdir().unwrap();
    let d = desk(dir.path(), "limits");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    assert_eq!(rt.block_on(p.c.hello()).unwrap().push_relay_url, None, "no relay set: the phone is given none to register with");
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let relay = format!("http://{}", listener.local_addr().unwrap());
    let ctx = Arc::new(crate::service::settings_set(&d.ctx, "push_relay_url", json!(relay)).unwrap());
    assert_eq!(rt.block_on(p.c.hello()).unwrap().push_relay_url.as_deref(), Some(relay.as_str()));
    let (tx, rx) = std::sync::mpsc::channel();
    let server = Router::new().route(wire::WAKE_PATH, post(move |body: Bytes| { tx.send(serde_json::from_slice::<Value>(&body).unwrap()).unwrap(); async { axum::http::StatusCode::NO_CONTENT } }));
    rt.spawn(async move { axum::serve(listener, server).await.unwrap() });
    // one phone with Summaries, one without: a limit is a summary
    let (seen, blind) = ("ab".repeat(24), "cd".repeat(24));
    rt.block_on(p.c.push_register_signed(&seen, &hex::encode([7u8; 32]))).unwrap();
    let q = pair(&rt, &d, json!({"summaries": false}));
    rt.block_on(q.c.push_register_signed(&blind, &hex::encode([8u8; 32]))).unwrap();
    let now = now_ms();
    let low = vec![("work|week".to_string(), 12, Some(now + 3_600_000))];
    rt.block_on(super::push::wake_limits(ctx.clone(), low.clone(), now)).unwrap();
    let wake = rx.try_recv().unwrap();
    assert_eq!((wake["relay_handle"].as_str(), wake["kind"].as_str()), (Some(seen.as_str()), Some("low")));
    assert_eq!(wake["collapse_id"], json!(format!("low-{}", now / 60_000)), "the kind and the minute: nothing of the account");
    assert!(rx.try_recv().is_err(), "the phone without Summaries is not woken");
    // read again, and after a restart (the state is in the database): told once
    rt.block_on(super::push::wake_limits(ctx.clone(), low.clone(), now + 60_000)).unwrap();
    let again = Arc::new(Ctx::open_at(&ctx.data, &ctx.home).unwrap());
    rt.block_on(super::push::wake_limits(again.clone(), low, now + 120_000)).unwrap();
    assert!(rx.try_recv().is_err());
    rt.block_on(super::push::wake_limits(again.clone(), vec![("work|week".to_string(), 100, None)], now + 3_600_000)).unwrap();
    assert_eq!(rx.try_recv().unwrap()["kind"], "reset");
    assert!(rx.try_recv().is_err());
    // a session moved to another account at a limit: the same phone is woken, with the kind and the switch's time
    rt.block_on(super::push::notify_switch(again, now)).unwrap();
    let wake = rx.try_recv().unwrap();
    assert_eq!((wake["relay_handle"].as_str(), wake["kind"].as_str(), &wake["collapse_id"]), (Some(seen.as_str()), Some("switch"), &json!(format!("switch-{now}"))));
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_desktop_upgrade_moves_existing_secrets_and_retires_them_on_repair_or_revocation() {
    let dir = tempfile::tempdir().unwrap();
    let d = desk(dir.path(), "upgrade");
    let p = enrolled(&d.ctx, true);
    let handle = "ab".repeat(24);
    let secret = "12".repeat(32);
    d.ctx.db.with(|c| {
        c.execute("alter table phones add column relay_secret text", [])?;
        c.execute("update phones set relay_handle=?,relay_secret=?", params![handle,secret])?;
        c.execute_batch("pragma wal_checkpoint(truncate)")?;
        Ok(())
    }).unwrap();
    let ctx = Ctx::open_at(&d.ctx.data,&d.ctx.home).unwrap();
    assert_eq!(count(&ctx,"select count(*) from pragma_table_info('phones') where name='relay_secret'"),0);
    let bytes = std::fs::read(ctx.data.join("hm.db")).unwrap();
    assert!(!bytes.windows(secret.len()).any(|chunk| chunk == secret.as_bytes()));
    let slot = || ctx.db.read(|c| Ok(c.query_row("select push_key_id from phones", [], |r| r.get::<_,String>(0))?)).unwrap();
    let migrated = crate::phones::push_target(&slot());
    assert_eq!(crate::secrets::get_key(&migrated).as_deref(),Some(secret.as_str()));
    let again = PhoneIdentity::from_secrets(&p.id,&[5;32],&[6;32]).unwrap();
    crate::phones::add(&ctx,&pairing::PhonePayload::of(&again,"Phone","ios").unwrap(),Grants::default()).unwrap();
    assert!(crate::secrets::get_key(&migrated).is_none());
    let current = crate::phones::get(&ctx,&p.id).unwrap().unwrap();
    crate::phones::set_push(&ctx,&current,Some(&handle),Some(&secret)).unwrap();
    let retired = crate::phones::push_target(&slot());
    crate::phones::revoke(&ctx,&p.id).unwrap();
    assert!(crate::secrets::get_key(&retired).is_none());
}

#[test]
fn the_action_contract_holds_without_a_terminal() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({"control": true}));
    let act = |a: Action| rt.block_on(p.c.act(&a)).unwrap();

    // the request is listed with the version an answer must name
    let (run, ask, v) = waiting(&d.ctx, 60_000);
    let reqs = rt.block_on(p.c.requests()).unwrap();
    assert_eq!((reqs.requests[0].ask_id.as_str(), reqs.requests[0].state_version, reqs.requests[0].what.as_str()), (ask.as_str(), v, "npm test"));
    assert_eq!(rt.block_on(p.c.overview()).unwrap().needs_you, 1);
    let mine = rt.block_on(p.c.sessions(None)).unwrap();
    assert!(mine.sessions.iter().all(|s| s.run.is_none()), "no session file for this run: {mine:?}");

    // accepted, once: the same action_id again is the stored receipt and changes nothing
    let first = act(answer(&run, &ask, v, "a-1"));
    assert_eq!((first.status, first.detail.as_str()), (Status::Accepted, "Sent to the session. If the terminal answered first, nothing changed."));
    assert_eq!(ask_state(&d.ctx, &ask), ("answered".into(), "allow".into()));
    d.ctx.db.with(|c| Ok(c.execute("update run_ask set answer = 'deny-marker' where id = ?", [&ask])?)).unwrap();
    assert_eq!(act(answer(&run, &ask, v, "a-1")), first);
    assert_eq!(ask_state(&d.ctx, &ask).1, "deny-marker", "nothing done again");
    assert_eq!(rt.block_on(p.c.receipt("a-1")).unwrap(), Some(first.clone()), "the receipt for delivery unknown");

    // the terminal answered first: the request closed and the version moved on
    let (run, ask, v) = waiting(&d.ctx, 60_000);
    d.ctx.db.with(|c| { c.execute("update run_ask set state = 'closed' where id = ?", [&ask])?; c.execute("update run_state set state = 'working', version = version + 1 where run = ?", [&run])?; Ok(()) }).unwrap();
    assert_eq!(act(answer(&run, &ask, v, "a-2")).status, Status::AlreadyHandled);

    // expiry: the request's, and the action's own while the phone unlocked
    let (run, ask, v) = waiting(&d.ctx, -1);
    assert_eq!(act(answer(&run, &ask, v, "a-3")).status, Status::Expired);
    let (run, ask, v) = waiting(&d.ctx, 60_000);
    let mut late = answer(&run, &ask, v, "a-4");
    late.expires_at = now_ms() - 1;
    assert_eq!(act(late).status, Status::Expired);
    assert_eq!(ask_state(&d.ctx, &ask).0, "open", "an expired action does nothing");

    // a state the phone did not see
    assert_eq!(act(answer(&run, &ask, v + 1, "a-5")).status, Status::Expired);

    // two answers at once, from two phones: one is accepted
    let other = pair(&rt, &d, json!({"control": true}));
    let (a1, a2) = (answer(&run, &ask, v, "b-1"), answer(&run, &ask, v, "b-2"));
    let (r1, r2) = rt.block_on(async { tokio::join!(p.c.act(&a1), other.c.act(&a2)) });
    let (r1, r2) = (r1.unwrap(), r2.unwrap());
    let mut both = [r1.status, r2.status];
    both.sort_by_key(|s| s.as_str());
    assert_eq!(both, [Status::Accepted, Status::AlreadyHandled], "{r1:?} {r2:?}");
    // another phone's action id is not this phone's receipt
    assert_eq!(rt.block_on(other.c.receipt("a-1")).unwrap(), None);

    // a Stop for a run outside Harness Manager's own terminal, and a reply to a session that is not there: refused,
    // each with its reason
    let (run, _, v) = waiting(&d.ctx, 60_000);
    let r = act(act_now(ActionKind::Stop, &run, v, "c-stop", json!({})));
    assert_eq!((r.status, r.detail.as_str()), (Status::Unavailable, super::actions::NO_TERMINAL));
    let r = act(Action { action_id: "c-reply".into(), kind: ActionKind::Reply, target: Target { run: String::new(), ask_id: None, session: Some("claude/work/s-1".into()) }, state_version: 0, expires_at: now_ms() + 30_000, payload: json!({"text": "go on"}) });
    assert!(r.status == Status::Unavailable && r.detail.contains("no session s-1 under work"), "{r:?}");

    // Control taken away between the screen and the tap
    crate::phones::set_grants(&d.ctx, &p.me.id, &json!({"control": false})).unwrap();
    assert_eq!(refused(rt.block_on(p.c.act(&answer(&run, "x", v, "d-1")))), 403);
    assert!(count(&d.ctx, "select count(*) from phone_actions") >= 9, "each receipt kept");
}

// ---------- the security review's findings (Codex review of 7a8cc09), one test each where a test can show it ----------

/// A phone enrolled straight into the table (no network), with `grants`: for the tests that call `act` directly.
fn enrolled(ctx: &Ctx, control: bool) -> crate::phones::Phone {
    let me = PhoneIdentity::generate().unwrap();
    crate::phones::add(ctx, &pairing::PhonePayload::of(&me, "Pixel", "android").unwrap(), Grants { summaries: true, transcripts: true, control }).unwrap();
    crate::phones::get(ctx, &me.id).unwrap().unwrap()
}

/// A live run (this process) working in an owned terminal that is not there: an action is claimed and dispatched,
/// and the dispatch fails without reaching anything.
fn working(ctx: &Ctx) -> (String, i64) {
    let pid = std::process::id();
    let run = format!("{pid}:{}", crate::util::uuid4());
    ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness, session_id, state, version, terminal_port, terminal_token) values(?, ?, ?, 'work', 'claude', 's-2', 'working', 5, 9, x'00')",
        params![run, pid, crate::procs::start_ms(pid).unwrap()])?)).unwrap();
    (run, 5)
}

fn act_now(kind: ActionKind, run: &str, version: i64, id: &str, payload: Value) -> Action {
    Action { action_id: id.into(), kind, target: Target { run: run.into(), ask_id: None, session: None }, state_version: version, expires_at: now_ms() + 30_000, payload }
}

fn dispatched() -> usize { super::actions::DISPATCHED.with(|d| d.get()) }

/// #1: a phone paired again under the same id is a new enrollment: the earlier certificate's open connection does
/// not get the new grants, and the earlier enrollment's receipts are not the new one's.
#[test]
fn a_phone_paired_again_cuts_the_earlier_enrollment_and_keeps_its_receipts_apart() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let old = pair(&rt, &d, json!({"control": true}));
    let r = rt.block_on(old.c.act(&act_now(ActionKind::Stop, "1:2", 0, "old-1", json!({})))).unwrap();
    assert_eq!(rt.block_on(old.c.receipt("old-1")).unwrap(), Some(r));
    crate::phones::set_grants(&d.ctx, &old.me.id, &json!({"control": false})).unwrap();
    assert!(rt.block_on(old.c.hello()).is_ok(), "the old connection is open and kept");
    // the same phone id, another key, paired again with Control
    let new = pair_as(&rt, &d, PhoneIdentity::from_secrets(&old.me.id, &[3; 32], &[4; 32]).unwrap(), json!({"control": true}));
    assert!(rt.block_on(old.c.act(&act_now(ActionKind::Stop, "1:2", 0, "old-2", json!({})))).is_err(), "the earlier enrollment gained Control");
    assert_eq!(rt.block_on(new.c.receipt("old-1")).unwrap(), None, "the earlier enrollment's receipt");
    assert_eq!(count(&d.ctx, "select count(*) from phone_actions where action_id = 'old-2'"), 0);
}

/// #2: the receipt is reserved before dispatch; one whose outcome was never written reads `unknown`, and the same
/// id again is not dispatched again.
#[test]
fn an_action_whose_outcome_was_never_written_reads_unknown_and_is_not_sent_again() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    let (run, ask, v) = waiting(&ctx, 60_000);
    let before = dispatched();
    super::actions::CRASH_AFTER_DISPATCH.with(|c| c.set(true));
    assert!(super::actions::act(&ctx, &p, &answer(&run, &ask, v, "crash-1")).is_err(), "the process ended after the dispatch");
    assert_eq!(dispatched(), before + 1);
    let again = super::actions::act(&ctx, &p, &answer(&run, &ask, v, "crash-1")).unwrap();
    assert_eq!(again.status, Status::Unknown, "{again:?}");
    assert_eq!(dispatched(), before + 1, "never dispatched twice");
}

/// #3: what changes between the claim and the dispatch holds: Control taken away, the deadline passed, or the run
/// moved.
#[test]
fn control_withdrawn_the_deadline_passed_or_the_run_moved_after_the_claim_stops_the_dispatch() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Arc::new(Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap());
    let p = enrolled(&ctx, true);
    let before = dispatched();
    let (run, ask, v) = waiting(&ctx, 60_000);
    let (c2, id) = (ctx.clone(), p.id.clone());
    super::actions::BEFORE_DISPATCH.with(|b| *b.borrow_mut() = Some(Box::new(move || { crate::phones::set_grants(&c2, &id, &json!({"control": false})).unwrap(); })));
    let r = super::actions::act(&ctx, &p, &answer(&run, &ask, v, "g-1")).unwrap();
    assert_eq!((r.status, r.detail.as_str(), dispatched()), (Status::Unavailable, "Control is not granted to this phone", before));
    crate::phones::set_grants(&ctx, &p.id, &json!({"control": true})).unwrap();
    let (run, ask, v) = waiting(&ctx, 60_000);
    let mut late = answer(&run, &ask, v, "g-2");
    late.expires_at = now_ms() + 50;
    super::actions::BEFORE_DISPATCH.with(|b| *b.borrow_mut() = Some(Box::new(|| std::thread::sleep(Duration::from_millis(80)))));
    assert_eq!((super::actions::act(&ctx, &p, &late).unwrap().status, dispatched()), (Status::Expired, before));
    let (run, ask, v) = waiting(&ctx, 60_000);
    let (c2, r2) = (ctx.clone(), run.clone());
    super::actions::BEFORE_DISPATCH.with(|b| *b.borrow_mut() = Some(Box::new(move || {
        c2.db.with(|c| Ok(c.execute("update run_state set version = version + 1 where run = ?", [&r2])?)).unwrap();
    })));
    assert_eq!((super::actions::act(&ctx, &p, &answer(&run, &ask, v, "g-3")).unwrap().status, dispatched()), (Status::Expired, before));
    assert_eq!(ask_state(&ctx, &ask).0, "open");
}

/// #4: an approval that comes once the code expired stores nothing, and says so.
#[test]
fn an_approval_after_the_code_expired_stores_nothing() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let (_, j) = joined(&rt, &d);
    d.rt.with_phone_host(|h| h.run_out()).unwrap();
    let e = d.rt.phone_pair_approve(&d.ctx, &attempt(&d), &json!({"control": true})).unwrap_err();
    assert!(format!("{e:#}").contains("expired"), "{e:#}");
    assert_eq!(count(&d.ctx, "select count(*) from phones"), 0);
    assert_eq!(d.rt.phone_pair_status().unwrap()["state"], "expired");
    assert_eq!(rt.block_on(j.result()).unwrap(), Outcome::Expired);
}

/// #5: the owner's decision names the attempt it was taken on; a cancelled attempt's expiry says nothing.
#[test]
fn a_decision_names_the_pairing_it_was_taken_on() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let (_, _a) = joined(&rt, &d);
    let first = attempt(&d);
    let (_, b) = joined(&rt, &d);
    let second = attempt(&d);
    assert_ne!(first, second);
    assert!(d.events.lock().unwrap().iter().filter(|(k, _)| k == "phones-pairing").all(|(_, v)| v["attempt"].is_string()), "events carry the attempt");
    for e in [d.rt.phone_pair_approve(&d.ctx, &first, &json!({"control": true})).unwrap_err(), d.rt.phone_pair_refuse(&first).unwrap_err(), d.rt.phone_pair_cancel(&first).unwrap_err()] {
        assert!(format!("{e:#}").contains("no longer shown"), "{e:#}");
    }
    assert_eq!(count(&d.ctx, "select count(*) from phones"), 0, "the first attempt's grants did not land on the second phone");
    d.rt.phone_pair_approve(&d.ctx, &second, &json!({})).unwrap();
    assert!(matches!(rt.block_on(b.result()).unwrap(), Outcome::Approved(_)));
    // a cancelled attempt's own expiry publishes nothing
    let events = Arc::new(Mutex::new(0));
    let e2 = events.clone();
    let h = crate::sync::peer::pairing::start_phone(d.ctx.clone(), rt.handle(), Ipv4Addr::LOCALHOST.into(), None, Arc::new(move |_, _| *e2.lock().unwrap() += 1)).unwrap();
    h.cancel();
    rt.block_on(h.expire_now());
    assert_eq!(*events.lock().unwrap(), 0);
}

/// #6: a certificate is enrolled only when it is made for the key sent with it, and only once across phones and
/// computers; a computer is not stored with a phone's certificate either.
#[test]
fn a_certificate_not_made_for_its_key_or_already_in_use_is_not_enrolled() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (desk(t.path(), "A"), desk(t.path(), "B"));
    let g = Grants::default();
    let (x, y) = (PhoneIdentity::generate().unwrap(), PhoneIdentity::generate().unwrap());
    let mut p = pairing::PhonePayload::of(&x, "X", "ios").unwrap();
    p.pubkey = y.pubkey();
    assert!(format!("{:#}", crate::phones::add(&a.ctx, &p, g).unwrap_err()).contains("not made for its key"));
    // a paired computer's certificate, with its own key, offered as a phone
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    b.rt.pair_join(&b.ctx, v["code"].as_str().unwrap(), v["host_hint"].as_str()).unwrap();
    let bid = identity::load(&b.ctx).unwrap();
    let as_phone = pairing::PhonePayload { id: "phone-b".into(), name: "B".into(), platform: "ios".into(), cert_pem: bid.cert_pem.clone(), pubkey: bid.pubkey(), x25519: x.x25519_public() };
    assert!(format!("{:#}", crate::phones::add(&a.ctx, &as_phone, g).unwrap_err()).contains("already belongs"));
    // one certificate under two phone ids
    crate::phones::add(&a.ctx, &pairing::PhonePayload::of(&x, "X", "ios").unwrap(), g).unwrap();
    let mut twin = pairing::PhonePayload::of(&x, "X2", "ios").unwrap();
    twin.id = "another-id".into();
    assert!(crate::phones::add(&a.ctx, &twin, g).is_err());
    // and a computer offering a phone's certificate
    let xp = pairing::PhonePayload::of(&x, "X", "ios").unwrap();
    let as_peer = json!({"id": "dev-x", "name": "X", "cert_pem": xp.cert_pem, "pubkey": xp.pubkey, "address_hint": "x:1"});
    assert!(crate::sync::peer::pairing::store_peer(&a.ctx, &as_peer, "").is_err());
    assert_eq!(count(&a.ctx, "select count(*) from phones"), 1);
}

/// #7: a request shows its command or file and a question's text and options (with Transcripts), never an edit's content.
#[test]
fn summaries_show_a_requests_question_and_options_but_never_its_tool_input() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({"summaries": true, "transcripts": true, "control": false}));
    let pid = std::process::id();
    let started = crate::procs::start_ms(pid).unwrap();
    let questions = json!([{"question": "Which?", "header": "H", "multiSelect": false, "options": [{"label": "A", "description": "a", "secret": "S1"}]}]);
    d.ctx.db.with(|c| {
        c.execute("insert into run_state(run, pid, started, profile, harness, state) values('r1', ?1, ?2, 'w', 'claude', 'waiting'), ('r2', ?1, ?2, 'w', 'claude', 'waiting')", params![pid, started])?;
        c.execute("insert into run_ask(id, run, kind, tool, what, input, created, expires, hook_pid, hook_started) values('k1', 'r1', 'permission', 'Write', 'notes.txt', ?1, ?3, ?4, ?5, ?6),
            ('k2', 'r2', 'question', 'AskUserQuestion', 'Which?', ?2, ?3, ?4, ?5, ?6)",
            params![json!({"file_path": "notes.txt", "content": "THE-FILE-BODY"}).to_string(), json!({"questions": questions}).to_string(), now_ms(), now_ms() + 60_000, pid, started])?;
        Ok(())
    }).unwrap();
    let r = rt.block_on(p.c.requests()).unwrap();
    let text = serde_json::to_string(&r).unwrap();
    assert!(!text.contains("THE-FILE-BODY") && !text.contains("S1") && !text.contains("\"header\""), "{text}");
    let perm = r.requests.iter().find(|x| x.ask_id == "k1").unwrap();
    assert_eq!((perm.what.as_str(), &perm.input), ("notes.txt", &json!({})));
    let q = r.requests.iter().find(|x| x.ask_id == "k2").unwrap();
    assert_eq!(q.input, json!({"questions": [{"question": "Which?", "multiSelect": false, "options": [{"label": "A", "description": "a"}]}]}));
}

/// A phone approves only what it was shown: a web address and an MCP tool's arguments come with the request, an edit
/// says that its change does not, and one too long to show whole is the computer's to answer.
#[test]
fn a_permission_says_what_it_does_and_one_that_cannot_be_shown_is_refused_from_a_phone() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    let ask = |tool: &str, input: Value| {
        // the hook lets a request go once the app's heartbeat is 3 s old: a loaded test run must not get there first
        crate::hooks::heartbeat(&ctx).unwrap();
        let (run, _) = working(&ctx);
        let (data, r, ev) = (ctx.data.join("hm.db"), run.clone(), json!({"hook_event_name": "PermissionRequest", "session_id": "s-2", "tool_name": tool, "tool_input": input}));
        let hook = std::thread::spawn(move || { let c = rusqlite::Connection::open(data).unwrap(); c.busy_timeout(std::time::Duration::from_secs(5)).unwrap(); crate::hooks::handle(&c, &r, &ev, std::time::Duration::from_secs(20)).unwrap() });
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let req = loop {
            crate::hooks::heartbeat(&ctx).unwrap();
            if let Some(q) = super::requests_of(&ctx, true).unwrap().into_iter().find(|q| q.run == run) { break q; }
            assert!(std::time::Instant::now() < end, "the request never showed");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let r = super::actions::act(&ctx, &p, &answer(&req.run, &req.ask_id, req.state_version, &format!("w-{tool}"))).unwrap();
        if r.status != Status::Accepted { crate::hooks::answer(&ctx, &req.ask_id, &json!({"behavior": "deny"})).unwrap(); }
        hook.join().unwrap();
        (req, r)
    };
    let (q, r) = ask("WebFetch", json!({"url": "https://example.com/x", "prompt": "Read it"}));
    assert!(q.what.contains("url: https://example.com/x") && q.left_out.is_none() && q.at_computer.is_none(), "{q:?}");
    assert_eq!(r.status, Status::Accepted, "{r:?}");
    let (q, r) = ask("mcp__db__run", json!({"sql": "drop table t"}));
    assert_eq!((q.what.as_str(), r.status), ("sql: drop table t", Status::Accepted));
    let (q, r) = ask("Write", json!({"file_path": "a.txt", "content": "BODY"}));
    assert_eq!((q.what.as_str(), q.left_out.as_deref(), r.status), ("a.txt", Some("change"), Status::Accepted));
    let (q, r) = ask("mcp__db__put", json!({"body": "x".repeat(10_000)}));
    assert_eq!((q.left_out.as_deref(), q.at_computer.as_deref()), (Some("input"), Some(super::TOO_LONG)));
    assert_eq!((r.status, r.detail.as_str()), (Status::Unavailable, super::TOO_LONG));
}

/// A request's command, description, question and options, and every session title, can hold what the person typed
/// (a key included): a phone sees them only with Transcripts. Without it a request shows its kind, where it waits and
/// for how long, and "Open it at the computer to see what it asks"; sessions show no title; and an answer from it is
/// refused even with Control, since it cannot read what it would answer. The hub mailbox's snapshot is built by the
/// same function.
#[test]
fn a_phone_without_transcripts_sees_that_a_request_waits_but_not_what_it_asks() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    claude_account(&d.ctx);
    let cwd = t.path().join("proj");
    std::fs::create_dir_all(&cwd).unwrap();
    session_file(&d.ctx, &cwd, "s-key", "deploy with OPENAI_API_KEY=sk-proj-abcdefghijklmnop please");
    crate::index::refresh(&d.ctx, crate::index::Scope::All).unwrap();
    let rt = phone_rt();
    let brief = pair(&rt, &d, json!({"summaries": true, "transcripts": false, "control": true}));
    let full = pair(&rt, &d, json!({"summaries": true, "transcripts": true, "control": true}));
    let pid = std::process::id();
    let started = crate::procs::start_ms(pid).unwrap();
    let cmd = "hrm ring enter ABCD-EFGH-IJKL-MNOP";
    let questions = json!({"questions": [{"question": "Use TOKEN=abc123?", "options": [{"label": "Yes", "description": "sends GITHUB_TOKEN=ghx123"}, {"label": "No"}]}]}).to_string();
    d.ctx.db.with(|c| {
        for r in ["r1", "r2"] {
            c.execute("insert into run_state(run, pid, started, profile, harness, session_id, cwd, state) values(?1, ?2, ?3, 'claude-main', 'claude', 's-key', ?4, 'waiting')", params![r, pid, started, cwd.to_string_lossy()])?;
        }
        c.execute("insert into run_ask(id, run, kind, tool, what, input, created, expires, hook_pid, hook_started) values('k1', 'r1', 'permission', 'Bash', ?1, ?2, ?4, ?5, ?6, ?7),
            ('k2', 'r2', 'question', 'AskUserQuestion', 'Use TOKEN=abc123?', ?3, ?4, ?5, ?6, ?7)",
            params![cmd, json!({"command": cmd, "description": "Enter the key sk-ant-api03-abcdefgh"}).to_string(), questions, now_ms(), now_ms() + 60_000, pid, started])?;
        Ok(())
    }).unwrap();
    let secrets = ["abcdefghijklmnop", "ABCD-EFGH", "abc123", "ghx123", "api03", "deploy with"];
    // Summaries alone: that a request waits, of which kind, where, for how long; nothing it asks
    let r = rt.block_on(brief.c.requests()).unwrap();
    let text = serde_json::to_string(&r).unwrap();
    for s in secrets { assert!(!text.contains(s), "{s} in {text}"); }
    for id in ["k1", "k2"] {
        let q = r.requests.iter().find(|x| x.ask_id == id).unwrap();
        assert_eq!((q.what.as_str(), q.tool.as_str(), &q.input, q.title.as_deref(), q.description.as_deref(), q.last_line.as_deref()), ("", "", &json!({}), None, None, None), "{id}");
        assert_eq!((q.at_computer.as_deref(), q.profile.as_str(), q.cwd.as_str()), (Some(super::OPEN_AT_COMPUTER), "claude-main", cwd.to_string_lossy().as_ref()));
    }
    assert_eq!(r.requests.iter().map(|q| q.kind.as_str()).collect::<Vec<_>>().len(), 2);
    assert!(!r.actions.answer.ok && r.actions.answer.reason.as_deref().is_some_and(|w| w.contains("Transcripts")), "{:?}", r.actions.answer);
    let sessions = serde_json::to_string(&rt.block_on(brief.c.sessions(None)).unwrap()).unwrap();
    assert!(!sessions.contains("deploy with") && !sessions.contains("abcdefghijklmnop"), "{sessions}");
    // the hub mailbox's snapshot lists requests through the same function, with the phone's own grant
    let snap = serde_json::to_string(&super::requests_of(&d.ctx, false).unwrap()).unwrap();
    for s in secrets { assert!(!snap.contains(s), "{s} in the snapshot's {snap}"); }
    // an answer from it is refused, Control or not: it cannot read what it would answer
    let k1 = r.requests.iter().find(|x| x.ask_id == "k1").unwrap();
    let act = |id: &str, version: i64| Action { action_id: format!("a-{id}-{version}"), kind: ActionKind::Answer, target: Target { run: "r1".into(), ask_id: Some("k1".into()), session: None },
        state_version: version, expires_at: now_ms() + 30_000, payload: json!({"behavior": "allow"}) };
    let rec = rt.block_on(brief.c.act(&act("brief", k1.state_version))).unwrap();
    assert_eq!((rec.status, rec.detail.as_str()), (Status::Unavailable, crate::companion::actions::NO_TRANSCRIPTS));
    // with Transcripts: all of it, and the answer goes
    let r = rt.block_on(full.c.requests()).unwrap();
    let k1 = r.requests.iter().find(|x| x.ask_id == "k1").unwrap();
    assert_eq!((k1.what.as_str(), k1.description.as_deref(), k1.at_computer.as_deref()), (cmd, Some("Enter the key sk-ant-api03-abcdefgh"), None));
    let k2 = r.requests.iter().find(|x| x.ask_id == "k2").unwrap();
    assert_eq!(k2.input["questions"][0]["options"][0]["description"], "sends GITHUB_TOKEN=ghx123");
    assert!(k1.title.as_deref().is_some_and(|t| t.contains("deploy with")), "{:?}", k1.title);
    assert!(serde_json::to_string(&rt.block_on(full.c.sessions(None)).unwrap()).unwrap().contains("deploy with"));
    let rec = rt.block_on(full.c.act(&act("full", k1.state_version))).unwrap();
    assert_eq!(rec.status, Status::Accepted, "{rec:?}");
}

/// #8: grant changes are read and written in one transaction: taking Control away is not undone by another change.
#[test]
fn two_grant_changes_at_once_do_not_undo_each_other() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    for round in 0..40 {
        crate::phones::set_grants(&ctx, &p.id, &json!({"control": true})).unwrap();
        let (c1, c2) = (Ctx::open_at(&ctx.data, &ctx.home).unwrap(), Ctx::open_at(&ctx.data, &ctx.home).unwrap());
        std::thread::scope(|s| {
            s.spawn(|| crate::phones::set_grants(&c1, &p.id, &json!({"control": false})).unwrap());
            s.spawn(|| crate::phones::set_grants(&c2, &p.id, &json!({"transcripts": round % 2 == 0})).unwrap());
        });
        assert!(!crate::phones::get(&ctx, &p.id).unwrap().unwrap().grants.control, "round {round}: Control came back");
    }
}

/// #9: a revocation made in another process is cut and acknowledged by the listener that holds the connection.
#[test]
fn a_revocation_from_another_process_is_cut_by_the_listener_and_acknowledged() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    assert!(rt.block_on(p.c.hello()).is_ok());
    assert!(crate::companion::conn::connected(&d.ctx, &p.me.id));
    // what `hrm phones revoke` in another process leaves: the mark, and no cut of its own
    let other = Ctx::open_at(&d.ctx.data, &d.ctx.home).unwrap();
    other.db.with(|c| Ok(c.execute("update phones set revoked_at = ?1 where phone_id = ?2", params![now_ms(), p.me.id])?)).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while crate::companion::conn::connected(&d.ctx, &p.me.id) && std::time::Instant::now() < end { std::thread::sleep(Duration::from_millis(50)); }
    assert!(!crate::companion::conn::connected(&d.ctx, &p.me.id), "the kept connection survived");
    while crate::phones::list(&d.ctx).unwrap()[0]["acks"]["connection"] != true && std::time::Instant::now() < end { std::thread::sleep(Duration::from_millis(50)); }
    assert_eq!(crate::phones::list(&d.ctx).unwrap()[0]["acks"], json!({"connection": true, "hub": null, "push": null}));
}

/// #11: a turn too big for a page comes cut to fit, and says so.
#[test]
fn a_turn_too_large_for_a_page_comes_cut_to_fit() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let mut reg = d.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
        base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    d.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("big");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = d.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s9.jsonl");
    let stamp = chrono::Utc::now().to_rfc3339();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, [json!({"type": "user", "sessionId": "s9", "cwd": cwd, "timestamp": stamp, "message": {"role": "user", "content": "x".repeat(2_000_000)}}),
        json!({"type": "assistant", "sessionId": "s9", "cwd": cwd, "timestamp": stamp, "message": {"id": "m9", "model": "claude-opus-5-5", "usage": {"input_tokens": 1, "output_tokens": 1}, "content": [{"type": "text", "text": "ok"}]}})]
        .iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let p = pair(&rt, &d, json!({}));
    let page = rt.block_on(p.c.transcript("claude", "claude-main", "s9", None)).unwrap();
    assert_eq!(page.turns.len(), 1);
    assert!(serde_json::to_string(&page).unwrap().len() < 600_000, "a page of {} bytes", serde_json::to_string(&page).unwrap().len());
    assert_eq!(page.turns[0]["truncated"], true);
}

/// #12: a cursor past any page is refused, not multiplied into an overflow.
#[test]
fn a_cursor_past_any_page_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    assert_eq!(refused(rt.block_on(p.c.sessions(Some(i64::MAX)))), 400);
    assert_eq!(refused(rt.block_on(p.c.sessions(Some(-1)))), 400);
    assert!(rt.block_on(p.c.sessions(Some(3))).is_ok());
}

/// #13: the answer can be fetched again, and wrong codes from exchanges begun earlier do not close the port under a
/// phone at confirm.
#[test]
fn the_pairing_answer_can_be_fetched_again_and_late_wrong_codes_do_not_close_it() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let v = d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap();
    let base = format!("http://127.0.0.1:{}", v["port"]);
    let http = reqwest::blocking::Client::builder().no_proxy().build().unwrap();
    // three exchanges begun with a wrong code, not finished yet
    let keys: Vec<(String, companion_proto::Keyed)> = (0..3).map(|i| {
        let id = format!("guess-{i}");
        let (st, msg) = companion_proto::Pairing::start("000001", &id, &d.ctx.settings.device_id).unwrap();
        let r: Value = http.post(format!("{base}/pair/phone/start")).json(&json!({"id": id, "msg": msg})).send().unwrap().json().unwrap();
        (id, st.finish(r["msg"].as_str().unwrap()).unwrap())
    }).collect();
    let me = PhoneIdentity::generate().unwrap();
    let j = rt.block_on(join::join_qr(v["qr"].as_str().unwrap(), &me, "Pixel 9", "android")).unwrap();
    for (id, key) in &keys {
        let payload = key.seal(&json!({"id": id})).unwrap();
        let _ = http.post(format!("{base}/pair/phone/finish")).json(&json!({"id": id, "payload": payload})).send().unwrap();
    }
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(d.rt.phone_pair_status().unwrap()["state"], "confirm");
    d.rt.phone_pair_approve(&d.ctx, &attempt(&d), &json!({})).unwrap();
    for _ in 0..2 { assert!(matches!(rt.block_on(j.result()).unwrap(), Outcome::Approved(_)), "the answer, fetched again"); }
}

/// #15: "5h first" is kept in core, where the phone's Use next reads it.
#[test]
fn five_hour_first_is_kept_where_the_phone_reads_it() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    assert!(!crate::recommend::five_hour_first(&ctx));
    crate::recommend::set_five_hour_first(&ctx, true).unwrap();
    assert!(crate::recommend::five_hour_first(&Ctx::open_at(&ctx.data, &ctx.home).unwrap()));
}

/// #16: a request the hook let go at its deadline is reported expired, not answered; a receipt older than a day is gone.
#[test]
fn a_request_that_timed_out_reads_expired_and_an_old_receipt_is_gone() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    let pid = std::process::id();
    let run = format!("{pid}:9");
    ctx.db.with(|c| Ok(c.execute("insert into run_state(run, pid, started, profile, harness) values(?, ?, ?, 'w', 'claude')", params![run, pid, crate::procs::start_ms(pid).unwrap()])?)).unwrap();
    crate::hooks::heartbeat(&ctx).unwrap();
    let c = rusqlite::Connection::open(ctx.data.join("hm.db")).unwrap();
    c.busy_timeout(Duration::from_secs(5)).unwrap();
    let ev = json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    assert_eq!(crate::hooks::handle(&c, &run, &ev, Duration::from_millis(300)).unwrap(), None, "no answer: the hook let it go");
    let (ask, version): (String, i64) = ctx.db.read(|c| Ok(c.query_row("select a.id, s.version from run_ask a join run_state s on s.run = a.run", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
    let r = super::actions::act(&ctx, &p, &answer(&run, &ask, version, "late-1")).unwrap();
    assert_eq!(r.status, Status::Expired, "{r:?}");
    let d = desk(t.path(), "B");
    let rt = phone_rt();
    let ph = pair(&rt, &d, json!({"control": true}));
    let r = rt.block_on(ph.c.act(&act_now(ActionKind::Stop, "1:2", 0, "aged-1", json!({})))).unwrap();
    d.ctx.db.with(|c| Ok(c.execute("update phone_actions set at = ?1 where action_id = 'aged-1'", [now_ms() - 25 * 3_600_000])?)).unwrap();
    assert_eq!(rt.block_on(ph.c.receipt("aged-1")).unwrap(), None, "kept 24 h: {r:?}");
}

// ---------- the re-review (Codex, at 758b24e) ----------

/// #1: a phone row and receipts from before enrollments had generations: after the upgrade the phone has its own
/// generation, and the old receipts belong to no enrollment.
#[test]
fn receipts_from_before_enrollments_had_generations_belong_to_none() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    ctx.db.with(|c| {
        c.execute("update phones set generation = '' where phone_id = ?", [&p.id])?;
        c.execute("insert into phone_actions(action_id, phone_id, generation, kind, target, status, detail, at) values('legacy-1', ?1, '', 'stop', '{}', 'accepted', 'stopped', ?2)", params![p.id, now_ms()])?;
        Ok(())
    }).unwrap();
    let ctx = Ctx::open_at(&ctx.data, &ctx.home).unwrap();
    let now = crate::phones::get(&ctx, &p.id).unwrap().unwrap();
    assert!(!now.generation.is_empty());
    let r = super::actions::act(&ctx, &now, &act_now(ActionKind::Stop, "1:2", 0, "legacy-1", json!({}))).unwrap();
    assert_eq!((r.status, r.detail.as_str()), (Status::Unavailable, "that action id was used by another phone"), "the old receipt was handed out: {r:?}");
}

/// #5: a cancel compares and takes the attempt under one lock: an attempt started where the cancel has looked is
/// never the one it stops.
#[test]
fn a_cancel_for_a_replaced_attempt_never_stops_the_new_one() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let first = attempt_of(&d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap());
    let started = Arc::new(Mutex::new(None::<String>));
    let (s2, ctx) = (started.clone(), d.ctx.clone());
    crate::sync::peer::PHONE_SEAM.with(|s| *s.borrow_mut() = Some(Box::new(move |rt: &Runtime| { *s2.lock().unwrap() = rt.try_phone_pair_start(&ctx).map(|v| attempt_of(&v)); })));
    d.rt.phone_pair_cancel(&first).unwrap();
    let started = started.lock().unwrap().clone();
    if let Some(second) = started {
        assert_eq!(d.rt.phone_pair_status().map(|v| attempt_of(&v)), Some(second), "the cancel for the first attempt stopped the second");
    }
}

fn attempt_of(v: &Value) -> String { v["attempt"].as_str().unwrap().to_string() }

/// #6: two phone rows with one certificate (from before enrollment checked it) admit neither; and a phone and a
/// computer enrolled at once from two connections never both get one certificate.
#[test]
fn one_certificate_is_never_two_identities() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let x = PhoneIdentity::generate().unwrap();
    let xp = pairing::PhonePayload::of(&x, "X", "ios").unwrap();
    crate::phones::add(&ctx, &xp, Grants::default()).unwrap();
    ctx.db.with(|c| Ok(c.execute("insert into phones(phone_id, name, cert_pem, grants, generation) values('twin', 'T', ?1, '{\"control\":true}', 'g')", [&xp.cert_pem])?)).unwrap();
    let der = identity::pem_to_der(&xp.cert_pem).unwrap();
    assert_eq!(crate::phones::by_cert(&ctx, &der), None, "an ambiguous certificate admits neither row");
    for round in 0..30 {
        let me = PhoneIdentity::generate().unwrap();
        let p = pairing::PhonePayload::of(&me, "P", "ios").unwrap();
        let peer = json!({"id": format!("dev-{round}"), "name": "C", "cert_pem": p.cert_pem, "pubkey": p.pubkey, "address_hint": "c:1"});
        let (c1, c2) = (Ctx::open_at(&ctx.data, &ctx.home).unwrap(), Ctx::open_at(&ctx.data, &ctx.home).unwrap());
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| crate::phones::add(&c1, &p, Grants::default()).is_ok());
            let b = s.spawn(|| crate::sync::peer::pairing::store_peer(&c2, &peer, "").is_ok());
            (a.join().unwrap(), b.join().unwrap())
        });
        assert!(!(a && b), "round {round}: one certificate became a phone and a computer");
    }
}

/// #11: a turn of many small answer fragments, and one just under the old limit, both fit the page whole: the
/// page itself is at most 512 KiB.
#[test]
fn every_page_fits_512_kib_whatever_its_turns_hold() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let mut tr = crate::model::Transcript::default();
    tr.meta.title = "t".repeat(5000);
    let mut many = crate::model::Turn { prompt: "p".into(), ..Default::default() };
    for _ in 0..100_000 { many.answer.push("a".into()); many.answer_pos.push(123_456); }
    let mut near = crate::model::Turn { prompt: "q".into(), ..Default::default() };
    for _ in 0..261 { near.answer.push("b".repeat(1999)); near.answer_pos.push(0); }
    tr.turns = vec![many, near];
    for from in 0..2 {
        let v = super::page(&ctx, "claude", "p", "s", &tr, from).unwrap();
        let n = v.to_string().len();
        assert!(n <= super::PAGE_BYTES, "page from turn {from}: {n} bytes");
        assert!(!v["turns"].as_array().unwrap().is_empty(), "page from turn {from}");
    }
    // the page's own fields come from the session and can be long (an imported id): they are measured, not guessed
    let long_id = "i".repeat(300_000);
    let v = super::page(&ctx, "opencode", "p", &long_id, &tr, 1).unwrap();
    assert!(v.to_string().len() <= super::PAGE_BYTES, "a page of {} bytes", v.to_string().len());
    assert_eq!(v["turns"][0]["truncated"], true);
    assert!(super::page(&ctx, "opencode", "p", &"i".repeat(600_000), &tr, 1).is_err(), "names longer than a page");
}

/// #14: the tick decides and clears under the lock that starts an attempt: an attempt started where the tick found the
/// last one ended keeps its announcement.
#[test]
fn the_announcement_follows_the_attempt_shown() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap();
    d.rt.phone_pair_refuse(&attempt(&d)).unwrap();
    let started = Arc::new(Mutex::new(None::<u16>));
    let (s2, ctx) = (started.clone(), d.ctx.clone());
    crate::sync::peer::PHONE_SEAM.with(|s| *s.borrow_mut() = Some(Box::new(move |rt: &Runtime| { *s2.lock().unwrap() = rt.try_phone_pair_start(&ctx).map(|v| v["port"].as_u64().unwrap() as u16); })));
    d.rt.tick_phone();
    let started = *started.lock().unwrap();
    match started {
        Some(port) => assert_eq!(d.rt.phone_announced(), Some(port), "the tick cleared the new attempt's port"),
        None => assert_eq!(d.rt.phone_announced(), None, "the ended attempt is no longer announced"),
    }
}

/// A claude session file with one turn, as Claude Code writes it.
fn session_file(ctx: &Ctx, cwd: &std::path::Path, id: &str, prompt: &str) -> std::path::PathBuf {
    let f = ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(cwd)).join(format!("{id}.jsonl"));
    let stamp = chrono::Utc::now().to_rfc3339();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, [json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": stamp, "message": {"role": "user", "content": prompt}}),
        json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": stamp, "message": {"id": "m", "model": "claude-opus-5-5", "usage": {"input_tokens": 1, "output_tokens": 1}, "content": [{"type": "text", "text": "ok"}]}})]
        .iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    f
}

fn claude_account(ctx: &Ctx) {
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
        base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    ctx.save_registry(&reg).unwrap();
}

/// N3: the transcript is read from the row chosen as this computer's, even when the index changes between the two
/// (a row of another computer's in its place would otherwise be read and kept as this one's).
#[test]
fn the_transcript_read_is_the_one_chosen() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    claude_account(&ctx);
    let cwd = t.path().join("p");
    std::fs::create_dir_all(&cwd).unwrap();
    session_file(&ctx, &cwd, "n3", "mine");
    let other = session_file(&ctx, &t.path().join("q"), "n3-other", "theirs");
    crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
    let (data, home, other) = (ctx.data.clone(), ctx.home.clone(), other.display().to_string());
    super::BEFORE_READ.with(|b| *b.borrow_mut() = Some(Box::new(move || {
        // between the choice and the read, the index now says this session is another computer's, from another file
        let c = Ctx::open_at(&data, &home).unwrap();
        c.db.with(|c| Ok(c.execute("update sessions set device = 'other', json = json_set(json, '$.source_path', ?1, '$.device', 'other') where id = 'n3'", [&other])?)).unwrap();
    })));
    let tr = super::transcript_of(&ctx, "claude", "claude-main", "n3").unwrap();
    assert_eq!(tr.turns[0].prompt, "mine");
}

/// N6: the kept transcript is read again when the write-ahead log beside its file changes (OpenCode writes there).
#[test]
fn a_change_to_the_write_ahead_log_is_a_change_to_the_transcript() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    claude_account(&ctx);
    let cwd = t.path().join("w");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = session_file(&ctx, &cwd, "n6", "hi");
    crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
    let reads = || super::READS.with(|r| r.get());
    // N6: a file written in the last two seconds is served, never kept: its next change may not show in size or time
    let before = reads();
    super::transcript_of(&ctx, "claude", "claude-main", "n6").unwrap();
    super::transcript_of(&ctx, "claude", "claude-main", "n6").unwrap();
    assert_eq!(reads(), before + 2, "a fresh file is read each time");
    let age = |p: &std::path::Path| std::fs::File::options().write(true).open(p).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(10)).unwrap();
    age(&f);
    let before = reads();
    super::transcript_of(&ctx, "claude", "claude-main", "n6").unwrap();
    super::transcript_of(&ctx, "claude", "claude-main", "n6").unwrap();
    assert_eq!(reads(), before + 1, "the second page is the kept copy");
    let wal = std::path::PathBuf::from(format!("{}-wal", f.display()));
    std::fs::write(&wal, b"new pages").unwrap();
    age(&wal);
    super::transcript_of(&ctx, "claude", "claude-main", "n6").unwrap();
    assert_eq!(reads(), before + 2, "the log changed: read again");
}

/// N7: a push handle change from an earlier enrollment does not touch the phone paired again under the same id.
#[test]
fn a_push_handle_change_belongs_to_its_enrollment() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let old = enrolled(&ctx, false);
    let again = PhoneIdentity::from_secrets(&old.id, &[5; 32], &[6; 32]).unwrap();
    crate::phones::add(&ctx, &pairing::PhonePayload::of(&again, "P", "ios").unwrap(), Grants::default()).unwrap();
    assert!(crate::phones::set_push(&ctx, &old, Some("stale"), None).is_err());
    let handle: Option<String> = ctx.db.read(|c| Ok(c.query_row("select relay_handle from phones where phone_id = ?", [&old.id], |r| r.get(0))?)).unwrap();
    assert_eq!(handle, None);
    crate::phones::set_push(&ctx, &crate::phones::get(&ctx, &old.id).unwrap().unwrap(), Some("h"), None).unwrap();
}

// ---------- the third review (Codex, at fe1dcd5) ----------

/// (d): a certificate is let in only when one snapshot shows exactly one holder: two phone rows and a computer
/// sharing it (rows from before enrollment checked) admit nobody, not the computer.
#[test]
fn a_certificate_is_let_in_only_for_its_one_holder() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let x = PhoneIdentity::generate().unwrap();
    let xp = pairing::PhonePayload::of(&x, "X", "ios").unwrap();
    let der = identity::pem_to_der(&xp.cert_pem).unwrap();
    use crate::companion::conn::{caller_of, Caller};
    assert_eq!(caller_of(&ctx, &der), None, "nobody");
    crate::phones::add(&ctx, &xp, Grants::default()).unwrap();
    assert!(matches!(caller_of(&ctx, &der), Some(Caller::Phone { .. })), "one phone");
    ctx.db.with(|c| {
        c.execute("insert into phones(phone_id, name, cert_pem, grants, generation) values('twin', 'T', ?1, '{}', 'g')", [&xp.cert_pem])?;
        c.execute("insert into peers(device_id, name, cert_pem) values('legacy-peer', 'L', ?1)", [&xp.cert_pem])?;
        Ok(())
    }).unwrap();
    assert_eq!(caller_of(&ctx, &der), None, "two phones and a computer: nobody, not the computer");
    ctx.db.with(|c| Ok(c.execute("delete from phones", [])?)).unwrap();
    assert_eq!(caller_of(&ctx, &der), Some(Caller::Peer), "the computer alone");
}

/// #14: an announcement mDNS did not take is tried again while the attempt is shown.
#[test]
fn an_announcement_mdns_did_not_take_is_tried_again() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    crate::sync::peer::FAILED_REGISTRATIONS.with(|n| n.set(1));
    d.rt.phone_pair_start(&d.ctx, Some("127.0.0.1")).unwrap();
    assert!(!d.rt.phone_registered());
    d.rt.tick_phone();
    assert!(d.rt.phone_registered(), "registered at the next tick");
}

// ---------- the fourth review (Codex, at eafb449) ----------

/// A reply to `session` (its key), as the phone sends one.
fn reply_to(session: &str, id: &str, text: &str) -> Action {
    Action { action_id: id.into(), kind: ActionKind::Reply, target: Target { run: String::new(), ask_id: None, session: Some(session.into()) }, state_version: 0, expires_at: now_ms() + 30_000, payload: json!({"text": text}) }
}

/// A phone's Stop reaches only a run that owns its terminal, while a turn runs or a request waits, on the state the
/// phone was shown, and once. It is Ctrl+C through `terminal::stop` and nothing else: the terminal of these runs is
/// not there, so a dispatched Stop fails without reaching anything, and no process is ended (the runs are this one).
#[test]
fn a_phones_stop_reaches_only_an_owned_terminal_with_a_turn_running_and_only_once() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    let stop = |p: &crate::phones::Phone, run: &str, v: i64, id: &str| super::actions::act(&ctx, p, &act_now(ActionKind::Stop, run, v, id, json!({}))).unwrap();
    let version = |run: &str| ctx.db.read(|c| Ok(c.query_row("select version from run_state where run = ?", [run], |r| r.get::<_, i64>(0))?)).unwrap();
    let before = dispatched();
    // a run in a terminal Harness Manager does not own: refused, nothing claimed
    let (other, _, v) = waiting(&ctx, 60_000);
    let r = stop(&p, &other, v, "st-1");
    assert_eq!((r.status, r.detail.as_str(), dispatched(), version(&other)), (Status::Unavailable, super::actions::NO_TERMINAL, before, v));
    // an owned terminal with a turn running. A screen that is not the run's state now: refused
    let (run, v) = working(&ctx);
    assert_eq!((stop(&p, &run, v - 1, "st-2").status, dispatched()), (Status::Expired, before));
    // the state the phone was shown: claimed, and sent to the terminal once
    let r = stop(&p, &run, v, "st-3");
    assert_eq!((r.status, dispatched(), version(&run)), (Status::Unavailable, before + 1, v + 1), "the terminal is not there: {r:?}");
    // a second tap on the same screen, where another Ctrl+C would exit the tool
    assert_eq!((stop(&p, &run, v, "st-4").status, dispatched()), (Status::Expired, before + 1));
    // the same action again is its receipt
    assert_eq!((stop(&p, &run, v, "st-3"), dispatched()), (r, before + 1));
    // at its prompt there is nothing to stop
    ctx.db.with(|c| Ok(c.execute("update run_state set state = 'done' where run = ?", [&run])?)).unwrap();
    let r = stop(&p, &run, v + 1, "st-5");
    assert_eq!((r.status, r.detail.as_str(), dispatched()), (Status::Unavailable, super::actions::AT_PROMPT, before + 1));
    assert_eq!(super::actions::no_stop("claude", true, "waiting"), None, "a request that waits is a turn to stop");
    // Stop needs Control and not Transcripts: that a session runs is a summary
    ctx.db.with(|c| Ok(c.execute("update run_state set state = 'working' where run = ?", [&run])?)).unwrap();
    crate::phones::set_grants(&ctx, &p.id, &json!({"transcripts": false})).unwrap();
    let p = crate::phones::get(&ctx, &p.id).unwrap().unwrap();
    assert_eq!((stop(&p, &run, v + 1, "st-6").status, dispatched()), (Status::Unavailable, before + 2), "dispatched without Transcripts");
    crate::phones::set_grants(&ctx, &p.id, &json!({"control": false})).unwrap();
    let r = stop(&p, &run, v + 2, "st-7");
    assert_eq!((r.status, r.detail.as_str(), dispatched()), (Status::Unavailable, super::actions::NO_CONTROL, before + 2));
    // the list says the same of each run
    let s = crate::model::SessionMeta::default();
    let runs = crate::hooks::runs(&ctx).unwrap();
    let may = |run: &str| super::session_actions(&enrolled(&ctx, true), &s, runs.iter().find(|r| r.run == run)).stop;
    assert_eq!((may(&other).reason.as_deref(), may(&run).ok, may("gone").reason.as_deref()), (Some(super::actions::NO_TERMINAL), true, Some(super::actions::NOT_RUNNING)));
    let p = crate::phones::get(&ctx, &p.id).unwrap().unwrap();
    assert!(super::session_actions(&p, &s, runs.iter().find(|r| r.run == run)).stop.reason.is_some_and(|w| w.contains("Control")));
    // and answers go on as before
    let (run, ask, v) = waiting(&ctx, 60_000);
    let r = super::actions::act(&ctx, &enrolled(&ctx, true), &answer(&run, &ask, v, "st-8")).unwrap();
    assert_eq!(r.status, Status::Accepted, "answers are not affected");
}

/// The person pressed Esc in the terminal: no hook says so, and a phone still shows the turn running. Its Stop would
/// be a Ctrl+C at the prompt, which can close the tool: Claude Code's log tells, and Codex takes no Stop from a phone.
#[test]
fn a_phones_stop_after_an_interrupt_at_the_terminal_reaches_nothing() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    claude_account(&ctx);
    let p = enrolled(&ctx, true);
    let cwd = t.path().join("p");
    std::fs::create_dir_all(&cwd).unwrap();
    let log = session_file(&ctx, &cwd, "s-int", "hello");
    let (run, v) = working(&ctx);
    let set = |state: &str, ts: i64| ctx.db.with(|c| Ok(c.execute("update run_state set profile = 'claude-main', session_id = 's-int', state = ?2, ts = ?3 where run = ?1", params![run, state, ts])?)).unwrap();
    let add = |v: Value| { use std::io::Write; writeln!(std::fs::OpenOptions::new().append(true).open(&log).unwrap(), "{v}").unwrap() };
    let stop = |v: i64, id: &str| super::actions::act(&ctx, &p, &act_now(ActionKind::Stop, &run, v, id, json!({}))).unwrap();
    set("working", now_ms());
    add(json!({"type": "user", "timestamp": chrono::Utc::now().to_rfc3339(), "message": {"role": "user", "content": [{"type": "text", "text": "[Request interrupted by user]"}]}}));
    add(json!({"type": "last-prompt", "lastPrompt": "hello"}));
    let r = stop(v, "in-1");
    assert_eq!((r.status, r.detail.as_str()), (Status::Unavailable, super::actions::AT_PROMPT));
    let state = || crate::hooks::runs(&ctx).unwrap().into_iter().find(|r| r.run == run).unwrap().state;
    assert_eq!(state(), "done", "and it is shown so from then on");
    // the next prompt was just sent and is not in the log yet: a turn runs, so the Stop goes to the terminal
    set("working", now_ms() + 60_000);
    let r = stop(v + 1, "in-2");
    assert_ne!(r.detail, super::actions::AT_PROMPT, "{r:?}");
    assert_eq!(state(), "working");
    // Codex: never from a phone, and the list says so
    ctx.db.with(|c| Ok(c.execute("update run_state set harness = 'codex' where run = ?", [&run])?)).unwrap();
    let before = dispatched();
    let r = stop(v + 2, "in-3");
    assert_eq!((r.status, r.detail.as_str(), dispatched()), (Status::Unavailable, super::actions::CODEX, before));
    let r = crate::hooks::runs(&ctx).unwrap().into_iter().find(|r| r.run == run).unwrap();
    assert_eq!(super::session_actions(&p, &crate::model::SessionMeta::default(), Some(&r)).stop.reason.as_deref(), Some(super::actions::CODEX));
}

/// A reply to a tool that is slow to answer is under way behind its receipt: an approval sent meanwhile goes at once.
#[test]
fn a_reply_to_a_slow_tool_holds_no_other_action_up() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let mut reg = ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "cx".into(), label: None, harness: "codex".into(), kind: crate::registry::Kind::Subscription, email: None, main: true,
        base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    ctx.save_registry(&reg).unwrap();
    let dir = ctx.home.join(".codex").join("sessions").join("2026").join("12").join("01");
    std::fs::create_dir_all(&dir).unwrap();
    let line = |kind: &str, payload: Value| format!("{}\n", json!({"timestamp": "2026-12-01T10:00:00.000Z", "type": kind, "payload": payload}));
    std::fs::write(dir.join("rollout-2026-12-01T10-00-00-c1.jsonl"), line("session_meta", json!({"id": "c1", "cwd": "/app"})) + &line("event_msg", json!({"type": "user_message", "message": "hello"}))).unwrap();
    crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
    let p = enrolled(&ctx, true);
    let (run, ask, v) = waiting(&ctx, 60_000);
    *crate::mail::SLOW.lock().unwrap() = Some((ctx.data.clone(), Duration::from_secs(4)));
    let start = std::time::Instant::now();
    let r = super::actions::act(&ctx, &p, &reply_to("codex/cx/c1", "sl-1", "go on")).unwrap();
    assert_eq!((r.status, r.delivery.as_deref()), (Status::Accepted, Some("queued")), "{r:?}");
    let r = super::actions::act(&ctx, &p, &answer(&run, &ask, v, "sl-2")).unwrap();
    assert_eq!(r.status, Status::Accepted, "{r:?}");
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
    crate::mail::mcp::settle();
    *crate::mail::SLOW.lock().unwrap() = None;
}

/// A phone's reply is a message to its session, sent as `hrm tell` sends one and marked as the owner's, through the
/// phone. Its receipt follows the message. A session Harness Manager cannot hand a message to refuses it.
#[test]
fn a_phones_reply_is_a_message_to_its_session_and_its_receipt_follows_it() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    claude_account(&ctx);
    let cwd = t.path().join("p");
    std::fs::create_dir_all(&cwd).unwrap();
    session_file(&ctx, &cwd, "r1", "hello");
    crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
    let p = enrolled(&ctx, true);
    let key = "claude/claude-main/r1";
    let act = |p: &crate::phones::Phone, a: &Action| super::actions::act(&ctx, p, a).unwrap();
    let mail = || crate::mail::list(&ctx, Some(key)).unwrap();
    let r = act(&p, &reply_to(key, "rp-1", "run the tests"));
    assert_eq!((r.status, r.delivery.as_deref()), (Status::Accepted, Some("queued")), "{r:?}");
    assert!(r.detail.starts_with("Waiting for the session."), "{r:?}");
    let m = mail();
    assert_eq!((m.len(), m[0].text.as_str(), m[0].from.as_str(), m[0].from_label.as_str(), m[0].route.as_str()), (1, "run the tests", "", "you, from your phone Pixel", "hook"));
    // the same action again (a receipt that was lost on the way) is its receipt: no second message
    assert_eq!((act(&p, &reply_to(key, "rp-1", "run the tests")), mail().len()), (r, 1));
    // the session's hook takes the message: the receipt says so when it is asked again
    ctx.db.with(|c| Ok(crate::mail::take(c, key, "hook")?)).unwrap();
    let now = super::actions::stored(&ctx, "rp-1").unwrap().unwrap().2;
    assert_eq!((now.status, now.delivery.as_deref(), now.detail.as_str()), (Status::Accepted, Some("delivered"), "Delivered to the session."));
    // a message nobody took in its day
    act(&p, &reply_to(key, "rp-2", "and commit"));
    ctx.db.with(|c| Ok(c.execute("update mail set state = 'expired' where state = 'queued'", [])?)).unwrap();
    let late = super::actions::stored(&ctx, "rp-2").unwrap().unwrap().2;
    assert_eq!((late.status, late.delivery.as_deref()), (Status::Expired, Some("expired")));
    // a tool Harness Manager cannot hand a message to: refused before anything is kept or sent
    let before = dispatched();
    let r = act(&p, &reply_to("agy/ag/x1", "rp-3", "hi"));
    assert!(r.status == Status::Unavailable && r.detail.contains("take no messages yet") && dispatched() == before, "{r:?}");
    let mut other = crate::model::SessionMeta { harness: "agy".into(), ..Default::default() };
    assert_eq!(super::session_actions(&p, &other, None).reply, companion_proto::api::Allowed { ok: false, reason: Some(r.detail.clone()) }, "and the list says so first");
    other.harness = "codex".into();
    assert!(super::session_actions(&p, &other, None).reply.ok);
    other.archived = true;
    assert!(!super::session_actions(&p, &other, None).reply.ok, "an archived session takes none");
    // no such session, no text, no session named: refused with the reason
    for (a, why) in [(reply_to("claude/claude-main/nope", "rp-4", "hi"), "no session nope"), (reply_to(key, "rp-5", "  "), "the message is empty"), (act_now(ActionKind::Reply, "", 0, "rp-6", json!({"text": "hi"})), "a reply names its session")] {
        let r = act(&p, &a);
        assert!(r.status == Status::Unavailable && r.detail.contains(why) && r.delivery.is_none(), "{r:?}");
    }
    // a phone writes only into what it can read, and only with Control
    for (grant, why) in [("transcripts", super::actions::NO_TRANSCRIPTS), ("control", super::actions::NO_CONTROL)] {
        crate::phones::set_grants(&ctx, &p.id, &json!({grant: false})).unwrap();
        let p = crate::phones::get(&ctx, &p.id).unwrap().unwrap();
        let r = act(&p, &reply_to(key, &format!("rp-{grant}"), "hi"));
        assert_eq!((r.status, r.detail.as_str()), (Status::Unavailable, why));
        assert!(!super::session_actions(&p, &crate::model::SessionMeta { harness: "claude".into(), ..Default::default() }, None).reply.ok);
    }
    assert_eq!(mail().len(), 2, "nothing else was kept");
}

/// A switch at a limit is told on the events socket as `changed`, and the overview the phone then reads lists it:
/// what moved, or why a session stayed.
#[test]
fn a_switch_at_a_limit_tells_the_listening_phone_and_is_in_the_overview() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    assert!(rt.block_on(p.c.overview()).unwrap().switches.is_empty());
    rt.block_on(async {
        let mut ev = p.c.events().await.unwrap();
        let first = tokio::time::timeout(Duration::from_secs(5), ev.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(first.0.kind, "needs");
        let ctx = d.ctx.clone();
        tokio::task::spawn_blocking(move || {
            ctx.db.event("ok", "switch", "Work reached its limit. Session s1 continues as Spare in a new terminal.").unwrap();
            ctx.db.event("warn", "switch", "Spare reached its limit. No other Claude Code account has room, so session s2 stays with Spare.").unwrap();
        }).await.unwrap();
        let told = tokio::time::timeout(Duration::from_secs(5), async { loop { if let Some(Ok((_, Update::Changed))) = ev.next().await { return; } } }).await;
        assert!(told.is_ok(), "no `changed` after the switch");
    });
    let o = rt.block_on(p.c.overview()).unwrap();
    assert_eq!(o.switches.iter().map(|s| (s.switched, s.text.starts_with("Work"))).collect::<Vec<_>>(), vec![(true, true), (false, false)]);
}

/// Final check: a phone answers a request within 300 s of its opening, though the desktop waits as long as it is set
/// to (up to 15 min, as in 1.13.2): the request list shows the phone's expiry, and an older request is refused at the
/// claim without being dispatched.
#[test]
fn a_request_older_than_300_s_is_not_a_phones_to_answer() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    let (run, ask, v) = waiting(&ctx, 900_000);
    let listed = super::requests_of(&ctx, true).unwrap().into_iter().find(|r| r.ask_id == ask).unwrap();
    assert!(listed.expires <= now_ms() + 300_000, "the phone is shown its own window: {}", listed.expires - now_ms());
    ctx.db.with(|c| Ok(c.execute("update run_ask set created = created - 301000 where id = ?", [&ask])?)).unwrap();
    let before = dispatched();
    let r = super::actions::act(&ctx, &p, &answer(&run, &ask, v, "old-ask")).unwrap();
    assert_eq!((r.status, dispatched()), (Status::Expired, before), "{r:?}");
    assert_eq!(ask_state(&ctx, &ask).0, "open", "still the desktop's to answer");
    assert!(crate::hooks::answer(&ctx, &ask, &json!({"behavior": "allow"})).unwrap());
}

/// Final check, finding 4: the request list, the overview and the `needs` event show a phone the same window (the
/// earlier of the request's own expiry and 300 s after it opened), and once it passed, the request is the
/// computer's: listed with why, not counted as one the phone may answer.
#[test]
fn every_phone_view_shows_the_phones_window_and_then_the_computers_request() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({"control": true}));
    let (_, ask, _) = waiting(&d.ctx, 900_000);
    rt.block_on(async {
        let reqs = p.c.requests().await.unwrap();
        let r = reqs.requests.iter().find(|r| r.ask_id == ask).unwrap().clone();
        assert!(r.expires <= now_ms() + 300_000 && r.expires > now_ms() + 290_000, "the phone's window, not the desktop's 15 min: {}", r.expires - now_ms());
        assert_eq!(r.at_computer, None);
        let o = p.c.overview().await.unwrap();
        assert_eq!((o.needs_you, o.at_computer, o.soonest_expiry), (1, 0, Some(r.expires)));
        let mut ev = p.c.events().await.unwrap();
        let (first, update) = tokio::time::timeout(Duration::from_secs(5), ev.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(first.data["count"], 1);
        let Update::Needs(n) = update else { panic!("{update:?}") };
        assert_eq!((n[0].expires, n[0].at_computer.as_deref()), (r.expires, None));

        // past the phone's window: the computer's to answer
        d.ctx.db.with(|c| Ok(c.execute("update run_ask set created = created - 301000 where id = ?", [&ask])?)).unwrap();
        let reqs = p.c.requests().await.unwrap();
        let r = reqs.requests.iter().find(|r| r.ask_id == ask).unwrap().clone();
        assert!(r.expires <= now_ms());
        assert_eq!(r.at_computer.as_deref(), Some(super::AT_COMPUTER));
        let o = p.c.overview().await.unwrap();
        assert_eq!((o.needs_you, o.at_computer, o.soonest_expiry), (0, 1, None));
        let end = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            assert!(std::time::Instant::now() < end, "no needs event for the computer's request");
            let (e, update) = tokio::time::timeout(Duration::from_secs(5), ev.next()).await.unwrap().unwrap().unwrap();
            if let Update::Needs(n) = update {
                assert_eq!((e.data["count"].as_u64(), n[0].expires, n[0].at_computer.as_deref()), (Some(0), r.expires, Some(super::AT_COMPUTER)));
                break;
            }
        }
    });
}

// ---------- what the app found on a real phone (M4.1, docs/M4.1-status.md in the app's repository) ----------

/// The phone joined `rt_desk`'s pairing shown, started with `ctx`, up to the owner's decision.
fn join_on(rt: &tokio::runtime::Runtime, desk_rt: &Runtime, ctx: &Arc<Ctx>, me: &PhoneIdentity) -> (String, Joining) {
    let v = desk_rt.phone_pair_start(ctx, Some("127.0.0.1")).unwrap();
    let j = rt.block_on(join::join_qr(v["qr"].as_str().unwrap(), me, "Pixel 9", "android")).unwrap();
    (v["attempt"].as_str().unwrap().to_string(), j)
}

/// Gap 1: once the owner decided, the pairing port stays up until the phone fetched the decision (`hrm phones
/// pair` used to close it at once: the phone, asking a second later, found no port). The window is told it has it.
#[test]
fn a_decided_pairing_stays_up_until_the_phone_has_its_answer() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let me = PhoneIdentity::generate().unwrap();
    let (attempt, j) = join_on(&rt, &d.rt, &d.ctx, &me);
    d.rt.phone_pair_approve(&d.ctx, &attempt, &json!({})).unwrap();
    let (d_rt, a2) = (&d.rt, attempt.clone());
    std::thread::scope(|s| {
        // as `hrm phones pair` does after the decision
        let end = s.spawn(move || d_rt.phone_pair_end(&a2, Duration::from_secs(30)).unwrap());
        std::thread::sleep(Duration::from_millis(1200)); // the phone asks once a second
        let Outcome::Approved(desk) = rt.block_on(j.wait(Duration::from_millis(100))).unwrap() else { panic!("the phone did not get its approval") };
        assert_eq!(desk.id, d.ctx.settings.device_id);
        assert!(end.join().unwrap(), "the phone has its answer");
    });
    assert!(d.rt.phone_pair_status().is_none(), "then the code is no longer shown");
    // a phone that never asks: the wait ends at its limit, and says so
    let (attempt, _j) = join_on(&rt, &d.rt, &d.ctx, &PhoneIdentity::generate().unwrap());
    d.rt.phone_pair_refuse(&attempt).unwrap();
    assert!(!d.rt.phone_pair_end(&attempt, Duration::from_millis(300)).unwrap());
}

/// Gap 10 (and 1): the approval names the port the listener holds, not the one a context opened before it said (0
/// on a data folder new to the direct connection); and `hrm phones pair` pairs beside a listener another process
/// holds, giving the phone that listener's port.
#[test]
fn the_approval_names_the_port_the_listener_holds_and_pairing_runs_beside_it() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let port = d.ctx.settings.listen_port;
    assert_ne!(port, 0);
    let mut stale = Ctx::open_at(&d.ctx.data, &d.ctx.home).unwrap();
    stale.settings.listen_port = 0;
    let stale = Arc::new(stale);
    let me = PhoneIdentity::generate().unwrap();
    let (attempt, j) = join_on(&rt, &d.rt, &stale, &me);
    d.rt.phone_pair_approve(&stale, &attempt, &json!({})).unwrap();
    let Outcome::Approved(desk) = rt.block_on(j.wait(Duration::from_millis(100))).unwrap() else { panic!("not approved") };
    assert!(desk.address_hints.iter().all(|h| h.ends_with(&format!(":{port}"))), "{:?}", desk.address_hints);

    // another process (as the CLI beside the app) pairs while this one holds the listener
    let cli = Runtime::new(Ipv4Addr::LOCALHOST.into(), Arc::new(|_, _| {})).unwrap();
    let me = PhoneIdentity::generate().unwrap();
    let (attempt, j) = join_on(&rt, &cli, &d.ctx, &me);
    cli.phone_pair_approve(&d.ctx, &attempt, &json!({})).unwrap();
    let Outcome::Approved(desk) = rt.block_on(j.wait(Duration::from_millis(100))).unwrap() else { panic!("not approved") };
    assert_eq!(desk.address_hints[0], format!("127.0.0.1:{port}"));
    let c = Client::new(&me, &desk.cert_pem, &desk.address_hints[0]).unwrap();
    assert_eq!(rt.block_on(c.hello()).unwrap().computer.id, d.ctx.settings.device_id, "the listener the phone was given takes it");
    cli.stop();
}

/// Gap 2: the phone's error says whether the computer refused it (a removed phone: a TLS alert) or was not reached.
#[test]
fn a_removed_phone_reads_revoked_and_a_computer_not_there_reads_unreachable() {
    use companion_proto::api::ConnectError;
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    rt.block_on(p.c.hello()).unwrap();
    crate::phones::revoke(&d.ctx, &p.me.id).unwrap();
    let e = rt.block_on(p.c.resume()).unwrap_err();
    assert!(matches!(e.downcast_ref::<ConnectError>(), Some(ConnectError::Revoked(_))), "{e:#}");
    // every fresh connection is told: the computer reads what the phone sent before closing, so no reset loses the alert
    for _ in 0..5 {
        let fresh = Client::new(&p.me, &p.desk.cert_pem, &p.desk.address_hints[0]).unwrap();
        let e = rt.block_on(fresh.hello()).unwrap_err();
        assert!(matches!(e.downcast_ref::<ConnectError>(), Some(ConnectError::Revoked(_))), "{e:#}");
    }
    let e = rt.block_on(async { p.c.events().await.map(|_| ()) });
    if let Err(e) = e { assert!(matches!(e.downcast_ref::<ConnectError>(), Some(ConnectError::Revoked(_))), "{e:#}"); }
    // nothing at that port, and a computer that stopped
    let none = Client::new(&p.me, &p.desk.cert_pem, "127.0.0.1:1").unwrap();
    let e = rt.block_on(none.hello()).unwrap_err();
    assert!(matches!(e.downcast_ref::<ConnectError>(), Some(ConnectError::Unreachable(_))), "{e:#}");
    let q = pair(&rt, &d, json!({}));
    rt.block_on(q.c.hello()).unwrap();
    d.rt.stop();
    let e = rt.block_on(q.c.resume()).unwrap_err();
    assert!(matches!(e.downcast_ref::<ConnectError>(), Some(ConnectError::Unreachable(_))), "{e:#}");
}

/// Gap 6: the `revoked` event says when the computer removed the phone, why, and which computer.
#[test]
fn the_revoked_event_says_when_and_why() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    crate::phones::set_grants(&ctx, &p.id, &json!({"summaries": false})).unwrap();
    assert_eq!(super::events::revoked_data(&ctx, &p)["why"], "summaries withdrawn");
    let v = crate::phones::revoke(&ctx, &p.id).unwrap();
    let data = super::events::revoked_data(&ctx, &p);
    assert_eq!((data["revoked_at"].clone(), data["why"].as_str(), data["by"]["id"].as_str()), (v["revoked_at"].clone(), Some("revoked"), Some(ctx.settings.device_id.as_str())));
    assert!(data["revoked_at"].as_i64().is_some());
    let e = companion_proto::api::Event { kind: "revoked".into(), at: now_ms(), data };
    assert_eq!((e.update().unwrap(), e.revoked_at()), (Update::Revoked, v["revoked_at"].as_i64()));
}

/// A read of the phones that fails says nothing about the phone: the events socket is not told it was removed, it
/// looks again.
#[test]
fn a_failed_read_does_not_say_the_phone_was_removed() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = enrolled(&ctx, true);
    assert!(super::events::look(&ctx, &p).unwrap().is_some());
    ctx.db.with(|c| Ok(c.execute_batch("alter table phones rename to phones_away")?)).unwrap();
    assert!(super::events::look(&ctx, &p).is_err(), "an error, not 'may no longer listen'");
    ctx.db.with(|c| Ok(c.execute_batch("alter table phones_away rename to phones")?)).unwrap();
    assert!(super::events::look(&ctx, &p).unwrap().is_some());
}

/// Gap 3 and 9: a request carries when it opened, its session (id, folder, title and Claude's last line from the
/// transcript, the last line only with Transcripts) and a permission's own description, and still nothing else of
/// the tool's input; a session with no transcript is still named; a question whose window ended stays listed, as
/// expired with its end, for ten minutes.
#[test]
fn a_request_carries_its_session_and_an_ended_question_stays_a_while() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    claude_account(&d.ctx);
    let cwd = t.path().join("proj");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = session_file(&d.ctx, &cwd, "s-tr", "fix the build");
    let mut lines = std::fs::read_to_string(&f).unwrap();
    lines.push_str(&format!("{}\n", json!({"type": "assistant", "sessionId": "s-tr", "cwd": cwd, "timestamp": chrono::Utc::now().to_rfc3339(), "message": {"id": "m2", "model": "claude-opus-5-5", "usage": {"input_tokens": 1, "output_tokens": 1}, "content": [{"type": "text", "text": "Looking at it.\n\nI will run the tests now."}]}})));
    std::fs::write(&f, lines).unwrap();
    crate::index::refresh(&d.ctx, crate::index::Scope::All).unwrap();
    let rt = phone_rt();
    let full = pair(&rt, &d, json!({"control": true}));
    let brief = pair(&rt, &d, json!({"transcripts": false}));
    let pid = std::process::id();
    let started = crate::procs::start_ms(pid).unwrap();
    let opened = now_ms() - 5000;
    d.ctx.db.with(|c| {
        c.execute("insert into run_state(run, pid, started, profile, harness, session_id, cwd, state) values('r1', ?1, ?2, 'claude-main', 'claude', 's-tr', ?3, 'waiting'),
            ('r2', ?1, ?2, 'claude-main', 'claude', 's-none', ?3, 'waiting')", params![pid, started, cwd.to_string_lossy()])?;
        c.execute("insert into run_ask(id, run, kind, tool, what, input, created, expires, hook_pid, hook_started) values('k1', 'r1', 'permission', 'Bash', 'npm test', ?1, ?2, ?3, ?4, ?5),
            ('k2', 'r2', 'question', 'AskUserQuestion', 'Which?', '{}', ?2, ?3, ?4, ?5)",
            params![json!({"command": "npm test", "description": "Run the tests", "env": "SECRET-ENV"}).to_string(), opened, now_ms() + 60_000, pid, started])?;
        // a question that timed out three minutes ago, and one twelve minutes ago
        c.execute("insert into run_ask(id, run, kind, tool, what, created, expires, state) values('q-late', 'r2', 'question', 'AskUserQuestion', 'Late?', ?1, ?2, 'expired'),
            ('q-old', 'r2', 'question', 'AskUserQuestion', 'Old?', ?3, ?4, 'expired')", params![now_ms() - 240_000, now_ms() - 180_000, now_ms() - 780_000, now_ms() - 720_000])?;
        Ok(())
    }).unwrap();
    let r = rt.block_on(full.c.requests()).unwrap();
    let k1 = r.requests.iter().find(|x| x.ask_id == "k1").unwrap();
    assert_eq!((k1.opened_at, k1.session_id.as_str(), k1.cwd.as_str(), k1.state.as_str()), (opened, "s-tr", cwd.to_string_lossy().as_ref(), "open"));
    assert_eq!((k1.title.as_deref(), k1.last_line.as_deref(), k1.description.as_deref()), (Some("fix the build"), Some("I will run the tests now."), Some("Run the tests")));
    assert!(!serde_json::to_string(&r).unwrap().contains("SECRET-ENV"), "nothing else of the tool's input");
    let k2 = r.requests.iter().find(|x| x.ask_id == "k2").unwrap();
    assert_eq!((k2.session_id.as_str(), k2.title.as_deref(), k2.last_line.as_deref(), k2.description.as_deref()), ("s-none", None, None, None), "no transcript: still named");
    let late = r.requests.iter().find(|x| x.ask_id == "q-late").unwrap();
    assert_eq!((late.state.as_str(), late.ended_at, late.what.as_str()), ("expired", Some(late.expires), "Late?"));
    assert!(r.requests.iter().all(|x| x.ask_id != "q-old"), "gone after ten minutes");
    assert_eq!(rt.block_on(full.c.overview()).unwrap().needs_you, 2, "an ended question is not one to answer");
    let b = rt.block_on(brief.c.requests()).unwrap();
    let k1 = b.requests.iter().find(|x| x.ask_id == "k1").unwrap();
    assert_eq!((k1.title.as_deref(), k1.last_line.as_deref(), k1.what.as_str()), (None, None, ""), "what a session says, or was asked, needs Transcripts");
}

/// Gap 4 and 5: the overview counts a session waiting on a request as running, gives today's cost at list prices and
/// the last 30 days' tokens; an account's windows say their length and the forecast.
#[test]
fn the_overview_counts_waiting_sessions_and_accounts_carry_length_and_forecast() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let o = super::overview_of(&ctx).unwrap();
    assert_eq!((o.running, o.daily_tokens.len()), (0, 30));
    assert_eq!(o.daily_tokens.last().unwrap().day, chrono::Local::now().format("%Y-%m-%d").to_string());
    let (_run, _ask, _) = waiting(&ctx, 60_000);
    let (_run2, _) = working(&ctx);
    assert_eq!(super::overview_of(&ctx).unwrap().running, 2, "waiting and working sessions run");
    assert_eq!((super::window_hours("session"), super::window_hours("week:opus"), super::window_hours("window:1440"), super::window_hours("monthly")), (Some(5.0), Some(168.0), Some(24.0), None));
}

#[test]
fn quota_history_uses_the_last_pre_reset_reading_and_counts_observed_run_outs_once() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let now = now_ms();
    let hour = 3_600_000;
    let first = now - 56 * 24 * hour;
    let end = now - hour;
    ctx.db.with(|c| {
        let point = |tier, at, used, reset: Option<i64>, device, login: Option<&str>| c.execute(
            "insert into quota_hist(profile,tier,ts,used,resets_at,device,account) values('p',?,?,?,?,?,?)",
            params![tier, at, used, reset, device, login]);
        let here = ctx.db.device.as_str();
        point("week", first-8*hour, 100., Some(first-1), here, None)?;
        point("week", first-6*hour, 87.5, Some(first), here, None)?;
        point("week", end-7*hour, 92., Some(end), here, None)?;
        point("week", end-hour, 100., Some(end), "peer", Some("someone-else"))?;
        point("week", end, 0., Some(end), here, None)?;
        point("session", end-2*hour, 85., Some(end), here, Some("me"))?;
        point("session", end-hour, 100., Some(end), "peer", Some("ME"))?;
        point("session", end-1, 100., Some(end), here, None)?;
        point("model", end+1, 25., Some(end), here, None)?;
        point("week", now-1, 100., Some(now+hour), here, None)?;
        point("week", now+1, 100., Some(now+hour), here, None)?;
        point("no-reset", first-1, 100., None, here, None)?;
        point("no-reset", first+1, 100., None, here, None)?;
        Ok(())
    }).unwrap();
    let (resets, outs) = super::history::quota(&ctx, "p", Some("me"), now).unwrap();
    let got: Vec<_> = resets.iter().map(|r| (r.window.as_str(), r.resets_at, r.read_at, r.left)).collect();
    assert_eq!(got, [("week", first, Some(first-6*hour), Some(12.5)), ("model", end, None, None),
        ("session", end, Some(end-1), Some(0.)), ("week", end, Some(end-7*hour), None)]);
    assert_eq!(outs.iter().map(|r| (r.window.as_str(), r.at)).collect::<Vec<_>>(), [("session", end-hour), ("week", now-1)]);
}

#[test]
fn a_merged_request_establishes_activity_even_with_a_sync_gap() {
    use crate::model::UsageRow;
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let days = || super::history::request_days(&ctx).unwrap();
    let first = days();
    assert_eq!(first.len(), 60);
    assert!(first.iter().all(|d| d.known && d.requests == 0));
    let now = now_ms();
    ctx.db.with(|c| {
        c.execute("insert into peers(device_id, last_seen, last_pull, last_seq, applied_seq) values('peer',?1,?1,1,1)", [now])?;
        let row = UsageRow { request_id: "remote".into(), ts: now, profile: "p".into(), harness: "claude".into(), model: "m".into(),
            session_id: "s".into(), project: "".into(), input: 0, output: 0, cache_read: 0, cache_write: 0, ttft_ms: None, gen_ms: None };
        crate::db::upsert_usage(c, &row, "peer", None, None)?;
        Ok(())
    }).unwrap();
    assert!(days()[58].known);
    for change in ["last_seq=2", "last_seq=1,gap='{}'", "gap=null,last_pull=null"] {
        ctx.db.with(|c| Ok(c.execute(&format!("update peers set {change}"), [])?)).unwrap();
        let days = days();
        assert!(days[..59].iter().all(|d| !d.known && d.requests == 0));
        assert!(days[59].known);
        assert_eq!(days[59].requests, 1);
    }
}

#[test]
fn project_usage_follows_local_folders_and_the_remote_sessions_project() {
    use crate::model::{SessionMeta, UsageRow};
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let dir = ctx.home.join("one").display().to_string();
    let key = crate::projects::Resolver::new(&[]).resolve(&dir).key;
    let now = now_ms();
    ctx.db.with(|c| {
        let session = SessionMeta { harness: "claude".into(), profile: "p".into(), id: "remote".into(), project_key: key.clone(), ..Default::default() };
        crate::db::upsert_session(c, &crate::db::session_key(&session), &session, "peer")?;
        let mut row = UsageRow { request_id: "local".into(), ts: now, profile: "p".into(), harness: "claude".into(), model: "priced".into(),
            session_id: "local".into(), project: dir.clone(), input: 1, output: 2, cache_read: 3, cache_write: 4, ttft_ms: None, gen_ms: None };
        crate::db::upsert_usage(c, &row, &ctx.db.device, Some(0.25), None)?;
        row.request_id = "different-project".into();
        row.project = ctx.home.join("two").display().to_string();
        crate::db::upsert_usage(c, &row, &ctx.db.device, Some(0.5), None)?;
        row.request_id = "remote".into();
        row.session_id = "remote".into();
        row.model = "unpriced".into();
        crate::db::upsert_usage(c, &row, "peer", None, None)?;
        row.request_id = "outside".into();
        row.ts -= 31 * 86_400_000;
        crate::db::upsert_usage(c, &row, "peer", Some(1.), None)?;
        Ok(())
    }).unwrap();
    let project = super::history::project(&ctx, &super::history::project_key(&key)).unwrap();
    assert_eq!(super::history::project(&ctx, &key).unwrap().key, project.key);
    assert_eq!((project.tokens, project.requests, project.cost_usd), (20, 2, Some(0.25)));
    assert_eq!(project.by_model["unpriced"].cost_usd, None);
    assert_eq!((project.by_model["priced"].requests, project.by_model["unpriced"].tokens), (1, 10));
    assert_eq!(project.daily_tokens.len(), 30);
    assert!(project.daily_tokens[..29].iter().all(|d| d.tokens == 0));
    assert_eq!(project.daily_tokens[29].tokens, 20);
}

/// Gap 7: hello names the other computers this one knows, for a phone with Summaries.
#[test]
fn hello_names_the_other_computers_with_summaries() {
    let t = tempfile::tempdir().unwrap();
    let d = desk(t.path(), "A");
    d.ctx.db.with(|c| Ok(c.execute("insert into peers(device_id, name, os, app_version, incarnation, last_seen, last_seq, applied_seq, transport, presence) values('pc-2', 'LAPTOP', 'macos', '1.0', 'i', 1234, 0, 0, 'direct', '{}')", [])?)).unwrap();
    let rt = phone_rt();
    let p = pair(&rt, &d, json!({}));
    let h = rt.block_on(p.c.hello()).unwrap();
    assert_eq!(h.computers, vec![companion_proto::api::KnownComputer { id: "pc-2".into(), name: "LAPTOP".into(), os: "macos".into(), last_seen: Some(1234) }]);
    let none = pair(&rt, &d, json!({"summaries": false}));
    assert!(rt.block_on(none.c.hello()).unwrap().computers.is_empty());
}

/// #11: the last resort for a turn too big for a page (its prompt alone) is measured too: a long prompt and model of
/// characters JSON writes six bytes each still fit the budget.
#[test]
fn the_last_resort_for_a_huge_turn_fits_its_budget() {
    let turn = json!({"prompt": "\u{1}".repeat(100_000), "model": "\u{1}".repeat(100_000), "prompt_at": 1, "answer_at": 2, "steps": [], "answer": vec!["a"; 10], "answer_pos": vec![0; 10]});
    let v = super::bounded(turn, 4096);
    assert!(v.to_string().len() <= 4096, "{} bytes", v.to_string().len());
    assert_eq!(v["truncated"], true);
}

/// #14: with no mDNS running, an announcement is in place only on a loopback listener; elsewhere it is tried again.
#[test]
fn no_mdns_on_a_reachable_listener_is_an_announcement_to_try_again() {
    use crate::sync::peer::registration_took;
    assert!(registration_took(None, true));
    assert!(!registration_took(None, false));
    assert!(!registration_took(Some(false), true));
    assert!(registration_took(Some(true), false));
}

/// N6: whether a read may be kept is decided before it starts: a file still fresh when its read began is not kept,
/// however long the read took.
#[test]
fn a_read_that_began_on_a_fresh_file_is_not_kept() {
    let t = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    claude_account(&ctx);
    let cwd = t.path().join("n6b");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = session_file(&ctx, &cwd, "n6b", "hi");
    crate::index::refresh(&ctx, crate::index::Scope::All).unwrap();
    // written 1.8 s ago: fresh when the read begins, not by the time it ends
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_millis(1800)).unwrap();
    super::BEFORE_READ.with(|b| *b.borrow_mut() = Some(Box::new(|| std::thread::sleep(Duration::from_millis(400)))));
    let reads = || super::READS.with(|r| r.get());
    let before = reads();
    super::transcript_of(&ctx, "claude", "claude-main", "n6b").unwrap();
    super::transcript_of(&ctx, "claude", "claude-main", "n6b").unwrap();
    assert_eq!(reads(), before + 2, "the first read was not kept");
}

