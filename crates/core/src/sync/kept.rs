//! What this computer keeps of other computers' sessions, sealed on its disk: their transcripts (`<data>/transcripts`,
//! `<data>/transcripts-direct`) and the journal chunks it holds for relay (`<data>/journal-cache`). The key is made
//! here, stays in this computer's credential store and goes nowhere: every copy can be fetched again, so one that no
//! longer opens is a copy that is not there. The files are those of `sync::sealed`, bound to their place in the data folder.
//! This computer's own sessions stay readable, as the tools themselves keep them.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::sealed::{self, Opened};
use crate::util::{walk_files, write_atomic, NamedLock};
use crate::{secrets, Ctx};

/// Where a copy is opened for a tool that takes a file; what a crash leaves there goes with the hourly sweep.
pub(crate) const OPEN: &str = "transcripts-open";

/// The folders in `<data>/transcripts` that hold this computer's own sessions, not another computer's.
const OWN: [&str; 4] = ["accounts", "handoff", "restored", "from-backup"];

fn target(device_id: &str) -> String { format!("{}:copies-key:{device_id}", secrets::prefix()) }

/// The key as the credential store has it. An error when the store cannot say: a new one would close every copy.
fn stored(ctx: &Ctx) -> Result<Option<[u8; 32]>> {
    let found = secrets::lookup(&target(&ctx.settings.device_id)).context("the key of the copies from other computers cannot be read just now")?;
    Ok(found.and_then(|(_, b)| hex::decode(b).ok()).and_then(|b| b.try_into().ok()))
}

/// The same, made at first use.
fn key(ctx: &Ctx) -> Result<[u8; 32]> {
    if let Some(k) = stored(ctx)? { return Ok(k); }
    let one = NamedLock::take(&format!("copies-key-{}", ctx.settings.device_id));
    if !one.held() { bail!("another Harness Manager process is making the key of the copies from other computers"); }
    if let Some(k) = stored(ctx)? { return Ok(k); }
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|e| anyhow::anyhow!("random bytes: {e}"))?;
    secrets::write(&target(&ctx.settings.device_id), "hrm", hex::encode(k).as_bytes()).context("the key of the copies from other computers could not be saved")?;
    Ok(k)
}

/// The place a file is sealed for: its path in the data folder.
fn name(ctx: &Ctx, path: &Path) -> Result<String> {
    Ok(path.strip_prefix(&ctx.data).context("not in the data folder")?.to_string_lossy().replace('\\', "/"))
}

pub(crate) fn seal(ctx: &Ctx, path: &Path, plain: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(plain.len() + 512);
    sealed::seal_to(&key(ctx)?, &name(ctx, path)?, &mut &plain[..], &mut out)?;
    Ok(out)
}

/// Keep `plain` at `path`, sealed. False, with the reason in the log, when it could not be: it is then not kept at
/// all, never readable, and is fetched again the next time.
pub(crate) fn put(ctx: &Ctx, path: &Path, plain: &[u8]) -> bool {
    seal(ctx, path, plain).and_then(|b| write_atomic(path, &b)).map_err(|e| crate::log::warn(&format!("transcripts: a copy from another computer is not kept: {e:#}"))).is_ok()
}

/// The bytes kept at `path`, opened; one from before they were sealed as it is.
pub(crate) fn get(ctx: &Ctx, path: &Path) -> Result<Vec<u8>> {
    let raw = std::fs::read(path)?;
    if !sealed::is_sealed(&raw) { return Ok(raw); }
    let k = stored(ctx)?.context("the key of the copies from other computers is gone")?;
    let mut out = Vec::with_capacity(raw.len());
    sealed::open_to(&[k], Some(&name(ctx, path)?), &mut &raw[..], &mut out)?;
    Ok(out)
}

/// A readable copy for a tool that takes a file, for as long as the answer lives.
pub(crate) fn open_copy(ctx: &Ctx, path: &Path, plain: &[u8]) -> Result<Opened> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("jsonl");
    let to = Opened(ctx.data.join(OPEN).join(format!("{}.{ext}", crate::util::uuid4())));
    write_atomic(&to.0, plain)?;
    Ok(to)
}

/// What an earlier version kept readable is sealed in place. A computer's chunks that no longer open leave with
/// their list, or whoever asks here would wait for them for good.
pub fn seal_old(ctx: &Ctx) -> Result<()> {
    let dirs = |d: &str| -> Vec<PathBuf> { std::fs::read_dir(ctx.data.join(d)).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect() };
    let is = |p: &Path, names: &[&str]| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| names.contains(&n));
    let files = |d: &Path| { let mut v = vec![]; walk_files(d, &|p| matches!(p.extension().and_then(|x| x.to_str()), Some("json" | "jsonl")), &mut v); v };
    let chunks: Vec<PathBuf> = dirs("journal-cache").into_iter().filter(|d| !is(d, &[&ctx.settings.device_id])).collect();
    let copies = dirs("transcripts").into_iter().filter(|d| !is(d, &OWN)).chain(dirs("transcripts-direct"));
    let (mut done, mut left) = (0, 0);
    for p in copies.chain(chunks.iter().map(|d| d.join("journal"))).flat_map(|d| files(&d)).filter(|p| !sealed::sealed_file(p)) {
        match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| write_atomic(&p, &seal(ctx, &p, &b)?)) {
            Ok(()) => done += 1,
            Err(e) => { left += 1; crate::log::warn(&format!("copies from other computers: {} is still readable: {e:#}", p.display())); }
        }
    }
    if done > 0 || left > 0 { crate::log::info(&format!("copies from other computers: {done} encrypted, {left} still to do")); }
    // only when the store answers: one that is locked now opens them later
    let Ok(key) = stored(ctx) else { return Ok(()) };
    for d in chunks {
        if !files(&d.join("journal")).iter().any(|p| sealed::sealed_file(p) && !key.is_some_and(|k| sealed::opens_with(&k, p).unwrap_or(true))) { continue; }
        crate::log::warn(&format!("copies from other computers: the chunks in {} do not open any more; they are taken again as they come", d.display()));
        let _ = std::fs::remove_file(d.join("manifest.json"));
        let _ = std::fs::remove_dir_all(d.join("journal"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::peer::store;
    use serde_json::json;

    const MARK: &[u8] = b"{\"text\":\"MARKER-readable-session\"}\n";

    fn computer() -> (tempfile::TempDir, Ctx) {
        let t = tempfile::tempdir().unwrap();
        let ctx = Ctx::open_at(&t.path().join("data"), &t.path().join("home")).unwrap();
        (t, ctx)
    }

    /// The files under the data folder that hold the marker in the clear.
    fn readable(ctx: &Ctx) -> Vec<PathBuf> {
        let mut v = vec![];
        walk_files(&ctx.data, &|_| true, &mut v);
        v.retain(|p| std::fs::read(p).is_ok_and(|b| b.windows(6).any(|w| w == b"MARKER")));
        v
    }

    fn chunk(ctx: &Ctx, origin: &str, file: &str) -> Result<()> { store::put_chunk(ctx, origin, "i", &json!({"file": file, "from": 1, "to": 1, "bytes": MARK.len()}), MARK) }

    #[test]
    fn what_other_computers_sent_is_sealed_and_this_computers_own_journal_is_not() {
        let (_t, ctx) = computer();
        chunk(&ctx, "peer-1", "a.jsonl").unwrap();
        let copy = ctx.data.join("transcripts").join("peer-1").join("claude").join("work").join("s1.jsonl");
        assert!(put(&ctx, &copy, MARK));
        assert_eq!(readable(&ctx), Vec::<PathBuf>::new());
        assert_eq!(store::chunk(&ctx, "peer-1", "a.jsonl").unwrap(), MARK);
        assert_eq!(get(&ctx, &copy).unwrap(), MARK);
        // sealed for its place: moved to another session's name it does not open
        let moved = copy.with_file_name("s2.jsonl");
        std::fs::copy(&copy, &moved).unwrap();
        assert!(get(&ctx, &moved).is_err());
        // opened for a tool, and gone after it
        let opened = open_copy(&ctx, &copy, MARK).unwrap();
        let at = opened.0.clone();
        assert_eq!(std::fs::read(&at).unwrap(), MARK);
        drop(opened);
        assert!(!at.exists());
        let me = ctx.settings.device_id.clone();
        chunk(&ctx, &me, "b.jsonl").unwrap();
        assert_eq!(std::fs::read(store::dir(&ctx, &me).join("journal").join("b.jsonl")).unwrap(), MARK);
    }

    #[test]
    fn what_an_earlier_version_kept_readable_is_sealed_in_place_and_reads_the_same() {
        let (_t, ctx) = computer();
        let me = ctx.settings.device_id.clone();
        let theirs = [ctx.data.join("transcripts/peer-1/claude/work/s1.jsonl"), ctx.data.join("transcripts-direct/peer-1/opencode/work/s2.json"), store::dir(&ctx, "peer-1").join("journal").join("a.jsonl")];
        let own = [ctx.data.join("transcripts/accounts/claude/work/s1.jsonl"), store::dir(&ctx, &me).join("journal").join("b.jsonl")];
        for p in theirs.iter().chain(&own) { write_atomic(p, MARK).unwrap(); }
        seal_old(&ctx).unwrap();
        let mut left = readable(&ctx);
        left.sort();
        let mut want = own.to_vec();
        want.sort();
        assert_eq!(left, want, "only this computer's own stay readable");
        for p in &theirs { assert_eq!(get(&ctx, p).unwrap(), MARK); }
        let before = std::fs::read(&theirs[0]).unwrap();
        seal_old(&ctx).unwrap();
        assert_eq!(std::fs::read(&theirs[0]).unwrap(), before, "a second pass changes nothing");
    }

    #[test]
    fn chunks_whose_key_is_gone_leave_with_their_list_and_new_ones_are_kept() {
        let (_t, ctx) = computer();
        chunk(&ctx, "peer-1", "a.jsonl").unwrap();
        secrets::delete(&target(&ctx.settings.device_id)).unwrap();
        assert!(store::chunk(&ctx, "peer-1", "a.jsonl").is_err());
        seal_old(&ctx).unwrap();
        assert!(store::manifest(&ctx, "peer-1").is_none());
        chunk(&ctx, "peer-1", "c.jsonl").unwrap();
        assert_eq!(store::chunk(&ctx, "peer-1", "c.jsonl").unwrap(), MARK);
    }
}
