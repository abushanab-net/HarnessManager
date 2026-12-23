//! Where the time goes in the messaging tools, on a copy of this computer's data:
//! `HRM_HOME=<a copy of the data folder> HRM_PROFILES_HOME=<a copy> HRM_CRED_PREFIX=<a test prefix> cargo run --release
//! -p hrm-core --example mail_timing [session key ...]`. Refuses the real data folder: `send` writes a message, which a
//! live session would take. With no key it picks a
//! Claude Code family of three and the largest one.

use std::time::Instant;

use serde_json::{json, Value};

/// The fastest and the middle of five runs, in ms.
fn time<T>(mut f: impl FnMut() -> T) -> (f64, f64, T) {
    let mut ms = vec![];
    let mut last = None;
    for _ in 0..5 { let t = Instant::now(); last = Some(f()); ms.push(t.elapsed().as_secs_f64() * 1000.0); }
    ms.sort_by(f64::total_cmp);
    (ms[0], ms[2], last.unwrap())
}

fn main() -> anyhow::Result<()> {
    for v in ["HRM_HOME", "HRM_PROFILES_HOME", "HRM_CRED_PREFIX"] {
        if std::env::var_os(v).is_none() { anyhow::bail!("{v} is not set: this example sends messages and runs only on a copy of the data"); }
    }
    if dirs::data_dir().map(|d| d.join("HarnessManager")) == std::env::var_os("HRM_HOME").map(std::path::PathBuf::from) { anyhow::bail!("HRM_HOME is the real data folder: point it at a copy"); }
    let ctx = hrm_core::Ctx::open()?;
    let (min, mid, g) = time(|| hrm_core::service::family_graph(&ctx));
    let g = g?;
    println!("family_graph: {min:.0} ms fastest, {mid:.0} ms middle");
    let keys: Vec<String> = match std::env::args().skip(1).collect::<Vec<_>>() {
        k if !k.is_empty() => k,
        _ => {
            let here: Vec<String> = hrm_core::service::sessions(&ctx, &Default::default())?.into_iter()
                .filter(|s| s.harness == "claude" && s.device == ctx.db.device && !s.archived).map(|s| format!("{}/{}/{}", s.harness, s.profile, s.id)).collect();
            let size = |k: &String| g.below(k).len() + 1;
            let tops = || here.iter().filter(|k| g.parent(k).is_none());
            tops().find(|k| size(k) == 3).into_iter().chain(tops().max_by_key(|k| size(k).min(40))).cloned().collect()
        }
    };
    for key in keys {
        let me = |_: &hrm_core::Ctx| Some(key.clone());
        let call = |name: &str, args: Value| hrm_core::mail::mcp::answer(&ctx, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}), me)
            .map(|r| r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string()).unwrap_or_default();
        let (min, mid, text) = time(|| call("family", json!({})));
        let members = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["members"].as_array().map(Vec::len)).unwrap_or(0);
        let indented = serde_json::from_str::<Value>(&text).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).map(|t| t.chars().count()).unwrap_or(0);
        println!("{key}\nfamily of {members}: MCP family {min:.0} ms fastest, {mid:.0} ms middle, {} characters ({indented} indented)", text.chars().count());
        // a message from the family's second session to its top one: kept in the copy, taken by nothing
        let keys: Vec<String> = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["members"].as_array().map(|m| m.iter().filter_map(|m| m["key"].as_str().map(String::from)).collect())).unwrap_or_default();
        if let [top, second, ..] = &keys[..] {
            if !top.starts_with("claude/") { continue; }
            let from = |_: &hrm_core::Ctx| Some(second.clone());
            let (min, mid, r) = time(|| hrm_core::mail::mcp::answer(&ctx, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "send", "arguments": {"to": top, "text": "timing probe"}}}), from));
            let text = r.map(|r| r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string()).unwrap_or_default();
            println!("family of {members}: MCP send {min:.0} ms fastest, {mid:.0} ms middle: {}", text.replace('\n', " ").chars().take(120).collect::<String>());
        }
    }
    Ok(())
}
