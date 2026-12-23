//! Two or three computers in temp folders, listeners on loopback at free ports, credentials under a test prefix.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{client::Client, identity, pull_all, store, Runtime};
use crate::journal;
use crate::model::UsageRow;
use crate::pricing::Prices;
use crate::Ctx;

struct Computer {
    ctx: Arc<Ctx>,
    rt: Runtime,
    events: Arc<Mutex<Vec<Value>>>,
}

impl Drop for Computer {
    fn drop(&mut self) {
        self.rt.stop();
        let _ = crate::secrets::delete(&identity::target(&self.ctx.settings.device_id));
    }
}

fn computer(dir: &std::path::Path, name: &str) -> Computer {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let data = dir.join(name);
    let mut ctx = Ctx::open_at(&data, &dir.join("home")).unwrap();
    ctx.settings.device_name = name.into();
    ctx.settings.direct_connection = true;
    ctx.save_settings().unwrap();
    let ctx = Arc::new(Ctx::open_at(&data, &dir.join("home")).unwrap());
    let events = Arc::new(Mutex::new(vec![]));
    let ev = events.clone();
    let rt = Runtime::new(Ipv4Addr::LOCALHOST.into(), Arc::new(move |_, v| ev.lock().unwrap().push(v))).unwrap();
    // the listener up and its port saved
    let ctx = rt.ensure(&ctx).unwrap();
    Computer { ctx, rt, events }
}

fn row(id: &str, ts: i64) -> UsageRow {
    UsageRow { request_id: id.into(), profile: "work".into(), harness: "claude".into(), ts, model: "claude-opus-5-5".into(), project: "C:\\p".into(),
        session_id: "s1".into(), input: 100, output: 10, cache_read: 50, cache_write: 0, ttft_ms: Some(900), gen_ms: None }
}

fn count(ctx: &Ctx, sql: &str) -> i64 { ctx.db.with(|c| Ok(c.query_row(sql, [], |r| r.get(0))?)).unwrap() }

fn peer<'a>(st: &'a Value, id: &str) -> &'a Value { st["peers"].as_array().unwrap().iter().find(|p| p["id"] == id).expect("peer in status") }

fn port(c: &Computer) -> u16 { Ctx::open_at(&c.ctx.data, &c.ctx.home).unwrap().settings.listen_port }

/// `a` shows a code, `b` joins with it over loopback. `a` is then told `b`'s loopback address: the joiner's host
/// name does not resolve to the test's loopback listener.
fn pair(a: &Computer, b: &Computer) -> Value {
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    assert_eq!(v["code"].as_str().unwrap().len(), 6);
    let st = b.rt.pair_join(&b.ctx, v["code"].as_str().unwrap(), v["host_hint"].as_str()).unwrap();
    super::set_peer(&a.ctx, &b.ctx.settings.device_id, Some(&format!("127.0.0.1:{}", port(b))), None).unwrap();
    st
}

#[test]
fn pairing_with_the_right_code_stores_both_peers() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    let st = pair(&a, &b);
    let pa = peer(&st, &a.ctx.settings.device_id);
    assert_eq!((pa["name"].as_str(), pa["direct"].as_bool(), pa["connected"].as_bool(), pa["path"].as_str()), (Some("A"), Some(true), Some(true), Some("address")), "{st}");
    assert_eq!(pa["address"], format!("127.0.0.1:{}", port(&a)));
    assert!(pa["paired_at"].is_i64());
    let (cert, pk): (String, String) = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem, pubkey from peers where device_id=?", [&a.ctx.settings.device_id], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
    assert!(cert.starts_with("-----BEGIN CERTIFICATE-----"));
    assert_eq!(pk, identity::pubkey(&a.ctx));
    // the other side too, and it was told
    let sa = journal::status(&a.ctx).unwrap();
    let pb = peer(&sa, &b.ctx.settings.device_id);
    assert_eq!((pb["name"].as_str(), pb["direct"].as_bool()), (Some("B"), Some(true)));
    assert_eq!(sa["this"]["port"], port(&a));
    assert_eq!(sa["this"]["pairing"], Value::Null, "the code is gone once used");
    let ev = a.events.lock().unwrap().clone();
    assert_eq!((ev.len(), ev[0]["ok"].as_bool(), ev[0]["peer"]["name"].as_str()), (1, Some(true), Some("B")), "{ev:?}");
    assert_eq!(a.rt.pair_result().flatten().unwrap()["ok"], true);
}

#[test]
fn a_stranger_gets_nothing_to_try_codes_on_and_the_real_join_still_works() {
    use base64::Engine;
    use spake2::{Ed25519Group, Identity, Password, Spake2};
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    let url = format!("http://127.0.0.1:{}/pair/start", v["port"]);
    let http = reqwest::blocking::Client::builder().no_proxy().build().unwrap();
    // more guesses than the host keeps exchanges for, none of them ever finished
    for i in 0..40 {
        let id = format!("stranger-{i}");
        let (_, msg) = Spake2::<Ed25519Group>::start_a(&Password::new(b"000000"), &Identity::new(id.as_bytes()), &Identity::new(a.ctx.settings.device_id.as_bytes()));
        let r: Value = http.post(&url).json(&json!({"id": id, "msg": base64::engine::general_purpose::STANDARD.encode(msg)})).send().unwrap().json().unwrap();
        assert!(r["msg"].is_string() && r.get("payload").is_none(), "nothing sealed under a key not shown yet: {r}");
    }
    assert!(journal::status(&a.ctx).unwrap()["this"]["pairing"].is_object(), "silent guesses end nothing");
    let st = b.rt.pair_join(&b.ctx, v["code"].as_str().unwrap(), v["host_hint"].as_str()).unwrap();
    assert_eq!(st["peers"][0]["id"], a.ctx.settings.device_id.as_str(), "{st}");
    assert_eq!(count(&a.ctx, "select count(*) from peers"), 1);
}

#[test]
fn the_host_stores_the_joiners_address_from_the_sealed_payload() {
    use base64::Engine;
    use spake2::{Ed25519Group, Identity, Password, Spake2};
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    let (base, me, b64) = (format!("http://127.0.0.1:{}/pair", v["port"]), b.ctx.settings.device_id.as_str(), base64::engine::general_purpose::STANDARD);
    let http = reqwest::blocking::Client::builder().no_proxy().build().unwrap();
    let (st, msg) = Spake2::<Ed25519Group>::start_a(&Password::new(v["code"].as_str().unwrap().as_bytes()), &Identity::new(me.as_bytes()), &Identity::new(a.ctx.settings.device_id.as_bytes()));
    let r: Value = http.post(format!("{base}/start")).json(&json!({"id": me, "msg": b64.encode(msg)})).send().unwrap().json().unwrap();
    let key = st.finish(&b64.decode(r["msg"].as_str().unwrap()).unwrap()).unwrap();
    let mut mine = super::pairing::payload(&b.ctx).unwrap();
    mine["address"] = json!("sealed.example:1");
    // what travels beside the sealed payload can be rewritten on the way
    let f = http.post(format!("{base}/finish")).json(&json!({"id": me, "payload": super::pairing::seal(&key, &mine).unwrap(), "address": "rewritten.example:2"})).send().unwrap();
    assert!(f.status().is_success(), "{}", f.status());
    let stored: String = a.ctx.db.with(|c| Ok(c.query_row("select address from peers where device_id=?", [me], |r| r.get(0))?)).unwrap();
    assert_eq!(stored, "sealed.example:1");
}

/// Exchanges begun before the third wrong code are over with it, the right guess among them, while the port still
/// answers its last requests.
#[test]
fn after_three_wrong_codes_an_exchange_begun_earlier_is_refused() {
    use base64::Engine;
    use spake2::{Ed25519Group, Identity, Password, Spake2};
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    let (base, b64) = (format!("http://127.0.0.1:{}/pair", v["port"]), base64::engine::general_purpose::STANDARD);
    let code = v["code"].as_str().unwrap().to_string();
    let wrong = format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000);
    let begin = |id: &str, code: &str| {
        let http = reqwest::blocking::Client::builder().no_proxy().build().unwrap();
        let (st, msg) = Spake2::<Ed25519Group>::start_a(&Password::new(code.as_bytes()), &Identity::new(id.as_bytes()), &Identity::new(a.ctx.settings.device_id.as_bytes()));
        let r: Value = http.post(format!("{base}/start")).json(&json!({"id": id, "msg": b64.encode(msg)})).send().unwrap().json().unwrap();
        (id.to_string(), st.finish(&b64.decode(r["msg"].as_str().unwrap()).unwrap()).unwrap())
    };
    let me = b.ctx.settings.device_id.clone();
    let mine = super::pairing::payload(&b.ctx).unwrap();
    let guesses: Vec<_> = (0..3).map(|i| begin(&format!("g-{i}"), &wrong)).collect();
    // the right guess is on its way when the third wrong one lands: its request is open, its body held back
    use std::io::{Read, Write};
    let (_, key) = begin(&me, &code);
    let body = json!({"id": me, "payload": super::pairing::seal(&key, &mine).unwrap()}).to_string();
    let mut held = std::net::TcpStream::connect(format!("127.0.0.1:{}", v["port"])).unwrap();
    held.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(held, "POST /pair/finish HTTP/1.1\r\nhost: x\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), &body[..10]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    for (id, key) in &guesses {
        let r = reqwest::blocking::Client::builder().no_proxy().build().unwrap().post(format!("{base}/finish"))
            .json(&json!({"id": id, "payload": super::pairing::seal(key, &json!({"id": "x"})).unwrap()})).send().unwrap();
        assert_eq!(r.status(), 403);
    }
    held.write_all(&body.as_bytes()[10..]).unwrap();
    let mut said = String::new();
    held.read_to_string(&mut said).unwrap();
    assert!(said.starts_with("HTTP/1.1 410"), "{said}");
    assert_eq!(count(&a.ctx, "select count(*) from peers"), 0);
}

#[test]
fn a_wrong_code_fails_and_stores_nothing() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    let v = a.rt.pair_start(&a.ctx, Some("127.0.0.1")).unwrap();
    let wrong = format!("{:06}", (v["code"].as_str().unwrap().parse::<u32>().unwrap() + 1) % 1_000_000);
    let e = b.rt.pair_join(&b.ctx, &wrong, v["host_hint"].as_str()).unwrap_err();
    assert!(format!("{e:#}").contains("did not match"), "{e:#}");
    assert_eq!((count(&a.ctx, "select count(*) from peers"), count(&b.ctx, "select count(*) from peers")), (0, 0));
    assert!(a.events.lock().unwrap().is_empty());
    assert!(journal::status(&a.ctx).unwrap()["this"]["pairing"].is_object(), "one wrong code does not end it");
    for _ in 0..2 { let _ = b.rt.pair_join(&b.ctx, &wrong, v["host_hint"].as_str()); }
    let ev = a.events.lock().unwrap().clone();
    assert_eq!((ev.len(), ev[0]["ok"].as_bool()), (1, Some(false)), "three wrong codes end it: {ev:?}");
    assert_eq!(journal::status(&a.ctx).unwrap()["this"]["pairing"], Value::Null);
    std::thread::sleep(std::time::Duration::from_millis(2500));
    assert!(b.rt.pair_join(&b.ctx, v["code"].as_str().unwrap(), v["host_hint"].as_str()).is_err(), "the route is gone");
}

#[test]
fn after_pairing_as_chunks_reach_b_over_tls_and_apply_once() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let prices: Prices = [("claude-opus-5-5".to_string(), crate::pricing::Price { input: 10.0, output: 10.0, cache_read: 1.0, cache_write: 1.0 })].into_iter().collect();
    assert_eq!(a.ctx.db.insert_usage(&[row("claude:1", 1_000), row("claude:2", 2_000)], &prices).unwrap(), 2, "direct on: the journal records");
    a.ctx.db.tag_set("project", "github.com/o/r", &["release".into()]).unwrap();
    a.rt.tick(&a.ctx);
    let man = store::manifest(&a.ctx, &a.ctx.settings.device_id).unwrap();
    assert_eq!(man["chunks"].as_array().unwrap().len(), 1);
    assert!(man["chunks"][0]["sig"].as_str().unwrap().len() > 60, "{man}");
    b.rt.tick(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 2);
    let (dev, cost): (String, f64) = b.ctx.db.with(|c| Ok(c.query_row("select device, cost_usd from usage where request_id='claude:1'", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
    assert_eq!(dev, a.ctx.settings.device_id);
    assert!((cost - 0.00115).abs() < 1e-9);
    assert_eq!(b.ctx.db.tags_of("project").unwrap()["github.com/o/r"], vec!["release".to_string()]);
    let st = journal::status(&b.ctx).unwrap();
    let pa = peer(&st, &a.ctx.settings.device_id);
    assert_eq!((pa["applied_seq"].as_i64(), pa["last_seq"].as_i64(), pa["connected"].as_bool()), (Some(3), Some(3), Some(true)), "{st}");
    assert!(pa["last_pull"].is_i64());
    // B keeps A's chunk to relay it, and a second pull adds nothing
    assert_eq!(store::manifest(&b.ctx, &a.ctx.settings.device_id).unwrap()["chunks"].as_array().unwrap().len(), 1);
    pull_all(&b.ctx);
    assert_eq!((count(&b.ctx, "select count(*) from usage"), count(&b.ctx, "select count(*) from cursors2")), (2, 1));
    assert_eq!(count(&b.ctx, "select count(*) from outbox"), 0, "nothing merged bounces back");
}

#[test]
fn bs_presence_reaches_a_within_a_poll() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    a.rt.tick(&a.ctx);
    let st = journal::status(&a.ctx).unwrap();
    let pb = peer(&st, &b.ctx.settings.device_id);
    assert!(pb["presence_at"].as_i64().unwrap() > 0, "{st}");
    assert_eq!((pb["connected"].as_bool(), pb["path"].as_str(), pb["running"].as_array().map(|r| r.len())), (Some(true), Some("address"), Some(0)));
    let p: String = a.ctx.db.with(|c| Ok(c.query_row("select presence from peers where device_id=?", [&b.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let p: Value = serde_json::from_str(&p).unwrap();
    assert!(p["accounts"].is_object() && p["tps_5m"].is_number(), "{p}");
}

#[test]
fn a_connection_from_an_unpaired_certificate_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, x) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "X"));
    pair(&a, &b);
    a.rt.tick(&a.ctx);
    let a_cert: String = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [&a.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let ok = Client::connect(&identity::load(&b.ctx).unwrap(), &a_cert, "127.0.0.1", port(&a)).unwrap().json("/v1/hello").unwrap().unwrap();
    assert_eq!(ok["id"], a.ctx.settings.device_id);
    assert_eq!(ok["origins"], json!([a.ctx.settings.device_id]));
    let e = Client::connect(&identity::load(&x.ctx).unwrap(), &a_cert, "127.0.0.1", port(&a)).unwrap().json("/v1/hello").unwrap_err();
    assert!(!format!("{e:#}").is_empty());
    assert_eq!(count(&a.ctx, "select count(*) from peers"), 1, "X is not known to A");
}

#[test]
fn forget_makes_the_next_hello_fail() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let a_cert: String = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [&a.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let id_b = identity::load(&b.ctx).unwrap();
    assert!(Client::connect(&id_b, &a_cert, "127.0.0.1", port(&a)).unwrap().json("/v1/hello").is_ok());
    let st = super::forget(&a.ctx, "B").unwrap();
    assert!(st["peers"].as_array().unwrap().is_empty(), "{st}");
    assert!(!store::dir(&a.ctx, &b.ctx.settings.device_id).exists());
    assert!(Client::connect(&id_b, &a_cert, "127.0.0.1", port(&a)).unwrap().json("/v1/hello").is_err(), "a forgotten certificate is refused at the handshake");
    assert!(super::forget(&a.ctx, "B").is_err());
}

/// A renamed computer, and one that went on as another by a restore, answers as it is now, without a restart.
#[test]
fn a_renamed_computer_answers_with_its_new_name_and_certificate() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let aid = a.ctx.settings.device_id.clone();
    let at = port(&a);
    crate::ctx::change_settings(&a.ctx.data, |s| { s.device_name = "Workstation".into(); Ok(()) }).unwrap();
    a.rt.tick(&a.ctx);
    b.rt.tick(&b.ctx);
    let st = journal::status(&b.ctx).unwrap();
    assert_eq!((peer(&st, &aid)["name"].as_str(), peer(&st, &aid)["connected"].as_bool(), port(&a)), (Some("Workstation"), Some(true), at), "{st}");
    // another id, with the key it had
    crate::secrets::write(&identity::target("adopted"), "hrm", hex::encode([9u8; 32]).as_bytes()).unwrap();
    crate::ctx::change_settings(&a.ctx.data, |s| { s.device_id = "adopted".into(); Ok(()) }).unwrap();
    let ctx = a.rt.ensure(&a.ctx).unwrap();
    assert_eq!(ctx.settings.device_id, "adopted");
    let me = identity::load(&ctx).unwrap();
    assert!(super::client::is_own_listener(&me, (Ipv4Addr::LOCALHOST, at).into()));
    let _ = crate::secrets::delete(&identity::target("adopted"));
}

/// A computer that is forgotten stays away though another one still relays it, until the owner pairs with it again.
#[test]
fn a_forgotten_computer_stays_away_while_another_relays_it_and_comes_back_when_paired() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, c) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "C"));
    pair(&a, &b);
    pair(&b, &c);
    let cid = c.ctx.settings.device_id.clone();
    let spend = |id: &str, ts: i64| { c.ctx.db.insert_usage(&[row(id, ts)], &Prices::new()).unwrap(); c.rt.tick(&c.ctx); b.rt.tick(&b.ctx); a.rt.tick(&a.ctx); };
    let known = || journal::status(&a.ctx).unwrap()["peers"].as_array().unwrap().iter().any(|p| p["id"] == cid.as_str());
    spend("claude:c1", 1_000);
    assert!(known() && count(&a.ctx, "select count(*) from usage") == 1);
    let st = super::forget(&a.ctx, "C").unwrap();
    assert_eq!((st["forgotten"][0]["id"].as_str(), st["forgotten"][0]["name"].as_str()), (Some(cid.as_str()), Some("C")));
    spend("claude:c2", 2_000);
    assert!(!known(), "B still lists it");
    assert_eq!(count(&a.ctx, "select count(*) from usage"), 1, "what was merged stays, nothing new is taken");
    // a record another transport brings says nothing either
    assert!(!journal::learn_device(&a.ctx, &cid, &crate::sync::folder::device_record(&c.ctx).unwrap()).unwrap());
    // paired again: back, with what was missed
    pair(&c, &a);
    a.rt.tick(&a.ctx);
    assert!(known());
    assert_eq!(count(&a.ctx, "select count(*) from usage"), 2);
    assert!(journal::status(&a.ctx).unwrap()["forgotten"].as_array().unwrap().is_empty());
    // or let back by hand, for one that is never paired
    super::forget(&a.ctx, "C").unwrap();
    super::remember(&a.ctx, "c").unwrap();
    a.rt.tick(&a.ctx);
    assert!(known());
    assert!(super::remember(&a.ctx, "C").is_err());
}

/// On a hub a forgotten computer stays away while it is still listed; removed there and joined again with a new code,
/// it is the owner's doing and it is let back. Listed again with the record it had (a hub put back from a backup), it
/// is not.
#[test]
fn a_forgotten_computer_is_let_back_by_a_new_join_on_the_hub_not_by_still_being_there() {
    let t = tempfile::tempdir().unwrap();
    let a = computer(t.path(), "A");
    let c = computer(t.path(), "C");
    let key = identity::load(&c.ctx).unwrap();
    a.ctx.db.with(|db| Ok(db.execute("insert into forgotten(device_id, name, at, pubkey, signed) values('dev-c', 'C', 10, ?, 12)", [key.pubkey()])?)).unwrap();
    let away = || journal::forgotten(&a.ctx, "dev-c").unwrap();
    // each listed computer with when it signed its record, 0 for one that is not signed
    let on = |ids: &[(&str, i64)]| ids.iter().map(|(i, at)| {
        let mut rec = json!({"id": i, "updated_at": at});
        if *at > 0 { key.sign_record(&mut rec); }
        rec
    }).collect::<Vec<_>>();
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 20)])).unwrap();
    assert!(away(), "it never left");
    journal::back_on_hub(&a.ctx, "https://two", &on(&[("dev-a", 1)])).unwrap();
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 20)])).unwrap();
    assert!(away(), "gone from another hub says nothing about this one");
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1)])).unwrap();
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 5)])).unwrap();
    assert!(away(), "listed again with a record from before it was forgotten");
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 0)])).unwrap();
    assert!(away(), "nor with none it signed");
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 12)])).unwrap();
    assert!(away(), "nor with the last one seen, when its clock ran ahead of this one's");
    let mut other = json!({"id": "dev-c", "updated_at": 20});
    identity::load(&a.ctx).unwrap().sign_record(&mut other);
    journal::back_on_hub(&a.ctx, "https://one", &[other]).unwrap();
    assert!(away(), "nor with one signed by another key");
    a.ctx.db.with(|db| Ok(db.execute("update forgotten set pubkey = ''", [])?)).unwrap();
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-c", 20)])).unwrap();
    assert!(away(), "nor when its key was not known: the owner lets it back");
    a.ctx.db.with(|db| Ok(db.execute("update forgotten set pubkey = ?", [key.pubkey()])?)).unwrap();
    journal::back_on_hub(&a.ctx, "https://one", &on(&[("dev-a", 1), ("dev-c", 20)])).unwrap();
    assert!(!away());
}

#[test]
fn c_unreachable_by_a_is_pulled_through_b_with_its_signature_verified() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, c) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "C"));
    pair(&a, &b);
    pair(&b, &c);
    c.ctx.db.insert_usage(&[row("claude:c1", 1_000)], &Prices::new()).unwrap();
    c.rt.tick(&c.ctx);
    b.rt.tick(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1);
    // A knows nothing of C and cannot reach it; B lists it
    assert_eq!(count(&a.ctx, "select count(*) from peers"), 1);
    a.rt.tick(&a.ctx);
    assert_eq!(count(&a.ctx, "select count(*) from usage"), 1);
    let st = journal::status(&a.ctx).unwrap();
    let pc = peer(&st, &c.ctx.settings.device_id);
    assert_eq!((pc["name"].as_str(), pc["path"].as_str(), pc["relayed_by"].as_str(), pc["direct"].as_bool(), pc["connected"].as_bool()),
        (Some("C"), Some("relay"), Some(b.ctx.settings.device_id.as_str()), Some(false), Some(false)), "{st}");
    assert_eq!(journal::pubkey_of(&a.ctx, &c.ctx.settings.device_id).unwrap(), identity::pubkey(&c.ctx), "C's key came in B's copy of C's signed record");
    // B presents C's record under another key: ignored, and C's next chunk still verifies against the real key
    let mut fake = store::device(&b.ctx, &c.ctx.settings.device_id).unwrap();
    identity::load(&b.ctx).unwrap().sign_record(&mut fake);
    store::put_device(&b.ctx, &c.ctx.settings.device_id, &fake).unwrap();
    c.ctx.db.insert_usage(&[row("claude:c2", 2_000)], &Prices::new()).unwrap();
    c.rt.tick(&c.ctx);
    b.rt.tick(&b.ctx);
    a.rt.tick(&a.ctx);
    assert_eq!(count(&a.ctx, "select count(*) from usage"), 2);
    assert_eq!(journal::pubkey_of(&a.ctx, &c.ctx.settings.device_id).unwrap(), identity::pubkey(&c.ctx));
}

#[test]
fn a_tampered_chunk_is_skipped() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::publish(&a.ctx).unwrap();
    let me = a.ctx.settings.device_id.clone();
    let mut man = store::manifest(&a.ctx, &me).unwrap();
    let file = man["chunks"][0]["file"].as_str().unwrap().to_string();
    let path = store::dir(&a.ctx, &me).join("journal").join(&file);
    let good = std::fs::read(&path).unwrap();
    let bad = String::from_utf8(good.clone()).unwrap().replace("\"output\":10", "\"output\":99");
    std::fs::write(&path, &bad).unwrap();
    pull_all(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 0, "the bytes do not match the manifest");
    // a manifest made to match the changed bytes still carries A's signature of the real chunk
    man["chunks"][0]["sha256"] = json!(crate::util::sha256_hex(bad.as_bytes()));
    crate::util::write_atomic(&store::dir(&a.ctx, &me).join("manifest.json"), man.to_string().as_bytes()).unwrap();
    pull_all(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 0, "the signature does not verify");
    assert_eq!(count(&b.ctx, "select count(*) from cursors2"), 0);
    // put right, it applies once
    std::fs::write(&path, &good).unwrap();
    man["chunks"][0]["sha256"] = json!(crate::util::sha256_hex(&good));
    crate::util::write_atomic(&store::dir(&a.ctx, &me).join("manifest.json"), man.to_string().as_bytes()).unwrap();
    pull_all(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from usage"), 1);
    let out: i64 = b.ctx.db.with(|c| Ok(c.query_row("select output from usage", [], |r| r.get(0))?)).unwrap();
    assert_eq!(out, 10);
}

/// Phase 5's follow-up for phase 3: a transcript is fetched from a connected computer before the folder.
#[test]
fn paired_directly_with_no_folder_a_transcript_is_asked_of_the_computer_it_ran_on() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let mut reg = a.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    a.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("app");
    let f = a.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s1.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": "2026-11-05T10:00:00.000Z", "message": {"role": "user", "content": "fix the build"}}))).unwrap();
    let ts = crate::harness::parse::ts_ms("2026-11-05T10:00:00.000Z");
    a.ctx.db.journal_session(&crate::model::SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: "s1".into(), title: "fix the build".into(), cwd: cwd.display().to_string(), started_at: ts, last_active_at: ts,
        project_key: "k".into(), project_name: "r".into(), source_path: f.display().to_string(), ..Default::default() }).unwrap();
    journal::publish(&a.ctx).unwrap();
    pull_all(&b.ctx);
    assert_eq!(count(&b.ctx, "select count(*) from sessions where id = 's1'"), 1, "the session came over");
    assert_eq!(b.ctx.db.with(|c| { crate::transcripts::tables(c)?; Ok(c.query_row("select count(*) from transcripts", [], |r| r.get::<_, i64>(0))?) }).unwrap(), 0, "no transcript entry: none is carried without a folder");
    let fetched = crate::transcripts::fetch(&b.ctx, &a.ctx.settings.device_id, "claude", "claude-main", "s1").unwrap();
    assert_eq!(std::fs::read(&fetched.path).unwrap(), std::fs::read(&f).unwrap());
    assert_eq!(fetched.source_rel, "s1.jsonl");
    // A gone: the reason, not a promise of a sync round that never comes
    a.rt.stop();
    let e = crate::transcripts::fetch(&b.ctx, &a.ctx.settings.device_id, "claude", "claude-main", "s1").unwrap_err();
    assert!(format!("{e:#}").contains("not connected now"), "{e:#}");
}

#[test]
fn computers_talk_directly_only_while_no_folder_is_in_use() {
    let t = tempfile::tempdir().unwrap();
    let shared = t.path().join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    let (mut a, mut b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    for c in [&mut a, &mut b] {
        let mut x = Ctx::open_at(&c.ctx.data, &c.ctx.home).unwrap();
        x.settings.sync_mode = "folder".into();
        x.settings.sync_folder = shared.display().to_string();
        x.save_settings().unwrap();
        c.ctx = Arc::new(Ctx::open_at(&c.ctx.data, &c.ctx.home).unwrap());
    }
    let mut reg = a.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    a.ctx.save_registry(&reg).unwrap();
    let cwd = t.path().join("app");
    std::fs::create_dir_all(&cwd).unwrap();
    let f = a.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s1.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": "2026-11-05T10:00:00.000Z", "message": {"role": "user", "content": "fix the build"}}))).unwrap();
    let ts = crate::harness::parse::ts_ms("2026-11-05T10:00:00.000Z");
    a.ctx.db.journal_session(&crate::model::SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: "s1".into(), title: "fix the build".into(), cwd: cwd.display().to_string(), started_at: ts, last_active_at: ts,
        project_key: "k".into(), project_name: "r".into(), source_path: f.display().to_string(), ..Default::default() }).unwrap();
    journal::round(&a.ctx).unwrap();
    journal::round(&b.ctx).unwrap();
    assert_eq!(count(&b.ctx, "select count(*) from transcripts"), 1);
    // the folder's copy is gone (not synced yet): while the folder is the way in use A is not asked, nor paired with
    std::fs::remove_dir_all(shared.join("devices").join(&a.ctx.settings.device_id).join("transcripts")).unwrap();
    assert!(crate::transcripts::fetch(&b.ctx, &a.ctx.settings.device_id, "claude", "claude-main", "s1").is_err());
    assert!(b.rt.pair_start(&b.ctx, None).unwrap_err().to_string().contains("shared folder"));
    // the folder left, A answers over the direct connection with the same bytes
    for c in [&mut a, &mut b] { c.ctx = Arc::new(journal::configure(&c.ctx.data, &c.ctx.home, &json!({"sync_mode": "off"})).unwrap()); }
    let fetched = crate::transcripts::fetch(&b.ctx, &a.ctx.settings.device_id, "claude", "claude-main", "s1").unwrap();
    assert_eq!(std::fs::read(&fetched.path).unwrap(), std::fs::read(&f).unwrap());
    // and B, holding the fetched copy, serves it to a third computer the same way
    let c = computer(t.path(), "C");
    pair(&b, &c);
    let b_cert: String = c.ctx.db.with(|x| Ok(x.query_row("select cert_pem from peers where device_id=?", [&b.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let bytes = Client::connect(&identity::load(&c.ctx).unwrap(), &b_cert, "127.0.0.1", port(&b)).unwrap().bytes(&format!("/v1/transcript/{}/claude/claude-main/s1", a.ctx.settings.device_id), crate::transcripts::MAX_FETCH_BYTES).unwrap();
    assert_eq!(zstd::decode_all(&bytes[..]).unwrap(), std::fs::read(&f).unwrap());
    assert!(Client::connect(&identity::load(&c.ctx).unwrap(), &b_cert, "127.0.0.1", port(&b)).unwrap().bytes("/v1/transcript/nobody/claude/claude-main/s1", crate::transcripts::MAX_FETCH_BYTES).is_err());

    // A live read sees a new turn without replacing the already verified copy.
    let original = std::fs::read_to_string(&f).unwrap();
    let next = json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": "2026-11-05T10:01:00.000Z", "message": {"role": "user", "content": "check the installer"}});
    std::fs::write(&f, format!("{original}{next}\n")).unwrap();
    let origin = &a.ctx.settings.device_id;
    let now = crate::util::now_ms();
    let active = json!({"at": now, "running": [{"session_id": "s1"}]}).to_string();
    b.ctx.db.with(|db| {
        db.execute("update peers set presence=?, presence_seen=? where device_id=?", rusqlite::params![active, now, origin])?;
        Ok(())
    }).unwrap();
    let read = || crate::transcripts::remote_transcript(&b.ctx, origin, "claude-main", "s1").unwrap();
    let live = read();
    assert!(live.meta.open_elsewhere);
    assert!(live.turns.iter().any(|t| t.prompt == "check the installer"));
    assert_eq!(std::fs::read_to_string(&fetched.path).unwrap(), original);
    // read again with nothing new: the other computer says so and sends nothing; a new line is sent
    let ask = |have: &str| super::client::transcript_now(&b.ctx, origin, "claude", "claude-main", "s1", have).unwrap();
    let sent = ask("none").expect("another one than the asker has");
    assert_eq!(ask(&crate::util::sha256_hex(&sent)), None);
    assert_eq!(read().turns.len(), live.turns.len());
    let more = json!({"type": "user", "sessionId": "s1", "cwd": cwd, "timestamp": "2026-11-05T10:02:00.000Z", "message": {"role": "user", "content": "and the signature"}});
    std::fs::write(&f, format!("{original}{next}\n{more}\n")).unwrap();
    assert_eq!(read().turns.last().unwrap().prompt, "and the signature");

    std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_len(crate::transcripts::MAX_FETCH_BYTES + 1).unwrap();
    assert!(crate::sync::transcripts::own_zst(&a.ctx, "claude", "claude-main", "s1").is_err());
    assert!(!read().turns.iter().any(|t| t.prompt == "check the installer"), "an oversized live copy falls back to the verified snapshot");
}

#[test]
fn an_answer_longer_than_the_asker_allows_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    a.ctx.db.insert_usage(&[row("claude:1", 1_000)], &Prices::new()).unwrap();
    journal::publish(&a.ctx).unwrap();
    let me = &a.ctx.settings.device_id;
    let man = store::manifest(&a.ctx, me).unwrap();
    let (path, len) = (format!("/v1/chunk/{me}/{}", man["chunks"][0]["file"].as_str().unwrap()), man["chunks"][0]["bytes"].as_u64().unwrap());
    let a_cert: String = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [me], |r| r.get(0))?)).unwrap();
    let c = Client::connect(&identity::load(&b.ctx).unwrap(), &a_cert, "127.0.0.1", port(&a)).unwrap();
    assert_eq!(c.bytes(&path, len).unwrap().len() as u64, len);
    let e = c.bytes(&path, len - 1).unwrap_err();
    assert!(format!("{e:#}").contains("not taken"), "one byte over: {e:#}");
}

#[test]
fn presence_and_transcripts_switched_off_are_not_served_to_a_paired_computer_either() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let mut reg = a.ctx.registry().unwrap();
    reg.add_profile(crate::registry::Profile { name: "claude-main".into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }).unwrap();
    a.ctx.save_registry(&reg).unwrap();
    let f = a.ctx.home.join(".claude").join("projects").join("app").join("s1.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, "{}\n").unwrap();
    a.ctx.db.journal_session(&crate::model::SessionMeta { harness: "claude".into(), profile: "claude-main".into(), id: "s1".into(), last_active_at: 1, source_path: f.display().to_string(), ..Default::default() }).unwrap();
    let a_cert: String = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [&a.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let c = Client::connect(&identity::load(&b.ctx).unwrap(), &a_cert, "127.0.0.1", port(&a)).unwrap();
    let transcript = format!("/v1/transcript/{}/claude/claude-main/s1", a.ctx.settings.device_id);
    assert!(c.json("/v1/presence").unwrap().is_some() && c.json(&transcript).is_err(), "both on: presence answers, and the transcript (which is no JSON)");
    // switched off while the listener runs: it holds at once
    journal::configure(&a.ctx.data, &a.ctx.home, &json!({"sync_presence": false, "sync_transcripts": false})).unwrap();
    assert_eq!(c.json("/v1/presence").unwrap(), None);
    assert_eq!(c.json(&transcript).unwrap(), None);
}

/// B's copy of C's journal without its first chunk, as after its cache was pruned.
fn prune_first(b: &Computer, c: &Computer) {
    let dir = store::dir(&b.ctx, &c.ctx.settings.device_id);
    let mut man = store::manifest(&b.ctx, &c.ctx.settings.device_id).unwrap();
    let first = man["chunks"].as_array_mut().unwrap().remove(0);
    std::fs::remove_file(dir.join("journal").join(first["file"].as_str().unwrap())).unwrap();
    crate::util::write_atomic(&dir.join("manifest.json"), man.to_string().as_bytes()).unwrap();
}

#[test]
fn a_journal_whose_start_a_relay_no_longer_holds_is_taken_at_once_and_what_was_passed_comes_from_the_computer_itself() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, c) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "C"));
    pair(&a, &b);
    pair(&b, &c);
    for r in ["claude:c1", "claude:c2"] {
        c.ctx.db.insert_usage(&[row(r, 1_000)], &Prices::new()).unwrap();
        c.rt.tick(&c.ctx);
        b.rt.tick(&b.ctx);
    }
    prune_first(&b, &c);
    let c_id = c.ctx.settings.device_id.clone();
    let card = || { let st = journal::status(&a.ctx).unwrap(); let p = peer(&st, &c_id); (count(&a.ctx, "select count(*) from usage"), p["applied_seq"].as_i64(), p["gap"].clone()) };
    // A hears of C through B alone: what B holds is taken in the same pull, as before, and the card says what was passed
    a.rt.tick(&a.ctx);
    assert_eq!(card(), (1, Some(2), json!({"from": 1, "to": 1})));
    // a list of another incarnation that brings nothing leaves the record
    assert_eq!(journal::apply_manifest(&a.ctx, &c_id, &json!({"incarnation": "another", "chunks": []}), &|_| anyhow::bail!("not read")).unwrap(), 0);
    assert_eq!(card().2, json!({"from": 1, "to": 1}));
    // the relay does not have it: asked again, the card goes on saying so
    a.rt.tick(&a.ctx);
    assert_eq!(card(), (1, Some(2), json!({"from": 1, "to": 1})));
    // C itself, paired later, lists its whole journal: what was passed is read from it, and the card says nothing more
    pair(&c, &a);
    a.rt.tick(&a.ctx);
    assert_eq!(peer(&journal::status(&a.ctx).unwrap(), &c_id)["connected"], true);
    assert_eq!(card(), (2, Some(2), Value::Null));
    super::forget(&a.ctx, &c_id).unwrap();
    assert!(journal::status(&a.ctx).unwrap()["peers"].as_array().unwrap().iter().all(|p| p["id"] != c_id.as_str()));
}

#[test]
fn polls_within_half_a_minute_get_one_making_of_the_record_and_presence_and_the_key_is_not_written_again() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    journal::publish(&a.ctx).unwrap();
    a.ctx.db.with(|c| Ok(c.execute_batch("create table writes(n); create trigger key_writes after insert on kv when new.k = 'device:pubkey' begin insert into writes values(1); end;")?)).unwrap();
    let a_cert: String = b.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [&a.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let c = Client::connect(&identity::load(&b.ctx).unwrap(), &a_cert, "127.0.0.1", port(&a)).unwrap();
    let poll = || (c.json(&format!("/v1/chunks/{}", a.ctx.settings.device_id)).unwrap().unwrap()["device"].clone(), c.json("/v1/presence").unwrap().unwrap());
    let first = poll();
    assert!(identity::record_ok(&first.0) && first.1["at"].is_i64(), "{first:?}");
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(poll(), first, "the same signed record and presence, not made again");
    for _ in 0..3 { identity::load(&a.ctx).unwrap(); }
    assert_eq!(count(&a.ctx, "select count(*) from writes"), 0, "the key was there already");
    // and what is kept is made again once it is half a minute old
    let (slot, made) = (super::listener::Kept::default(), std::cell::Cell::new(0));
    let ask = || super::listener::kept(&slot, || { made.set(made.get() + 1); Ok(json!(made.get())) }).unwrap();
    assert_eq!((ask(), ask()), (json!(1), json!(1)));
    slot.lock().unwrap().as_mut().unwrap().0 = std::time::Instant::now().checked_sub(super::listener::KEPT).expect("the clock has run for half a minute");
    assert_eq!((ask(), ask()), (json!(2), json!(2)), "made once more, then kept again");
}

#[test]
fn the_address_a_paired_computer_last_answered_at_is_tried_first() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    a.rt.tick(&a.ctx);
    let b_id = b.ctx.settings.device_id.clone();
    // mDNS names another place for B, and its place comes before the address the owner gave
    super::mdns::found_for_test(&b_id, "127.0.0.1".parse().unwrap(), 1);
    let p = journal::peers(&a.ctx).unwrap().into_iter().find(|p| p.id == b_id).unwrap();
    assert_eq!(p.last_good, format!("127.0.0.1:{}", port(&b)));
    let order: Vec<(String, u16)> = super::client::candidates(&p).into_iter().map(|(h, port, _)| (h, port)).collect();
    assert_eq!(order, [("127.0.0.1".to_string(), port(&b)), ("127.0.0.1".to_string(), 1)]);
}

/// The names of the keys a computer's vault holds, with whether each is deleted.
fn vault_items(ctx: &Ctx) -> Vec<(String, bool)> {
    crate::sync::vault::status(ctx)["items"].as_array().unwrap().iter().map(|i| (i["name"].as_str().unwrap().to_string(), i["deleted"] == true)).collect()
}

fn provider(id: &str) -> crate::registry::Provider {
    crate::registry::Provider { id: id.into(), name: id.into(), base_url: "https://openrouter.ai/api/v1".into(), format: "openai".into(), models: vec![], no_key: false }
}

#[test]
fn a_key_reaches_a_paired_computer_with_the_vault_key_and_no_other() {
    use crate::sync::vault;
    let t = tempfile::tempdir().unwrap();
    let (a, b, c) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "C"));
    pair(&a, &b);
    pair(&a, &c);
    let (a_ctx, shown) = vault::turn_on(&a.ctx, None).unwrap();
    let a_ctx = Arc::new(a_ctx);
    let (b_ctx, none) = vault::turn_on(&b.ctx, shown.as_deref()).unwrap();
    let b_ctx = Arc::new(b_ctx);
    assert!(shown.is_some() && none.is_none(), "the first computer makes the key, the second takes it");
    let id = format!("or-{}", crate::util::uuid4());
    crate::service::provider_add(&a_ctx, provider(&id), Some("pk-one")).unwrap();
    assert_eq!(vault_items(&a_ctx), [(id.clone(), false)]);
    assert!(!String::from_utf8_lossy(&std::fs::read(a_ctx.data.join("vault.bin")).unwrap()).contains("pk-one"), "sealed on disk");
    // C is paired with A, and key sync is off there: nothing to fetch, nothing taken
    c.rt.tick(&c.ctx);
    assert!(vault_items(&c.ctx).is_empty());
    // B fetches A's vault over the direct connection; the provider is not on B's list yet, so the key waits
    b.rt.tick(&b_ctx);
    assert_eq!(vault_items(&b_ctx), [(id.clone(), false)]);
    assert_eq!(vault::status(&b_ctx)["waiting"], 1);
    let mut reg = b_ctx.registry().unwrap();
    reg.providers.push(provider(&id));
    b_ctx.save_registry(&reg).unwrap();
    b.rt.tick(&b_ctx);
    let st = vault::status(&b_ctx);
    assert_eq!((st["waiting"].as_u64(), st["items"][0]["applied"].as_bool()), (Some(0), Some(true)), "{st}");
    // removed on A: B deletes its copy too
    crate::service::provider_remove(&a_ctx, &id).unwrap();
    b.rt.tick(&b_ctx);
    assert_eq!(vault_items(&b_ctx), [(id.clone(), true)]);
    assert_eq!(vault::status(&b_ctx)["items"][0]["applied"], true);
    // C turns key sync on with a vault key of its own: A's vault is told apart, never merged
    let (c_ctx, _) = vault::turn_on(&c.ctx, None).unwrap();
    let c_ctx = Arc::new(c_ctx);
    c.rt.tick(&c_ctx);
    let st = vault::status(&c_ctx);
    assert!(st["items"].as_array().unwrap().is_empty() && st["other_keys"].as_array().unwrap().iter().any(|o| o == &json!(a_ctx.settings.device_id)), "{st}");
    // and once it enters A's key, it catches up
    vault::turn_on(&c_ctx, Some(&vault::show(&a_ctx).unwrap())).unwrap();
    c.rt.tick(&c_ctx);
    assert_eq!(vault_items(&c_ctx), [(id.clone(), true)]);
    assert!(vault::status(&c_ctx)["other_keys"].as_array().unwrap().is_empty());
    // turned off on A: its route answers nothing at once
    vault::turn_off(&a_ctx).unwrap();
    let id_a = identity::load(&b_ctx).unwrap();
    let cert = journal::peers(&b_ctx).unwrap().into_iter().find(|p| p.id == a_ctx.settings.device_id).unwrap().cert_pem;
    assert!(Client::connect(&id_a, &cert, "127.0.0.1", port(&a)).unwrap().bytes("/v1/vault", 1 << 20).is_err());
    for x in [&a_ctx, &b_ctx, &c_ctx] { let _ = crate::secrets::delete(&format!("{}:vault-key:{}", crate::secrets::prefix(), x.settings.device_id)); }
}

/// Pairing beside a listener is only for this computer's own one (another process of it). A port held by another
/// program, or by another computer's listener, is the bind error it is: no pairing that saves an unusable address.
#[test]
fn pairing_on_a_port_another_program_holds_fails_with_the_bind_error() {
    let t = tempfile::tempdir().unwrap();
    let other = computer(t.path(), "B");
    let squatter = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    for held in [squatter.local_addr().unwrap().port(), port(&other)] {
        let data = t.path().join(format!("A{held}"));
        let mut ctx = Ctx::open_at(&data, &t.path().join("home")).unwrap();
        (ctx.settings.device_name, ctx.settings.direct_connection, ctx.settings.listen_port) = ("A".into(), true, held);
        ctx.save_settings().unwrap();
        let ctx = Arc::new(Ctx::open_at(&data, &t.path().join("home")).unwrap());
        let rt = Runtime::new(Ipv4Addr::LOCALHOST.into(), Arc::new(|_, _| {})).unwrap();
        let e = rt.pair_start(&ctx, Some("127.0.0.1")).unwrap_err();
        assert!(e.chain().any(|c| c.downcast_ref::<std::io::Error>().is_some_and(|io| io.kind() == std::io::ErrorKind::AddrInUse)), "port {held}: {e:#}");
        rt.stop();
        let _ = crate::secrets::delete(&identity::target(&ctx.settings.device_id));
    }
}

/// The addresses a phone is offered, from a computer like the owner's: the LAN first, the VPN's CGNAT address after it,
/// then `<name>.local` and the bare name; the Hyper-V and WSL switches, Docker, loopback, link-local and IPv6 left out.
#[test]
fn a_phone_is_offered_the_lan_addresses_then_the_local_name_then_the_bare_one() {
    use super::pairing::{lan_addresses, phone_hosts};
    let i = |n: &str, a: &str| (n.to_string(), a.parse::<std::net::IpAddr>().unwrap());
    let ifaces = [
        i("vEthernet (WSL (Hyper-V firewall))", "172.23.112.1"), i("vEthernet (Default Switch)", "172.31.176.1"), i("Bluetooth Network Connection", "169.254.83.36"),
        i("Pangolin", "100.64.0.2"), i("Ethernet 2", "192.168.1.20"), i("Ethernet 2", "fe80::1"), i("docker0", "172.17.0.1"), i("Loopback Pseudo-Interface 1", "127.0.0.1"),
        i("Wi-Fi", "10.0.0.7"), i("Wi-Fi", "10.0.0.7"), i("tailscale0", "100.127.0.9"), i("Public", "8.8.8.8"), i("Not CGNAT", "100.128.0.1"),
    ];
    let lan = lan_addresses(&ifaces);
    assert_eq!(lan.iter().map(|(n, ip)| format!("{n}={ip}")).collect::<Vec<_>>(), ["Ethernet 2=192.168.1.20", "Wi-Fi=10.0.0.7", "Pangolin=100.64.0.2", "tailscale0=100.127.0.9"]);
    assert_eq!(phone_hosts(&lan, "WORKSTATION"), ["192.168.1.20", "10.0.0.7", "100.64.0.2", "100.127.0.9", "WORKSTATION.local", "WORKSTATION"]);
    // no LAN: the names alone; a name mDNS cannot carry is cleaned for .local and left out bare
    assert_eq!(phone_hosts(&[], "my pc"), ["mypc.local"]);
    assert_eq!(phone_hosts(&[], ""), ["localhost"]);
}

/// The status and the QR code carry the same addresses in the same order, `h` first; the owner's own host wins alone.
#[test]
fn the_phone_qr_code_carries_every_address_and_the_owners_host_alone_when_given() {
    let dir = tempfile::tempdir().unwrap();
    let a = computer(dir.path(), "A");
    let v = a.rt.phone_pair_start(&a.ctx, None).unwrap();
    let port = v["port"].as_u64().unwrap();
    let hosts: Vec<String> = v["hosts"].as_array().unwrap().iter().map(|h| h.as_str().unwrap().to_string()).collect();
    assert!(hosts.len() >= 2 && hosts.iter().all(|h| h.ends_with(&format!(":{port}"))), "{hosts:?}");
    assert_eq!(v["host_hint"], json!(hosts[0]));
    assert_eq!(hosts.last().unwrap(), &format!("{}:{port}", crate::util::hostname()), "the bare name comes last");
    let (read, code, _) = companion_proto::pairing::parse_qr(v["qr"].as_str().unwrap()).unwrap();
    assert_eq!((read, code.as_str()), (hosts, v["code"].as_str().unwrap()));
    let v = a.rt.phone_pair_start(&a.ctx, Some("pc.tailnet.example")).unwrap();
    assert_eq!(v["hosts"], json!([format!("pc.tailnet.example:{}", v["port"])]));
    assert!(!v["qr"].as_str().unwrap().contains("&a="), "{}", v["qr"]);
}

fn acct(name: &str) -> crate::registry::Profile {
    crate::registry::Profile { name: name.into(), label: None, harness: "claude".into(), kind: crate::registry::Kind::Subscription, email: None, main: false, base_url: None,
        model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 }
}

#[test]
fn a_shared_account_reaches_a_paired_computer_offered_and_comes_only_when_brought() {
    use crate::sync::accounts;
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let mut reg = a.ctx.registry().unwrap();
    for n in ["acct-shared", "acct-mine"] { reg.add_profile(acct(n)).unwrap(); }
    a.ctx.save_registry(&reg).unwrap();
    accounts::choose(&a.ctx, &["acct-shared".into()]).unwrap();
    b.rt.tick(&b.ctx);
    let o = accounts::offered(&b.ctx).unwrap();
    let names: Vec<&str> = o["accounts"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["acct-shared"], "the account A keeps to itself is not offered: {o}");
    assert_eq!((o["accounts"][0]["from"]["name"].as_str(), o["accounts"][0]["state"].as_str()), (Some("A"), Some("new")), "{o}");
    assert!(b.ctx.registry().unwrap().profile("acct-shared").is_none(), "nothing is created on arrival");
    let r = accounts::bring(&b.ctx, &["acct-shared".into()], &Default::default(), &[], &Default::default()).unwrap();
    assert_eq!(r["brought"], json!(["acct-shared"]), "{r}");
    let made = |c: &Ctx| c.registry().unwrap().profile("acct-shared").unwrap().created_at;
    assert_eq!(made(&b.ctx), made(&a.ctx), "the same account on both: its keys find it");
    assert_eq!(accounts::offered(&b.ctx).unwrap()["accounts"], json!([]));
    // changed on A: offered to B as defined otherwise, and brought as an update
    let mut reg = a.ctx.registry().unwrap();
    reg.profiles.iter_mut().find(|p| p.name == "acct-shared").unwrap().model = Some("claude-opus-5-5".into());
    a.ctx.save_registry(&reg).unwrap();
    b.rt.tick(&b.ctx);
    let o = accounts::offered(&b.ctx).unwrap();
    assert_eq!((o["accounts"][0]["state"].as_str(), &o["accounts"][0]["differs"]), (Some("differs"), &json!(["model"])), "{o}");
    // dismissed, it is not counted until it changes again
    accounts::dismiss(&b.ctx, &["acct-shared".into()]).unwrap();
    assert_eq!(accounts::summary(&b.ctx).unwrap()["offered"], 0);
    assert_eq!(accounts::bring(&b.ctx, &["acct-shared".into()], &Default::default(), &[], &Default::default()).unwrap()["updated"], json!(["acct-shared"]));
    assert_eq!(b.ctx.registry().unwrap().profile("acct-shared").unwrap().model.as_deref(), Some("claude-opus-5-5"));
}

/// The key of an account stays here, so a new address for it is shown and comes only when the owner agreed to it; and
/// an offered MCP server says what it runs.
#[test]
fn a_new_address_for_an_account_here_is_shown_and_comes_only_when_agreed_to() {
    use crate::sync::accounts;
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let mut p = acct("acct-key");
    (p.kind, p.base_url, p.created_at) = (crate::registry::Kind::ApiKey, Some("https://api.example.com".into()), 5);
    for c in [&a, &b] {
        let mut reg = c.ctx.registry().unwrap();
        reg.add_profile(p.clone()).unwrap();
        c.ctx.save_registry(&reg).unwrap();
    }
    let mut reg = a.ctx.registry().unwrap();
    reg.profiles.iter_mut().find(|q| q.name == "acct-key").unwrap().base_url = Some("https://other.example.net".into());
    reg.replace_mcp(serde_json::from_value(json!({"name": "files", "transport": "stdio", "command": "npx", "args": ["-y", "server-fs"]})).unwrap());
    reg.library_shared.insert("mcp:files".into());
    a.ctx.save_registry(&reg).unwrap();
    accounts::choose(&a.ctx, &["acct-key".into()]).unwrap();
    b.rt.tick(&b.ctx);
    let o = accounts::offered(&b.ctx).unwrap();
    let x = &o["accounts"][0];
    assert_eq!((&x["differs"], x["base_url"].as_str(), x["base_url_here"].as_str()), (&json!(["base_url"]), Some("https://other.example.net"), Some("https://api.example.com")), "{o}");
    assert_eq!((o["mcp"][0]["command"].as_str(), &o["mcp"][0]["args"]), (Some("npx"), &json!(["-y", "server-fs"])), "{o}");
    let bring = |agreed: &str| {
        let r = accounts::bring(&b.ctx, &["acct-key".into()], &Default::default(), &[], &[("acct-key".to_string(), agreed.to_string())].into()).unwrap();
        (r, b.ctx.registry().unwrap().profile("acct-key").unwrap().base_url.clone().unwrap())
    };
    let (r, url) = bring("https://api.example.com");
    assert_eq!((r["skipped"][0]["why"].as_str(), r["updated"].clone(), url.as_str()), (Some("new_address"), json!([]), "https://api.example.com"), "{r}");
    let (r, url) = bring("https://other.example.net");
    assert_eq!((r["updated"].clone(), url.as_str()), (json!(["acct-key"]), "https://other.example.net"), "{r}");
}

/// The ticks of the offer are for what it showed: an item that changed after that is not brought until it is shown again.
#[test]
fn a_library_item_that_changed_after_it_was_shown_is_not_brought() {
    use crate::sync::accounts;
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let share = |arg: &str| {
        let mut reg = a.ctx.registry().unwrap();
        reg.replace_mcp(serde_json::from_value(json!({"name": "files", "transport": "stdio", "command": "npx", "args": [arg]})).unwrap());
        reg.library_shared.insert("mcp:files".into());
        a.ctx.save_registry(&reg).unwrap();
        b.rt.tick(&b.ctx);
        accounts::offered(&b.ctx).unwrap()["mcp"][0]["fingerprint"].as_str().unwrap().to_string()
    };
    let shown = share("server-fs");
    let now = share("another-server");
    let bring = |print: &str| {
        let r = accounts::bring(&b.ctx, &[], &Default::default(), &[("mcp", vec!["files".into()])], &[("mcp:files".to_string(), print.to_string())].into()).unwrap();
        (r, b.ctx.registry().unwrap().mcp.iter().find(|m| m.name == "files").map(|m| m.args.clone()))
    };
    let (r, here) = bring(&shown);
    assert_eq!((r["skipped"][0]["why"].as_str(), here), (Some("changed"), None), "{r}");
    let (r, here) = bring(&now);
    assert_eq!((&r["library"]["mcp"], here), (&json!(["files"]), Some(vec!["another-server".to_string()])), "{r}");
}

/// Claude Code session `s-9` of account `claude-main` on `b`; its address as another computer names it.
fn session_on(b: &Computer, dir: &std::path::Path) -> &'static str {
    let mut p = acct("claude-main");
    p.main = true;
    let mut reg = b.ctx.registry().unwrap();
    reg.add_profile(p).unwrap();
    b.ctx.save_registry(&reg).unwrap();
    let cwd = dir.join("app");
    let f = b.ctx.home.join(".claude").join("projects").join(crate::harness::claude::project_dir_name(&cwd)).join("s-9.jsonl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("{}\n", json!({"type": "user", "sessionId": "s-9", "cwd": cwd, "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": "build it"}}))).unwrap();
    "b/claude/claude-main/s-9"
}

/// `b` takes messages from your other computers from now on (its listener reads the switch at each request).
fn takes_messages(b: &Computer) {
    let mut s = Ctx::open_at(&b.ctx.data, &b.ctx.home).unwrap();
    s.settings.messages_from_computers = true;
    s.save_settings().unwrap();
}

/// What `c`'s listener was asked about messages since the last look, and how many connections it took.
fn asked(c: &Computer) -> (Vec<&'static str>, usize) {
    let mut h = super::listener::HITS.lock().unwrap_or_else(|e| e.into_inner());
    let mine: Vec<&'static str> = h.iter().filter(|(d, _)| *d == c.ctx.data).map(|(_, w)| *w).collect();
    h.retain(|(d, _)| *d != c.ctx.data);
    (mine.iter().copied().filter(|w| *w != "connection").collect(), mine.iter().filter(|w| **w == "connection").count())
}

/// A message for a session on B goes over the direct connection only once B takes messages from your other
/// computers; until then A keeps it queued and offers it again at each tick, by the same id, so B keeps it once.
#[test]
fn a_message_reaches_bs_session_only_once_b_takes_them_and_its_receipt_comes_back() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let to = crate::mail::resolve(&a.ctx, session_on(&b, t.path())).unwrap();
    assert_eq!(to.device, b.ctx.settings.device_id, "the computer by its name, in any case");
    let m = crate::mail::send(&a.ctx, &to, "stop and commit", &crate::mail::Sender::you()).unwrap();
    assert_eq!(m.state, "queued");
    assert!(m.note.contains("does not take messages from your other computers"), "{}", m.note);
    // B turns it on: the next tick on A offers it again
    takes_messages(&b);
    pull_all(&a.ctx);
    let on_b = crate::mail::get(&b.ctx, &m.id).unwrap().expect("kept on B");
    assert_eq!((on_b.to.as_str(), on_b.origin.as_str(), on_b.from_label.as_str()), ("claude/claude-main/s-9", a.ctx.settings.device_id.as_str(), "you, through Harness Manager on A"));
    let sent = crate::mail::get(&a.ctx, &m.id).unwrap().unwrap();
    assert_eq!((sent.state.as_str(), sent.route.as_str()), ("queued", "B: hook"), "B holds it for the session's hook");
    // the session takes it on B; A's next tick brings the receipt back, and B still holds one copy
    let c = rusqlite::Connection::open(b.ctx.data.join("hm.db")).unwrap();
    assert_eq!(crate::mail::take(&c, "claude/claude-main/s-9", "hook").unwrap().len(), 1);
    pull_all(&a.ctx);
    assert_eq!(crate::mail::get(&a.ctx, &m.id).unwrap().unwrap().state, "delivered");
    crate::mail::ack(&b.ctx, "claude/claude-main/s-9", &m.id).unwrap();
    pull_all(&a.ctx);
    assert_eq!(crate::mail::get(&a.ctx, &m.id).unwrap().unwrap().state, "acked");
    assert_eq!(count(&b.ctx, "select count(*) from mail"), 1);
}

/// The receipts ride on the pull: a tick asks B once for every message open there, on the connection the pull made,
/// and asks nothing while none is open. Before, each open message was asked about on a connection of its own.
#[test]
fn a_tick_asks_for_every_open_receipt_in_one_request_on_the_pulls_connection() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    pair(&a, &b);
    let to = crate::mail::resolve(&a.ctx, session_on(&b, t.path())).unwrap();
    takes_messages(&b);
    asked(&b);
    a.rt.tick(&a.ctx);
    let (about, quiet) = asked(&b);
    assert!(about.is_empty() && quiet > 0, "nothing open, nothing asked: {about:?}, {quiet} connections");
    let ids: Vec<String> = (0..3).map(|i| crate::mail::send(&a.ctx, &to, &format!("message {i}"), &crate::mail::Sender::you()).unwrap().id).collect();
    assert_eq!(asked(&b).0, ["offer"; 3], "each offered at once when it was sent");
    let state = |id: &String| { let m = crate::mail::get(&a.ctx, id).unwrap().unwrap(); (m.state, m.route) };
    // B's session takes the three and acknowledges the first: one request brings all of it back
    let c = rusqlite::Connection::open(b.ctx.data.join("hm.db")).unwrap();
    assert_eq!(crate::mail::take(&c, "claude/claude-main/s-9", "wake").unwrap().len(), 3);
    crate::mail::ack(&b.ctx, "claude/claude-main/s-9", &ids[0]).unwrap();
    a.rt.tick(&a.ctx);
    assert_eq!(asked(&b), (vec!["receipts"], quiet), "one request, and no connection beside the pull's");
    assert_eq!(ids.iter().map(state).collect::<Vec<_>>(), [("acked", "B: wake"), ("delivered", "B: wake"), ("delivered", "B: wake")].map(|(s, r)| (s.to_string(), r.to_string())));
    // the two still open are asked about until they are acknowledged; then nothing is asked
    for id in &ids[1..] { crate::mail::ack(&b.ctx, "claude/claude-main/s-9", id).unwrap(); }
    a.rt.tick(&a.ctx);
    assert_eq!(asked(&b).0, ["receipts"]);
    assert!(ids.iter().all(|id| state(id).0 == "acked"));
    a.rt.tick(&a.ctx);
    assert!(asked(&b).0.is_empty());
    // a computer of 1.23.1 still asks this one for a receipt by the message's id
    let b_cert: String = a.ctx.db.with(|c| Ok(c.query_row("select cert_pem from peers where device_id=?", [&b.ctx.settings.device_id], |r| r.get(0))?)).unwrap();
    let old = Client::connect(&identity::load(&a.ctx).unwrap(), &b_cert, "127.0.0.1", port(&b)).unwrap();
    assert_eq!(old.json(&format!("/v1/mail/{}", ids[0])).unwrap().unwrap()["state"], "acked");
    assert_eq!(old.mail_receipts(&[ids[1].as_str(), "unknown"]).unwrap().unwrap(), json!({ids[1].clone(): {"state": "acked", "route": "wake", "note": ""}}));
}

/// B is of version 1.23.1, which has no route for all the receipts at once: A asks it as that version does, a
/// message at a time, still on the pull's connection, and the messages go through as before.
#[test]
fn a_computer_of_the_version_before_is_asked_for_each_receipt_on_the_pulls_connection() {
    let t = tempfile::tempdir().unwrap();
    let a = computer(t.path(), "A");
    super::listener::BEFORE_RECEIPTS.with(|old| old.set(true));
    let b = computer(t.path(), "B");
    super::listener::BEFORE_RECEIPTS.with(|old| old.set(false));
    pair(&a, &b);
    let to = crate::mail::resolve(&a.ctx, session_on(&b, t.path())).unwrap();
    asked(&b);
    a.rt.tick(&a.ctx);
    let quiet = asked(&b).1;
    // sent while B takes none: offered again at each tick, as before
    let ids: Vec<String> = (0..2).map(|i| crate::mail::send(&a.ctx, &to, &format!("message {i}"), &crate::mail::Sender::you()).unwrap().id).collect();
    takes_messages(&b);
    asked(&b);
    a.rt.tick(&a.ctx);
    assert_eq!(asked(&b), (vec!["offer"; 2], quiet), "the one request is refused by the route table, then each is offered, on the pull's connection");
    let state = |id: &String| { let m = crate::mail::get(&a.ctx, id).unwrap().unwrap(); (m.state, m.route) };
    assert!(ids.iter().all(|id| state(id) == ("queued".to_string(), "B: hook".to_string())));
    assert_eq!(count(&b.ctx, "select count(*) from mail"), 2);
    let c = rusqlite::Connection::open(b.ctx.data.join("hm.db")).unwrap();
    assert_eq!(crate::mail::take(&c, "claude/claude-main/s-9", "hook").unwrap().len(), 2);
    a.rt.tick(&a.ctx);
    assert!(ids.iter().all(|id| state(id).0 == "delivered"), "offered again, B answers where each stands");
    asked(&b);
    crate::mail::ack(&b.ctx, "claude/claude-main/s-9", &ids[0]).unwrap();
    a.rt.tick(&a.ctx);
    assert_eq!(asked(&b), (vec!["receipt"; 2], quiet));
    assert_eq!((state(&ids[0]).0.as_str(), state(&ids[1]).0.as_str()), ("acked", "delivered"));
    assert_eq!(count(&b.ctx, "select count(*) from mail"), 2, "kept once each");
}
