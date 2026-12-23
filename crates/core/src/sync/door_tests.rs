//! Computers in temp folders adding each other through the real hub (`hrm_hub::serve`), in this process.

use std::path::Path;

use super::*;
use crate::sync::hub::{has_ring, join, keys_of, ring_key, ring_seeds, ring_show, start_over, status};
use crate::journal;

const ADMIN: &str = "a-setup-key-of-more-than-thirty-two-characters";

struct Computer { ctx: Ctx }

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = crate::secrets::delete(&crate::sync::peer::identity::target(&self.ctx.settings.device_id));
        let _ = crate::secrets::delete(&vault::key_target(&self.ctx.settings.device_id));
        for t in keys_of(&self.ctx) { let _ = crate::secrets::delete(&t); }
    }
}

fn computer(dir: &Path, name: &str) -> Computer {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-core-{}", std::process::id()));
    let mut ctx = Ctx::open_at(&dir.join(name), &dir.join(format!("home-{name}"))).unwrap();
    ctx.settings.device_name = name.into();
    ctx.save_settings().unwrap();
    Computer { ctx: Ctx::open_at(&dir.join(name), &dir.join(format!("home-{name}"))).unwrap() }
}

fn serve(rt: &tokio::runtime::Runtime, dir: &Path) -> String {
    let cfg = hrm_hub::Config { data_dir: dir.join("hub"), admin_token: ADMIN.into(), bind: "127.0.0.1:0".parse().unwrap(), max_blob_mb: 4, retain_mb: 64 };
    format!("http://{}", rt.block_on(hrm_hub::serve(cfg)).unwrap().0)
}

fn runtime() -> tokio::runtime::Runtime { tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap() }

fn wait(g: &mut Guest, ctx: &Ctx) -> Value { match g.step(ctx).unwrap() { Step::Waiting(v) => v, Step::Joined(_) => panic!("joined before the approval") } }

fn why(g: &mut Guest, ctx: &Ctx) -> String { g.step(ctx).err().expect("it ended").to_string() }

/// The new computer `g` up to the owner's decision at `host`; both show the same words.
fn asked(host: &mut Host, on: &Ctx, g: &mut Guest, ctx: &Ctx) {
    assert_eq!(wait(g, ctx)["words"], Value::Null);
    assert_eq!(host.step(on).unwrap()["state"], "waiting", "answered, nothing to approve yet");
    let words = wait(g, ctx)["words"].clone();
    let v = host.step(on).unwrap();
    assert_eq!((v["state"].as_str(), v["computer"]["name"].as_str(), &v["words"]), (Some("confirm"), Some(ctx.settings.device_name.as_str()), &words));
    assert!(words[2].is_string());
}

fn approved(on: &Ctx, new: &mut Computer, url: &str) {
    let mut host = Host::start(on).unwrap();
    let mut g = Guest::start(&new.ctx, url, &host.code).unwrap();
    asked(&mut host, on, &mut g, &new.ctx);
    assert_eq!(host.approve(on).unwrap()["state"], "approved");
    let Step::Joined(fresh) = g.step(&new.ctx).unwrap() else { panic!("approved, and still waiting") };
    new.ctx = *fresh;
}

#[test]
fn an_approved_computer_reads_the_hub_at_once_and_a_rejected_one_gets_nothing() {
    let rt = runtime();
    let t = tempfile::tempdir().unwrap();
    let url = serve(&rt, t.path());
    let (mut a, mut b, c) = (computer(t.path(), "A"), computer(t.path(), "B"), computer(t.path(), "C"));
    assert!(Guest::start(&b.ctx, &url, "123456").err().unwrap().to_string().contains("no computer is showing a code"));
    a.ctx = join(&a.ctx, &url, ADMIN).unwrap();
    // B had a key of its own: A's takes its place, and its own stays for what it sealed
    crate::sync::hub::ring_make(&b.ctx).unwrap();
    let own = ring_seeds(&b.ctx)[0].clone();
    approved(&a.ctx, &mut b, &url);
    assert_eq!(ring_key(&b.ctx).unwrap(), ring_key(&a.ctx).unwrap());
    assert!(ring_seeds(&b.ctx).contains(&own));
    // the vault key came too, and key sync stays off until B's owner turns it on, with nothing to type or keep
    assert_eq!(vault::status(&b.ctx)["kid"], vault::status(&a.ctx)["kid"]);
    assert!(vault::has_key(&b.ctx) && !b.ctx.settings.sync_keys && !a.ctx.settings.sync_keys);
    let (on, shown) = vault::turn_on(&b.ctx, None).unwrap();
    assert!(on.settings.sync_keys && shown.is_none());
    b.ctx = vault::turn_off(&on).unwrap();
    for x in [&a.ctx, &b.ctx, &a.ctx] { let st = journal::round(x).unwrap(); assert_eq!(st["error"], Value::Null, "{st}"); }
    assert_eq!((status(&a.ctx)["devices"].as_i64(), status(&b.ctx)["devices"].as_i64()), (Some(2), Some(2)));
    // C is rejected, by B: any computer on the hub can invite
    let mut host = Host::start(&b.ctx).unwrap();
    let mut g = Guest::start(&c.ctx, &url, &host.code).unwrap();
    asked(&mut host, &b.ctx, &mut g, &c.ctx);
    assert_eq!(host.refuse(&b.ctx).unwrap()["state"], "refused");
    assert!(host.approve(&b.ctx).is_err(), "decided once");
    assert!(why(&mut g, &c.ctx).contains("rejected"));
    assert!(!has_ring(&c.ctx) && status(&c.ctx)["joined"] == false);
    // C stops waiting: the owner is told, and approving is too late
    let mut host = Host::start(&b.ctx).unwrap();
    let mut g = Guest::start(&c.ctx, &url, &host.code).unwrap();
    asked(&mut host, &b.ctx, &mut g, &c.ctx);
    g.cancel();
    assert!(host.approve(&b.ctx).unwrap_err().to_string().contains("stopped waiting"));
    assert_eq!(host.step(&b.ctx).unwrap()["state"], "failed");
    // a newer code on another computer ends the one before
    let mut old = Host::start(&a.ctx).unwrap();
    let _new = Host::start(&b.ctx).unwrap();
    assert_eq!(old.step(&a.ctx).unwrap()["state"], "failed");
}

#[test]
fn an_invitation_outlives_a_request_that_got_no_answer() {
    let rt = runtime();
    let t = tempfile::tempdir().unwrap();
    let mut a = computer(t.path(), "A");
    a.ctx = join(&a.ctx, &serve(&rt, t.path()), ADMIN).unwrap();
    let mut host = Host::start(&a.ctx).unwrap();
    // the hub goes away for a moment
    rt.shutdown_timeout(std::time::Duration::from_secs(5));
    let v = host.step(&a.ctx).unwrap();
    assert_eq!((v["state"].as_str(), &v["error"]), (Some("waiting"), &Value::Null));
}

#[test]
fn three_wrong_codes_end_the_invitation() {
    let rt = runtime();
    let t = tempfile::tempdir().unwrap();
    let url = serve(&rt, t.path());
    let (mut a, b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    a.ctx = join(&a.ctx, &url, ADMIN).unwrap();
    let mut host = Host::start(&a.ctx).unwrap();
    let wrong = format!("{:06}", (host.code.parse::<u32>().unwrap() + 1) % 1_000_000);
    for i in 1..=3 {
        let mut g = Guest::start(&b.ctx, &url, &wrong).unwrap();
        host.step(&a.ctx).unwrap();
        wait(&mut g, &b.ctx);
        let v = host.step(&a.ctx).unwrap();
        assert_eq!(v["state"], if i < 3 { "waiting" } else { "failed" });
        assert_eq!(v["computer"], Value::Null, "a wrong code is never asked about");
        assert!(why(&mut g, &b.ctx).contains("wrong"));
    }
    assert!(Guest::start(&b.ctx, &url, &host.code).is_err(), "even the right code is over");
    assert!(!has_ring(&b.ctx));
}

/// Started over: a new recovery key, the others say they must join again, and what they hold goes up again, the
/// transcripts too, which are otherwise sent once.
#[test]
fn starting_over_makes_a_new_key_and_every_computer_joins_and_sends_again() {
    let rt = runtime();
    let t = tempfile::tempdir().unwrap();
    let url = serve(&rt, t.path());
    let (mut a, mut b) = (computer(t.path(), "A"), computer(t.path(), "B"));
    a.ctx = join(&a.ctx, &url, ADMIN).unwrap();
    approved(&a.ctx, &mut b, &url);
    b.ctx.db.tag_set("project", "github.com/o/r", &["mine".into()]).unwrap();
    for x in [&b.ctx, &a.ctx] { journal::round(x).unwrap(); }
    b.ctx.db.with(|c| { crate::transcripts::tables(c)?; c.execute("insert into transcripts_out(key, file, mtime, bytes, sha256, skipped, at) values('k', 'f', 1, 1, '', null, 1)", [])?; Ok(()) }).unwrap();
    let before = ring_show(&a.ctx).unwrap();
    assert!(start_over(&a.ctx, "wrong").err().unwrap().to_string().contains("setup key"));
    assert_eq!(journal::round(&b.ctx).unwrap()["error"], Value::Null, "a wrong key changed nothing");
    a.ctx = start_over(&a.ctx, ADMIN).unwrap();
    assert_eq!((status(&a.ctx)["joined"].as_bool(), status(&a.ctx)["ring_shown"].as_bool()), (Some(true), Some(false)));
    assert_ne!(ring_show(&a.ctx).unwrap(), before);
    assert_eq!(ring_seeds(&a.ctx).len(), 2, "the old key stays for what it sealed");
    let st = journal::round(&b.ctx).unwrap();
    assert_eq!((st["hub"]["joined"].as_bool(), st["hub"]["rejoin"].as_bool()), (Some(false), Some(true)), "{st}");
    assert!(st["hub"]["rejoin_text"].as_str().unwrap().contains("no longer knows"));
    approved(&a.ctx, &mut b, &url);
    assert_eq!(b.ctx.db.with(|c| Ok(c.query_row("select count(*) from transcripts_out", [], |r| r.get::<_, i64>(0))?)).unwrap(), 0);
    let st = journal::round(&b.ctx).unwrap();
    assert_eq!((st["error"].clone(), st["hub"]["rejoin"].as_bool()), (Value::Null, Some(false)), "{st}");
    // a computer that never saw the first hub gets B's history from this one
    let mut c = computer(t.path(), "C");
    approved(&b.ctx, &mut c, &url);
    journal::round(&c.ctx).unwrap();
    assert_eq!(c.ctx.db.tags_of("project").unwrap()["github.com/o/r"], vec!["mine".to_string()]);
}
