//! A large log is imported a line at a time. Alone in its file: the allocator that counts is the whole process's.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use hrm_core::harness::{self, Harness};
use hrm_core::registry::{Kind, Profile};

struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        PEAK.fetch_max(NOW.fetch_add(l.size(), SeqCst) + l.size(), SeqCst);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), SeqCst);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

#[test]
fn a_large_rollout_is_never_held_whole() {
    std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-mem-{}", std::process::id()));
    let t = tempfile::tempdir().unwrap();
    let ctx = hrm_core::Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
    let p = Profile { name: "cx".into(), label: None, harness: "codex".into(), kind: Kind::Subscription, email: None, main: true, base_url: None, model: None, route: None, daily_cap_usd: None, intro: None, remote_control: false, chrome: false, created_at: 0 };
    let dir = ctx.home.join(".codex").join("sessions").join("2026").join("11").join("01");
    std::fs::create_dir_all(&dir).unwrap();
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("rollout-2026-11-01T10-00-00-s1.jsonl")).unwrap());
    writeln!(f, r#"{{"type":"session_meta","timestamp":"2026-11-01T10:00:00.000Z","payload":{{"id":"s1","cwd":"C:/work"}}}}"#).unwrap();
    let output = "x".repeat(16 << 10);
    const MB: usize = 1 << 20;
    for _ in 0..(64 * MB / output.len()) { writeln!(f, r#"{{"type":"response_item","payload":{{"type":"message","text":"{output}"}}}}"#).unwrap(); }
    writeln!(f, r#"{{"type":"token_usage_record","timestamp":"2026-11-01T10:00:05.000Z","payload":{{"response_id":"r1","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#).unwrap();
    drop(f);
    let before = NOW.load(SeqCst);
    PEAK.store(before, SeqCst);
    assert_eq!(harness::codex::Codex.import_usage(&ctx, &p).unwrap(), 1);
    let peak = PEAK.load(SeqCst) - before;
    assert!(peak < 16 * MB, "64 MB of log took {} MB of memory", peak / MB);
}
