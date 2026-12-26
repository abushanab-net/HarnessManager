//! Shared parsing helpers: timestamps, incremental JSONL reading, one-line summaries.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::Result;
use serde_json::Value;

use crate::model::SessionMeta;
use crate::util::truncate;
use crate::Ctx;

/// Run `work` on every file using all cores, biggest files first, and hand each result to `store` (on this
/// thread, one at a time) as soon as it is ready. Reading and parsing are the slow part: gigabytes of logs on a
/// first run. Each file's rows and cursor travel together, so its rows are still written before its cursor.
pub fn each_file_parallel<T: Send>(files: &[std::path::PathBuf], work: impl Fn(&Path) -> T + Sync, store: impl FnMut(T) -> Result<()>) -> Result<()> {
    let sized: Vec<(std::path::PathBuf, i64, u64)> = files.iter().map(|f| (f.clone(), 0, std::fs::metadata(f).map(|m| m.len()).unwrap_or(0))).collect();
    each_file_parallel_sig(&sized, |f, _, _| work(f), store)
}

/// `each_file_parallel` for files whose size and time the walk already gave: no metadata call per file.
pub fn each_file_parallel_sig<T: Send>(files: &[(std::path::PathBuf, i64, u64)], work: impl Fn(&Path, i64, u64) -> T + Sync, mut store: impl FnMut(T) -> Result<()>) -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(files[i].2));
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16).min(files.len().max(1));
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::sync_channel::<T>(n * 2);
    std::thread::scope(|s| {
        for _ in 0..n {
            let (tx, next, work, order) = (tx.clone(), &next, &work, &order);
            s.spawn(move || loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(&i) = order.get(k) else { break };
                // a failed store dropped the receiver: stop instead of parsing the rest for nothing
                let (p, m, l) = &files[i];
                if tx.send(work(p, *m, *l)).is_err() { break; }
            });
        }
        drop(tx);
        let mut res = Ok(());
        for t in rx.iter() {
            if let Err(e) = store(t) { res = Err(e); break; }
        }
        drop(rx);
        res
    })
}

pub fn ts_ms(s: &str) -> i64 { chrono::DateTime::parse_from_rfc3339(s).map(|d| d.timestamp_millis()).unwrap_or(0) }

/// The `"timestamp":"..."` of a log line without parsing the whole line (tool results can be megabytes).
pub fn line_ts(line: &str) -> Option<i64> {
    let i = line.find("\"timestamp\":\"")? + 13;
    let end = line[i..].find('"')? + i;
    Some(ts_ms(&line[i..end])).filter(|t| *t > 0)
}

#[cfg(test)]
mod line_ts_tests {
    #[test]
    fn reads_the_timestamp_without_parsing() {
        assert_eq!(super::line_ts(r#"{"type":"user","timestamp":"2026-11-01T10:00:00.500Z","x":1}"#), Some(1793527200500));
        assert_eq!(super::line_ts(r#"{"type":"user"}"#), None);
    }
}

pub fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cur = v;
    for k in path {
        cur = cur.get(k)?;
    }
    cur.as_str()
}

pub fn i64_at(v: &Value, path: &[&str]) -> i64 {
    let mut cur = v;
    for k in path {
        match cur.get(k) {
            Some(x) => cur = x,
            None => return 0,
        }
    }
    cur.as_i64().unwrap_or(0)
}

/// Zstandard-compressed: Codex's `.zst` rollouts, DeepSeek Harness's `.zstd` session logs.
pub fn is_zst(path: &Path) -> bool { path.extension().map(|e| e == "zst" || e == "zstd").unwrap_or(false) }

/// Whole file as text; `.zst` files are decompressed (Codex stores rollouts that way).
pub fn read_text(path: &Path) -> Result<String> {
    let bytes = read_plain(path)?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// Whole file as its bytes, `.zst` decompressed: what a copy keeps, so a restore puts back exactly what was there.
pub fn read_plain(path: &Path) -> Result<Vec<u8>> {
    let raw = std::fs::read(path)?;
    Ok(if is_zst(path) { zstd::decode_all(&raw[..])? } else { raw })
}

/// The lines of a log as they are asked for, the file never held whole (`.zst` decompressed as it is read); text
/// that is not UTF-8 is taken as `read_text` takes it.
pub fn lines(path: &Path) -> Result<impl Iterator<Item = std::io::Result<String>>> {
    use std::io::BufRead;
    let f = std::fs::File::open(path)?;
    let r: Box<dyn Read> = if is_zst(path) { Box::new(zstd::Decoder::new(f)?) } else { Box::new(f) };
    Ok(std::io::BufReader::with_capacity(1 << 16, r).split(b'\n').map(|l| l.map(|b| String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))))
}

/// A log parser that takes its log a line at a time, so a log that grew is read on from where it was left.
pub trait LogParser: Clone + Send {
    /// One line. False: a line that changes how the ones before it count, so the log must be read from its start again.
    fn line(&mut self, line: &str) -> bool;
    fn done(self) -> crate::model::Transcript;
}

/// A log as far as it was read: every whole line before `at` is in `parser`. `mark`: the bytes just before `at`, which
/// say that the file is still the one that was read, only longer.
struct ReadSoFar<P> { path: std::path::PathBuf, profile: String, at: u64, mark: Vec<u8>, parser: P }

/// The logs being followed, as far as each was read. A session that is open has its page read it again at every change;
/// a log untouched for `LIVE_MS` is read whole and not kept, so an old session's page holds no memory.
pub struct Followed<P>(std::sync::Mutex<Vec<ReadSoFar<P>>>);
const LIVE_MS: u64 = 10 * 60 * 1000;
const FOLLOWED: usize = 2;
const MARK: usize = 256;

impl<P: LogParser> Followed<P> {
    pub const fn new() -> Self { Followed(std::sync::Mutex::new(vec![])) }

    /// The transcript of a plain (not `.zst`) log that only grows. After the first time only what was added is read;
    /// a file cut or written anew is read from its start. `fresh` makes the parser for that. Also the bytes read.
    pub fn read(&self, path: &Path, profile: &str, fresh: impl Fn() -> Result<P>) -> Result<(crate::model::Transcript, u64)> {
        let kept = { let mut v = self.0.lock().unwrap_or_else(|e| e.into_inner()); v.iter().position(|r| r.path == path && r.profile == profile).map(|i| v.remove(i)) };
        let start = || -> Result<ReadSoFar<P>> { Ok(ReadSoFar { path: path.into(), profile: profile.into(), at: 0, mark: vec![], parser: fresh()? }) };
        let mut f = std::fs::File::open(path)?;
        let mut r = match kept { Some(k) if k.holds(&mut f)? => k, _ => start()? };
        let mut read = 0;
        let rest = match r.on(&mut f, &mut read)? {
            Some(rest) => rest,
            None => { r = start()?; r.on(&mut f, &mut read)?.unwrap_or_default() }
        };
        let mut p = r.parser.clone();
        // the last line may still be being written: it counts now if it is whole, and is read again next time
        if !rest.is_empty() { p.line(&String::from_utf8_lossy(&rest)); }
        let live = std::fs::metadata(path)?.modified().ok().is_some_and(|m| m.elapsed().map_or(true, |e| e.as_millis() < LIVE_MS as u128));
        if live {
            let mut v = self.0.lock().unwrap_or_else(|e| e.into_inner());
            v.retain(|x| !(x.path == r.path && x.profile == r.profile));
            v.insert(0, r);
            v.truncate(FOLLOWED);
        }
        Ok((p.done(), read))
    }
}

impl<P: LogParser> ReadSoFar<P> {
    /// Whether `f` still begins with what was read, as its length and the bytes before `at` say.
    fn holds(&self, f: &mut std::fs::File) -> Result<bool> {
        if f.metadata()?.len() < self.at { return Ok(false); }
        let mut b = vec![0; self.mark.len()];
        f.seek(SeekFrom::Start(self.at - b.len() as u64))?;
        f.read_exact(&mut b)?;
        Ok(b == self.mark)
    }

    /// Take every whole line after `at`; what follows the last line end is returned. None: a line asked for a new start.
    fn on(&mut self, f: &mut std::fs::File, read: &mut u64) -> Result<Option<Vec<u8>>> {
        use std::io::BufRead;
        f.seek(SeekFrom::Start(self.at))?;
        let mut r = std::io::BufReader::with_capacity(1 << 16, f);
        let mut line = vec![];
        loop {
            line.clear();
            let n = r.read_until(b'\n', &mut line)?;
            *read += n as u64;
            if n == 0 || line.last() != Some(&b'\n') { return Ok(Some(line)); }
            if !self.parser.line(&String::from_utf8_lossy(&line)) { return Ok(None); }
            self.at += n as u64;
            if line.len() >= MARK { self.mark = line[line.len() - MARK..].to_vec(); }
            else { self.mark.extend_from_slice(&line); let over = self.mark.len().saturating_sub(MARK); self.mark.drain(..over); }
        }
    }
}

/// The first line of a log, reading only as much as needed (`.zst` decompressed as it is read).
pub fn first_line(path: &Path) -> Option<String> {
    use std::io::BufRead;
    let f = std::fs::File::open(path).ok()?;
    let r: Box<dyn Read> = if is_zst(path) { Box::new(zstd::Decoder::new(f).ok()?) } else { Box::new(f) };
    std::io::BufReader::new(r).lines().next()?.ok()
}

/// Where an import got to in one file. Saved with `save` only after that file's rows are stored, so an
/// interrupted import reads the file again instead of skipping rows it never stored.
pub struct NewCursor { key: String, profile: String, offset: i64, mtime: i64, len: i64, tail: String }

impl NewCursor {
    pub fn save(self, ctx: &Ctx) -> Result<()> { ctx.db.set_cursor(&self.key, &self.profile, self.offset, self.mtime, self.len, &self.tail) }
}

/// A changed session's last cached record, dated by the file: shown now while the file is parsed again later.
/// Set while the index refreshes: a changed file is parsed now, on the refresh's thread, not later.
pub static PARSE_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn parse_now() -> bool { PARSE_NOW.load(std::sync::atomic::Ordering::Relaxed) }

/// Of the paths a burst changed, the session files (`keep`) that are still there, each with its time and size as a
/// walk gives them, and the cached records of those files alone: what a scan of the changed files starts from.
/// None when one of them has no record: a session's first write, or a known file under another spelling of its
/// path (a short name, a link), and only a listing of the account tells the two apart.
#[allow(clippy::type_complexity)]
pub fn changed(ctx: &Ctx, harness: &str, profile: &str, files: &[std::path::PathBuf], keep: impl Fn(&Path) -> bool) -> Result<Option<(Vec<(std::path::PathBuf, i64, u64)>, std::collections::HashMap<String, (i64, i64, SessionMeta)>)>> {
    let files: Vec<_> = files.iter().filter(|f| keep(f)).filter_map(|f| crate::util::file_sig(f).map(|(m, l)| (f.clone(), m, l))).collect();
    let mut cached = std::collections::HashMap::new();
    for (f, _, _) in &files {
        let key = format!("{harness}|{profile}|{}", f.display());
        let rows = ctx.db.sessions_cached_for(&key)?;
        if !rows.contains_key(&key) { return Ok(None); }
        cached.extend(rows);
    }
    Ok(Some((files, cached)))
}

pub fn stale(meta: &SessionMeta, mtime: i64) -> SessionMeta {
    let mut m = meta.clone();
    m.last_active_at = m.last_active_at.max(mtime);
    m.placeholder = Some(mtime);
    m
}

/// Parse a session file on a background thread and refresh its cached record; a file already being parsed is
/// left alone. A page open then costs no parse of the session still being written (145 MB rollouts were seen).
pub fn refresh_session_later(ctx: &Ctx, key: String, path: std::path::PathBuf, mtime: i64, len: u64, parse: impl Fn(&Path) -> Option<SessionMeta> + Send + 'static) {
    static BUSY: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
    { let mut b = BUSY.lock().unwrap_or_else(|e| e.into_inner()); if !b.get_or_insert_with(Default::default).insert(key.clone()) { return; } }
    let (data, home) = (ctx.data.clone(), ctx.home.clone());
    std::thread::spawn(move || {
        if let (Some(meta), Ok(ctx)) = (parse(&path), Ctx::open_at(&data, &home)) {
            if meta.started_at != 0 || !meta.id.is_empty() { let _ = ctx.db.put_session(&key, &meta, mtime, len as i64); }
        }
        BUSY.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).remove(&key);
    });
}

/// Feed the complete lines added to `path` since the last saved cursor `cur` to `f`; returns the cursor to save.
/// A file that shrank or whose bytes before the cursor changed is read again from the start; usage ids
/// are deduplicated, so a re-read never double counts. Compressed files are re-read whole when their size
/// or time changes. The cursor is looked up by the caller (an import fetches all of an account's cursors in one
/// query), and the file's size and time come from the directory listing. The file is read a line at a time and never
/// held whole: a first import reads the largest logs of every account side by side.
pub fn for_new_lines_sig(profile: &str, path: &Path, mtime: i64, len: u64, cur: Option<(i64, i64, i64, String)>, mut f: impl FnMut(&str)) -> Result<Option<NewCursor>> {
    let key = path.display().to_string();
    let compressed = is_zst(path);
    if let Some((_, m, l, _)) = &cur {
        if *m == mtime && *l == len as i64 {
            return Ok(None);
        }
    }
    if compressed {
        for line in lines(path)? {
            f(line?.trim_end_matches('\r'));
        }
        return Ok(Some(NewCursor { key, profile: profile.into(), offset: len as i64, mtime, len: len as i64, tail: String::new() }));
    }
    let mut file = std::fs::File::open(path)?;
    let mut start = 0u64;
    if let Some((off, _, _, tail)) = cur {
        let off = off as u64;
        if off <= len && off >= 32 {
            let mut buf = [0u8; 32];
            file.seek(SeekFrom::Start(off - 32))?;
            file.read_exact(&mut buf)?;
            if hex::encode(buf) == tail {
                start = off;
            }
        }
    }
    file.seek(SeekFrom::Start(start))?;
    let mut new_off = start;
    let mut r = std::io::BufReader::with_capacity(1 << 16, &mut file);
    let mut line = Vec::new();
    loop {
        line.clear();
        std::io::BufRead::read_until(&mut r, b'\n', &mut line)?;
        // only complete lines; a half-written last line waits for the next import
        let Some(text) = line.strip_suffix(b"\n") else { break };
        new_off += line.len() as u64;
        f(&String::from_utf8_lossy(text.strip_suffix(b"\r").unwrap_or(text)));
    }
    drop(r);
    let tail = if new_off >= 32 {
        let mut buf = [0u8; 32];
        file.seek(SeekFrom::Start(new_off - 32))?;
        file.read_exact(&mut buf)?;
        hex::encode(buf)
    } else {
        String::new()
    };
    Ok(Some(NewCursor { key, profile: profile.into(), offset: new_off as i64, mtime, len: len as i64, tail }))
}

/// One-line description of a tool call's input for the step list.
pub fn summarize_input(tool: &str, input: &Value) -> String {
    let pick = |keys: &[&str]| keys.iter().find_map(|k| input.get(*k).and_then(|v| v.as_str())).map(|s| s.to_string());
    let s = match tool {
        "Bash" | "PowerShell" | "exec_command" | "shell" | "bash" | "run_terminal_command" => pick(&["command", "cmd"]).or_else(|| {
            input.get("command").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "))
        }),
        "Read" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "read" | "edit" | "write" | "read_file" | "search_replace" | "list_dir" => pick(&["file_path", "filePath", "path", "notebook_path", "target_file", "target_directory"]),
        "Grep" | "Glob" | "grep" | "glob" => pick(&["pattern"]),
        "WebFetch" | "webfetch" => pick(&["url"]),
        "WebSearch" | "websearch" => pick(&["query"]),
        "Task" | "Agent" | "task" => pick(&["description", "prompt"]),
        _ => None,
    };
    let s = s.unwrap_or_else(|| match input {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    });
    truncate(&s.replace(['\n', '\r'], " "), 160)
}

/// One-line description of a tool result: its only non-empty line, or the line count when there are several.
pub fn summarize_output(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    match lines.len() {
        0 => String::new(),
        1 => truncate(lines[0], 80),
        n => format!("{n} lines"),
    }
}

/// Text of a content value that may be a string or an array of `{type:"text", text}` blocks.
pub fn content_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|b| b.get("text").and_then(|t| t.as_str()).or_else(|| b.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Count added and removed lines in a unified diff body.
pub fn diff_counts(diff: &str) -> (u32, u32) {
    let mut a = 0;
    let mut r = 0;
    for l in diff.lines() {
        // no file headers reach here (diffs are built from hunks), so "---" is a removed "--" line
        if l.starts_with('+') { a += 1 }
        if l.starts_with('-') { r += 1 }
    }
    (a, r)
}
