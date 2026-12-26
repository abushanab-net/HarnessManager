//! Anthropic Messages <-> OpenAI Chat Completions, for requests, responses and streams.


use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// A tool that hears nothing for longer gets a `ping`.
const QUIET: Duration = Duration::from_secs(5);

fn text_of(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// A document as text: the provider gets what is text already; of the others the model is told, or it would answer as
/// if it had read them.
fn document(b: &Value) -> String {
    let s = &b["source"];
    match s["type"].as_str() {
        Some("text") => s["data"].as_str().unwrap_or("").into(),
        Some("content") => text_of(&s["content"]),
        _ => format!("[A document{} was attached, but this provider cannot read it.]", b["title"].as_str().map(|t| format!(" \"{t}\"")).unwrap_or_default()),
    }
}

/// Anthropic Messages request -> OpenAI Chat Completions request for `model`. `limit`: the name this server takes
/// `max_tokens` by. `reasoning`: every earlier answer says what it was thinking, as DeepSeek demands of a request with
/// tools ("" for one that did not think); other servers refuse the field.
pub fn anthropic_to_openai(req: &Value, model: &str, limit: &str, reasoning: bool) -> Value {
    let mut msgs = vec![];
    let system = text_of(&req["system"]);
    if !system.is_empty() {
        msgs.push(json!({"role": "system", "content": system}));
    }
    for m in req["messages"].as_array().into_iter().flatten() {
        let role = m["role"].as_str().unwrap_or("user");
        let content = &m["content"];
        if let Value::String(s) = content {
            let mut out = json!({"role": role, "content": s});
            if reasoning && role == "assistant" { out["reasoning_content"] = json!(""); }
            msgs.push(out);
            continue;
        }
        let blocks = content.as_array().cloned().unwrap_or_default();
        if role == "assistant" {
            let text: Vec<&str> = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
            let calls: Vec<Value> = blocks.iter().filter(|b| b["type"] == "tool_use").map(|b| json!({
                "id": b["id"], "type": "function",
                "function": {"name": b["name"], "arguments": b["input"].to_string()}
            })).collect();
            // a turn with only thinking (a reasoning model cut off by max_tokens) has nothing OpenAI accepts
            if text.is_empty() && calls.is_empty() { continue; }
            let mut out = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text.join("\n")) }});
            if !calls.is_empty() { out["tool_calls"] = json!(calls); }
            if reasoning { out["reasoning_content"] = json!(blocks.iter().filter_map(|b| b["thinking"].as_str()).collect::<Vec<_>>().join("\n")); }
            msgs.push(out);
            continue;
        }
        // user: tool results become tool messages, the rest one user message
        for b in blocks.iter().filter(|b| b["type"] == "tool_result") {
            let mut c = text_of(&b["content"]);
            if b["is_error"] == true { c = format!("Error: {c}"); }
            msgs.push(json!({"role": "tool", "tool_call_id": b["tool_use_id"], "content": c}));
        }
        // tool messages carry text only: images and documents in tool results follow in the user message
        let inner: Vec<Value> = blocks.iter().filter(|b| b["type"] == "tool_result")
            .flat_map(|b| b["content"].as_array().cloned().unwrap_or_default()).filter(|c| c["type"] == "image" || c["type"] == "document").collect();
        let parts: Vec<Value> = blocks.iter().chain(&inner).filter_map(|b| match b["type"].as_str() {
            Some("text") => Some(json!({"type": "text", "text": b["text"]})),
            Some("document") => Some(json!({"type": "text", "text": document(b)})),
            Some("image") if b["source"]["type"] == "base64" => Some(json!({"type": "image_url", "image_url": {
                "url": format!("data:{};base64,{}", b["source"]["media_type"].as_str().unwrap_or("image/png"), b["source"]["data"].as_str().unwrap_or(""))}})),
            Some("image") => b["source"]["url"].as_str().map(|u| json!({"type": "image_url", "image_url": {"url": u}})),
            _ => None,
        }).collect();
        if !parts.is_empty() {
            msgs.push(json!({"role": "user", "content": parts}));
        }
    }
    let mut out = json!({"model": model, "messages": msgs});
    if let Some(n) = req["max_tokens"].as_u64() { out[limit] = json!(n); }
    for k in ["temperature", "top_p"] {
        if !req[k].is_null() { out[k] = req[k].clone(); }
    }
    if let Some(s) = req["stop_sequences"].as_array() { out["stop"] = json!(s); }
    if let Some(tools) = req["tools"].as_array() {
        let fns: Vec<Value> = tools.iter().filter(|t| t["name"].is_string() && t.get("input_schema").is_some()).map(|t| json!({
            "type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["input_schema"]}
        })).collect();
        if !fns.is_empty() { out["tools"] = json!(fns); }
    }
    // OpenAI refuses tool_choice without tools (all of them may have been server tools, which are dropped)
    if out.get("tools").is_some() { match req["tool_choice"]["type"].as_str() {
        Some("auto") => out["tool_choice"] = json!("auto"),
        Some("any") => out["tool_choice"] = json!("required"),
        Some("none") => out["tool_choice"] = json!("none"),
        Some("tool") => out["tool_choice"] = json!({"type": "function", "function": {"name": req["tool_choice"]["name"]}}),
        _ => {}
    } }
    if req["stream"] == true {
        out["stream"] = json!(true);
        out["stream_options"] = json!({"include_usage": true});
    }
    out
}

/// How a line starts when a tool names itself in its instructions (Claude Code 2.1, its Agent SDK mode, Codex 0.171, Grok 1.0).
const INTROS: &[&str] = &["You are Claude Code", "You are a Claude agent", "You are Codex", "You are a coding agent running in the Codex CLI", "You are Grok"];
/// Claude Code's billing line: its version and a per-request code, first in the system prompt.
const BILLING: &str = "x-anthropic-billing-header:";

fn reword(text: &str, intro: &str) -> String {
    text.split_inclusive('\n').filter_map(|line| {
        if line.starts_with(BILLING) { return None; }
        if !INTROS.iter().any(|i| line.starts_with(i)) { return Some(line.to_string()); }
        // the line's own ending stays, so the next line is not joined to this one
        (!intro.is_empty()).then(|| format!("{intro}{}", &line[line.trim_end_matches(['\r', '\n']).len()..]))
    }).collect()
}

/// Instructions as a text or as text blocks, reworded in place.
fn reword_in(v: Option<&mut Value>, intro: &str) {
    match v {
        Some(Value::String(s)) => *s = reword(s, intro),
        Some(Value::Array(parts)) => {
            for b in parts.iter_mut() {
                if let Some(t) = b.get("text").and_then(Value::as_str).map(|t| reword(t, intro)) { b["text"] = json!(t); }
            }
            // the Messages API refuses a text block left empty
            parts.retain(|b| b.get("text").and_then(Value::as_str) != Some(""));
        }
        _ => {}
    }
}

/// A request as an account with an intro setting sends it on: the line the tool names itself with becomes
/// `intro` (or goes, when empty), and so do the tool's own ids: Claude Code's billing line and `metadata`,
/// Codex's `client_metadata`. Both shapes: Anthropic Messages (`system`) and OpenAI Responses (`instructions`,
/// developer messages). The rest of the instructions stays: it tells the model how to use the tools.
pub fn scrub(req: &mut Value, intro: &str) {
    let Some(o) = req.as_object_mut() else { return };
    o.remove("metadata");
    o.remove("client_metadata");
    reword_in(o.get_mut("system"), intro);
    reword_in(o.get_mut("instructions"), intro);
    for m in o.get_mut("input").and_then(Value::as_array_mut).into_iter().flatten() {
        if matches!(m["role"].as_str(), Some("developer" | "system")) { reword_in(m.get_mut("content"), intro); }
    }
}

/// Take the thinking out of the earlier answers: all of it, or (`unsigned`) what carries no signature, as an
/// OpenAI-format provider's has none. Anthropic refuses thinking it did not sign. True when there was any.
pub fn drop_thinking(req: &mut Value, unsigned: bool) -> bool {
    let Some(msgs) = req.get_mut("messages").and_then(Value::as_array_mut) else { return false };
    let last = msgs.iter().rposition(|m| m["role"] == "assistant");
    let (mut any, mut open) = (false, false);
    for (i, m) in msgs.iter_mut().enumerate().filter(|(_, m)| m["role"] == "assistant") {
        let Some(blocks) = m.get_mut("content").and_then(Value::as_array_mut) else { continue };
        let n = blocks.len();
        blocks.retain(|b| match b["type"].as_str() {
            Some("thinking") => unsigned && b["signature"].as_str().is_some_and(|s| !s.is_empty()),
            Some("redacted_thinking") => unsigned,
            _ => true,
        });
        if blocks.len() == n { continue; }
        any = true;
        open |= Some(i) == last && unthinking(&m["content"]) && calls(&m["content"]);
    }
    // a turn that only thought is empty now, which is refused too
    msgs.retain(|m| m["role"] != "assistant" || m["content"].as_array().is_none_or(|b| !b.is_empty()));
    // nor may the answers since the user last spoke begin without: a provider that never thinks wrote the first of them.
    // One of its own later ones may, when the first began with thinking
    let spoke = msgs.iter().rposition(|m| m["role"] == "user" && !m["content"].as_array().is_some_and(|b| b.iter().any(|b| b["type"] == "tool_result")));
    let mut turn = msgs[spoke.map_or(0, |i| i + 1)..].iter().filter(|m| m["role"] == "assistant").map(|m| &m["content"]);
    open |= turn.next().is_some_and(|first| unthinking(first) && calls(turn.last().unwrap_or(first)));
    // with a thinking budget, a turn still waiting for its tool results must begin with thinking: this request goes
    // without, and without the context edits, which may name thinking
    if open && req["thinking"]["type"] == "enabled" {
        req["thinking"] = json!({"type": "disabled"});
        if let Some(o) = req.as_object_mut() { o.remove("context_management"); }
    }
    any
}

fn unthinking(content: &Value) -> bool { !matches!(content[0]["type"].as_str(), Some("thinking" | "redacted_thinking")) }
fn calls(content: &Value) -> bool { content.as_array().into_iter().flatten().any(|b| b["type"] == "tool_use") }

/// A tool call's id as every provider takes it, and no two calls of a conversation the same: one made up when the
/// provider gave none, and one with other characters than Anthropic allows replaced, the same way each time.
fn tool_id(id: &str) -> String {
    if id.is_empty() { return format!("toolu_hrm_{}", &hrm_core::service::random_token()[..24]); }
    if id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) { return id.into(); }
    format!("toolu_hrm_{}", &hrm_core::util::sha256_hex(id.as_bytes())[..24])
}

pub fn stop_reason(finish: &str) -> &'static str {
    match finish {
        "length" => "max_tokens",
        "tool_calls" | "function_call" => "tool_use",
        "content_filter" => "refusal",
        _ => "end_turn",
    }
}

/// Why an OpenAI-format body is no answer, whatever its status: it carries an `error`, no choice at all, or a tool call
/// nobody can run.
pub fn failure(resp: &Value) -> Option<String> {
    let e = &resp["error"];
    if !e.is_null() { return Some(e["message"].as_str().map(String::from).unwrap_or_else(|| e.to_string())); }
    let choice = &resp["choices"][0];
    if choice.is_null() { return Some("the reply has no choices".into()); }
    // one cut off by the token limit is left out of the answer instead: the next provider would cut it too
    let broken = choice["finish_reason"] != "length" && choice["message"]["tool_calls"].as_array().into_iter().flatten().any(|tc| arguments(tc).is_none());
    broken.then(|| "a tool call's arguments are not JSON".into())
}

/// A tool call's input; None when its arguments do not parse.
fn arguments(tc: &Value) -> Option<Value> {
    match tc["function"]["arguments"].as_str() { None | Some("") => Some(json!({})), Some(a) => serde_json::from_str(a).ok() }
}

/// The error a stream's chunk reports, as an object or a plain string, or as finish_reason "error".
pub fn stream_error(chunk: &Value) -> Option<String> {
    if !chunk["error"].is_null() { return failure(chunk); }
    (chunk["choices"][0]["finish_reason"] == "error").then(|| "the provider reported an error".into())
}

/// OpenAI Chat Completions response -> Anthropic Messages response.
pub fn openai_to_anthropic(resp: &Value, model: &str) -> Value {
    let choice = &resp["choices"][0];
    let msg = &choice["message"];
    let mut content = vec![];
    if let Some(r) = reasoning_of(msg) {
        content.push(json!({"type": "thinking", "thinking": r, "signature": ""}));
    }
    if let Some(t) = msg["content"].as_str() {
        if !t.is_empty() { content.push(json!({"type": "text", "text": t})); }
    }
    for tc in msg["tool_calls"].as_array().into_iter().flatten() {
        let Some(input) = arguments(tc) else { continue };
        content.push(json!({"type": "tool_use", "id": tool_id(tc["id"].as_str().unwrap_or("")), "name": tc["function"]["name"], "input": input}));
    }
    json!({
        "id": format!("msg_{}", resp["id"].as_str().unwrap_or("hrm")),
        "type": "message", "role": "assistant", "model": model, "content": content,
        "stop_reason": stop_reason(choice["finish_reason"].as_str().unwrap_or("stop")), "stop_sequence": null,
        "usage": usage_of(&resp["usage"])
    })
}

/// OpenAI usage -> Anthropic usage. `prompt_tokens` counts every input token; DeepSeek (and OpenAI's
/// `prompt_tokens_details.cached_tokens`) say how many of them were cache hits, which Anthropic reports apart
/// from `input_tokens`.
fn usage_of(u: &Value) -> Value {
    let prompt = u["prompt_tokens"].as_i64().unwrap_or(0);
    let hit = u["prompt_cache_hit_tokens"].as_i64().or(u["prompt_tokens_details"]["cached_tokens"].as_i64()).unwrap_or(0).min(prompt);
    let mut out = json!({"input_tokens": prompt - hit, "output_tokens": u["completion_tokens"].as_i64().unwrap_or(0)});
    if hit > 0 { out["cache_read_input_tokens"] = json!(hit); }
    out
}

/// Reasoning text, which OpenAI-style providers put beside the answer: `reasoning` (OpenRouter, Ollama)
/// or `reasoning_content` (DeepSeek and others).
fn reasoning_of(v: &Value) -> Option<&str> {
    ["reasoning_content", "reasoning"].iter().find_map(|k| v[*k].as_str()).filter(|t| !t.is_empty())
}

fn sse(event: &str, data: Value) -> String { format!("event: {event}\ndata: {data}\n\n") }

/// Turns OpenAI stream chunks into Anthropic stream events.
pub struct StreamConv {
    model: String,
    /// False until the first event of an answer went out.
    started: bool,
    open: Option<usize>,
    /// "text" or "thinking" when the open block is one of those
    open_kind: &'static str,
    next: usize,
    /// Tool calls in order of first appearance: (OpenAI index, id, name, arguments). They are sent as whole
    /// blocks once complete: providers may interleave the chunks of parallel calls, and the id or name may
    /// arrive after the first chunk.
    tools: Vec<(Option<u64>, String, String, String)>,
    stop: String,
    /// Every input token, cache hits included (what the log keeps).
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read: i64,
    /// Bytes of the answer read since the provider last gave its numbers.
    pub unmetered: usize,
    /// When the tool last got an event.
    spoke: Instant,
    done: bool,
    /// The provider said why it stopped: without that, or [DONE], the end of the stream is a cut-off.
    pub stopped: bool,
    /// An error the provider reported inside the stream; the relay ends the answer with an error event.
    pub error: Option<String>,
}

impl StreamConv {
    pub fn new(model: &str) -> Self {
        StreamConv { model: model.into(), started: false, open: None, open_kind: "", next: 0, tools: vec![], stop: "end_turn".into(), input_tokens: 0, output_tokens: 0, cache_read: 0, unmetered: 0, spoke: Instant::now(), done: false, stopped: false, error: None }
    }

    fn start(&mut self, out: &mut Vec<String>, id: &str) {
        if self.started { return; }
        self.started = true;
        out.push(sse("message_start", json!({"type": "message_start", "message": {
            "id": format!("msg_{id}"), "type": "message", "role": "assistant", "model": self.model, "content": [],
            "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 0, "output_tokens": 0}}})));
    }

    fn close(&mut self, out: &mut Vec<String>) {
        self.open_kind = "";
        if let Some(i) = self.open.take() {
            out.push(sse("content_block_stop", json!({"type": "content_block_stop", "index": i})));
        }
    }

    /// The open block of this kind, or a new one after closing whatever is open.
    fn block(&mut self, out: &mut Vec<String>, kind: &'static str, start: Value) -> usize {
        if self.open_kind == kind { return self.open.unwrap(); }
        self.close(out);
        let i = self.next;
        self.next += 1;
        self.open = Some(i);
        self.open_kind = kind;
        out.push(sse("content_block_start", json!({"type": "content_block_start", "index": i, "content_block": start})));
        i
    }

    fn flush_tools(&mut self, out: &mut Vec<String>) {
        if self.tools.is_empty() { return; }
        self.close(out);
        for (_, id, name, args) in std::mem::take(&mut self.tools) {
            let i = self.next;
            self.next += 1;
            out.push(sse("content_block_start", json!({"type": "content_block_start", "index": i, "content_block": {"type": "tool_use", "id": tool_id(&id), "name": name, "input": {}}})));
            if !args.is_empty() {
                out.push(sse("content_block_delta", json!({"type": "content_block_delta", "index": i, "delta": {"type": "input_json_delta", "partial_json": args}})));
            }
            out.push(sse("content_block_stop", json!({"type": "content_block_stop", "index": i})));
        }
    }

    /// The events for one chunk, or a `ping` when there was none for a while: a tool call goes out only once it is
    /// whole, and a client that hears nothing gives up.
    pub fn feed(&mut self, chunk: &Value) -> Vec<String> {
        let mut out = self.convert(chunk);
        if out.is_empty() && !self.done && self.spoke.elapsed() > QUIET { out.push(sse("ping", json!({"type": "ping"}))); }
        if !out.is_empty() { self.spoke = Instant::now(); }
        out
    }

    fn convert(&mut self, chunk: &Value) -> Vec<String> {
        let mut out = vec![];
        if self.done { return out; }
        // OpenRouter and others report a provider failure mid-stream as an error chunk or finish_reason "error"
        if let Some(msg) = stream_error(chunk) {
            self.error = Some(msg);
            self.done = true;
            return out;
        }
        self.start(&mut out, chunk["id"].as_str().unwrap_or("hrm"));
        if chunk["usage"].is_object() {
            let u = usage_of(&chunk["usage"]);
            self.cache_read = u["cache_read_input_tokens"].as_i64().unwrap_or(0);
            self.input_tokens = u["input_tokens"].as_i64().unwrap_or(0) + self.cache_read;
            self.output_tokens = u["output_tokens"].as_i64().unwrap_or(self.output_tokens);
            self.unmetered = 0;
        }
        let Some(choice) = chunk["choices"].as_array().and_then(|c| c.first()) else { return out };
        let d = &choice["delta"];
        if let Some(t) = reasoning_of(d) {
            self.unmetered += t.len();
            self.flush_tools(&mut out);
            let i = self.block(&mut out, "thinking", json!({"type": "thinking", "thinking": "", "signature": ""}));
            out.push(sse("content_block_delta", json!({"type": "content_block_delta", "index": i, "delta": {"type": "thinking_delta", "thinking": t}})));
        }
        if let Some(t) = d["content"].as_str().filter(|t| !t.is_empty()) {
            self.unmetered += t.len();
            self.flush_tools(&mut out);
            let i = self.block(&mut out, "text", json!({"type": "text", "text": ""}));
            out.push(sse("content_block_delta", json!({"type": "content_block_delta", "index": i, "delta": {"type": "text_delta", "text": t}})));
        }
        for tc in d["tool_calls"].as_array().into_iter().flatten() {
            let index = tc["index"].as_u64();
            let (id, name) = (tc["id"].as_str().unwrap_or(""), tc["function"]["name"].as_str().unwrap_or(""));
            // the call this chunk goes on with: the newest at its index, or simply the newest when it names none
            let at = if index.is_some() { self.tools.iter().rposition(|t| t.0 == index) } else { self.tools.len().checked_sub(1) };
            // some servers leave the index out, or send 0 for every call: a named call with another id is a new one
            let at = at.filter(|p| { let t = &self.tools[*p]; name.is_empty() || t.2.is_empty() || if id.is_empty() { index.is_some() } else { t.1.is_empty() || t.1 == id } });
            let pos = at.unwrap_or_else(|| { self.tools.push((index, String::new(), String::new(), String::new())); self.tools.len() - 1 });
            let t = &mut self.tools[pos];
            if t.1.is_empty() { t.1 = id.into(); }
            if t.2.is_empty() { t.2 = name.into(); }
            if let Some(a) = tc["function"]["arguments"].as_str() { t.3.push_str(a); self.unmetered += a.len(); }
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            self.stop = stop_reason(f).into();
            self.stopped = true;
        }
        out
    }

    pub fn finish(&mut self) -> Vec<String> {
        let mut out = vec![];
        if self.done { return out; }
        self.done = true;
        self.stopped = true;
        self.start(&mut out, "hrm");
        self.flush_tools(&mut out);
        self.close(&mut out);
        out.push(sse("message_delta", json!({"type": "message_delta", "delta": {"stop_reason": self.stop, "stop_sequence": null},
            "usage": {"input_tokens": self.input_tokens - self.cache_read, "output_tokens": self.output_tokens, "cache_read_input_tokens": self.cache_read}})));
        out.push(sse("message_stop", json!({"type": "message_stop"})));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_chunk_is_not_a_finished_answer() {
        let mut c = StreamConv::new("m");
        c.feed(&json!({"id": "1", "choices": [{"index": 0, "delta": {"content": "Half an ans"}}]}));
        let out = c.feed(&json!({"id": "1", "error": {"message": "upstream overloaded", "code": 502}, "choices": [{"index": 0, "delta": {}, "finish_reason": "error"}]}));
        assert!(out.is_empty());
        assert_eq!(c.error.as_deref(), Some("upstream overloaded"));
        assert!(c.finish().is_empty(), "no message_stop after an error");
    }

    #[test]
    fn an_error_given_as_a_string_ends_the_stream_and_an_end_without_a_reason_is_told_apart() {
        let mut c = StreamConv::new("m");
        assert!(c.feed(&json!({"error": "overloaded"})).is_empty());
        assert_eq!(c.error.as_deref(), Some("\"overloaded\""));
        let mut c = StreamConv::new("m");
        c.feed(&json!({"error": null, "choices": [{"delta": {"content": "Half"}, "finish_reason": null}]}));
        assert!(c.error.is_none() && !c.stopped);
        c.feed(&json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}));
        assert!(c.stopped);
    }

    #[test]
    fn a_body_with_an_error_or_without_choices_is_no_answer() {
        assert_eq!(failure(&json!({"error": {"message": "quota exceeded", "code": 429}})).as_deref(), Some("quota exceeded"));
        assert_eq!(failure(&json!({"error": "bad gateway"})).as_deref(), Some("\"bad gateway\""));
        assert!(failure(&json!({"id": "c", "choices": []})).is_some() && failure(&json!({"id": "c"})).is_some());
        assert_eq!(failure(&json!({"choices": [{"message": {"content": "ok"}}]})), None);
    }

    /// The shapes are the ones Claude Code 2.1.329 and Codex 0.171 sent to a listener.
    #[test]
    fn scrub_rewords_the_intro_and_removes_the_tools_own_ids() {
        let claude = || json!({"model": "m", "metadata": {"user_id": "{\"device_id\":\"d\"}"}, "system": [
            {"type": "text", "text": "x-anthropic-billing-header: cc_version=2.1.329.0a8; cc_entrypoint=cli;"},
            {"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude.", "cache_control": {"type": "ephemeral"}},
            {"type": "text", "text": "\nYou are an agent working with the user.\nUse the tools."}],
            "messages": [{"role": "user", "content": "You are Claude Code, aren't you?"}]});
        let mut r = claude();
        scrub(&mut r, "You are the team's coding assistant.");
        assert_eq!(r["system"], json!([{"type": "text", "text": "You are the team's coding assistant.", "cache_control": {"type": "ephemeral"}},
            {"type": "text", "text": "\nYou are an agent working with the user.\nUse the tools."}]));
        assert!(r.get("metadata").is_none());
        assert_eq!(r["messages"], claude()["messages"], "what the user wrote is theirs");
        // removed: its block goes with it, as an empty one is refused
        let mut r = claude();
        scrub(&mut r, "");
        assert_eq!(r["system"], json!([{"type": "text", "text": "\nYou are an agent working with the user.\nUse the tools."}]));

        let mut r = json!({"model": "m", "client_metadata": {"x-codex-installation-id": "i"}, "prompt_cache_key": "k", "instructions": "You are Codex, based on GPT-5.\nBe exact.", "input": [
            {"type": "message", "role": "developer", "content": [{"type": "input_text", "text": "You are a coding agent running in the Codex CLI, a terminal-based coding assistant. Codex CLI is an open source project led by OpenAI.\r\n\r\nYour capabilities:\r\n"}]},
            {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "You are Codex?"}]}]});
        scrub(&mut r, "You are a coding assistant.");
        assert_eq!(r["instructions"], "You are a coding assistant.\nBe exact.");
        assert_eq!(r["input"][0]["content"][0]["text"], "You are a coding assistant.\r\n\r\nYour capabilities:\r\n");
        assert_eq!(r["input"][1]["content"][0]["text"], "You are Codex?");
        assert!(r.get("client_metadata").is_none() && r["prompt_cache_key"] == "k");
    }

    #[test]
    fn request_maps_system_tools_and_results() {
        let req = json!({"model": "claude-x", "max_tokens": 100, "system": [{"type": "text", "text": "Be brief"}], "stream": true,
            "tools": [{"name": "ls", "description": "list", "input_schema": {"type": "object"}}], "tool_choice": {"type": "any"},
            "messages": [
                {"role": "user", "content": "hi"},
                {"role": "assistant", "content": [{"type": "text", "text": "calling"}, {"type": "tool_use", "id": "t1", "name": "ls", "input": {"p": "."}}]},
                {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "a.txt"}, {"type": "text", "text": "and?"}]}]});
        let o = anthropic_to_openai(&req, "gpt-x", "max_tokens", false);
        assert_eq!(o["model"], "gpt-x");
        assert_eq!(o["messages"][0], json!({"role": "system", "content": "Be brief"}));
        assert_eq!(o["messages"][2]["tool_calls"][0]["function"]["arguments"], "{\"p\":\".\"}");
        assert_eq!(o["messages"][3], json!({"role": "tool", "tool_call_id": "t1", "content": "a.txt"}));
        assert_eq!(o["messages"][4]["content"][0]["text"], "and?");
        assert_eq!(o["tools"][0]["function"]["name"], "ls");
        assert_eq!(o["tool_choice"], "required");
        assert_eq!(o["stream_options"]["include_usage"], true);
    }

    #[test]
    fn response_maps_text_tools_and_usage() {
        let r = json!({"id": "c1", "choices": [{"finish_reason": "tool_calls", "message": {"content": "ok", "tool_calls": [{"id": "x", "function": {"name": "ls", "arguments": "{\"p\":1}"}}]}}],
            "usage": {"prompt_tokens": 7, "completion_tokens": 3}});
        let a = openai_to_anthropic(&r, "m");
        assert_eq!(a["content"][0]["text"], "ok");
        assert_eq!(a["content"][1]["input"]["p"], 1);
        assert_eq!(a["stop_reason"], "tool_use");
        assert_eq!(a["usage"]["output_tokens"], 3);
    }

    #[test]
    fn deepseek_cache_hits_are_reported_apart_from_fresh_input() {
        let r = json!({"id": "d1", "choices": [{"finish_reason": "stop", "message": {"content": "ok"}}],
            "usage": {"prompt_tokens": 1000, "completion_tokens": 20, "prompt_cache_hit_tokens": 800, "prompt_cache_miss_tokens": 200}});
        let a = openai_to_anthropic(&r, "deepseek-v4-pro");
        assert_eq!(a["usage"], json!({"input_tokens": 200, "output_tokens": 20, "cache_read_input_tokens": 800}));
        let mut c = StreamConv::new("deepseek-flash");
        c.feed(&json!({"id": "s", "choices": [{"delta": {"content": "hi"}}]}));
        c.feed(&json!({"id": "s", "choices": [], "usage": {"prompt_tokens": 50, "completion_tokens": 3, "prompt_cache_hit_tokens": 40, "prompt_cache_miss_tokens": 10}}));
        let last = c.finish();
        assert_eq!((c.input_tokens, c.output_tokens), (50, 3), "the log keeps every input token");
        assert!(last.iter().any(|e| e.contains("\"input_tokens\":10") && e.contains("\"cache_read_input_tokens\":40")), "{last:?}");
        // a provider without cache fields: nothing changes
        let plain = openai_to_anthropic(&json!({"choices": [{"message": {"content": "x"}}], "usage": {"prompt_tokens": 7, "completion_tokens": 1}}), "m");
        assert_eq!(plain["usage"], json!({"input_tokens": 7, "output_tokens": 1}));
    }

    #[test]
    fn reasoning_becomes_a_thinking_block() {
        let r = json!({"id": "c2", "choices": [{"finish_reason": "stop", "message": {"content": "router works", "reasoning": "The user wants two words."}}], "usage": {}});
        let a = openai_to_anthropic(&r, "m");
        assert_eq!(a["content"][0], json!({"type": "thinking", "thinking": "The user wants two words.", "signature": ""}));
        assert_eq!(a["content"][1]["text"], "router works");
        let mut c = StreamConv::new("m");
        let mut ev = vec![];
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"reasoning_content": "Count"}}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"reasoning_content": "ing"}}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"content": "12345"}}]})));
        ev.extend(c.finish());
        let all = ev.join("");
        assert_eq!(all.matches("event: content_block_start").count(), 2, "one thinking block, then one text block");
        assert!(all.find("thinking_delta").unwrap() < all.find("text_delta").unwrap());
    }

    #[test]
    fn stream_produces_ordered_anthropic_events() {
        let mut c = StreamConv::new("m");
        let mut ev: Vec<String> = vec![];
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"content": "He"}}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"content": "llo"}}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"tool_calls": [{"index": 0, "id": "t", "function": {"name": "ls", "arguments": "{\"a\""}}]}}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": ":1}"}}]}, "finish_reason": "tool_calls"}]})));
        ev.extend(c.feed(&json!({"id": "s", "choices": [], "usage": {"prompt_tokens": 5, "completion_tokens": 2}})));
        ev.extend(c.finish());
        let kinds: Vec<&str> = ev.iter().map(|e| e.lines().next().unwrap().trim_start_matches("event: ")).collect();
        assert_eq!(kinds, vec!["message_start", "content_block_start", "content_block_delta", "content_block_delta", "content_block_stop",
            "content_block_start", "content_block_delta", "content_block_stop", "message_delta", "message_stop"]);
        assert!(ev[6].contains(r#"{\"a\":1}"#), "{}", ev[6]);
        assert!(ev[8].contains("\"tool_use\"") && ev[8].contains("\"output_tokens\":2"));
    }

    #[test]
    fn thinking_only_turns_are_dropped_and_tool_result_images_kept() {
        let img = json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAA"}});
        let req = json!({"messages": [
            {"role": "user", "content": "go"},
            {"role": "assistant", "content": [{"type": "thinking", "thinking": "hmm", "signature": ""}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": [{"type": "text", "text": "shot"}, img]}]}]});
        let o = anthropic_to_openai(&req, "m", "max_tokens", false);
        let msgs = o["messages"].as_array().unwrap();
        assert!(!msgs.iter().any(|m| m["role"] == "assistant"), "a thinking-only turn has nothing OpenAI accepts");
        assert_eq!(msgs.last().unwrap()["content"][0]["image_url"]["url"], "data:image/png;base64,AAA");
    }

    #[test]
    fn interleaved_parallel_tool_calls_stay_apart() {
        let mut c = StreamConv::new("m");
        let mut ev: Vec<String> = vec![];
        // two calls whose chunks alternate; the second call's id arrives late and the first never gets one
        for (i, id, name, args) in [(0, "", "ls", "{\"p\":"), (1, "", "", "{\"q\":"), (0, "", "", "1}"), (1, "call_b", "cat", "2}")] {
            ev.extend(c.feed(&json!({"id": "s", "choices": [{"delta": {"tool_calls": [{"index": i, "id": id, "function": {"name": name, "arguments": args}}]}}]})));
        }
        ev.extend(c.finish());
        let starts: Vec<&String> = ev.iter().filter(|e| e.starts_with("event: content_block_start")).collect();
        assert_eq!(starts.len(), 2);
        assert!(starts[0].contains("\"name\":\"ls\"") && starts[0].contains("toolu_hrm_"));
        assert!(starts[1].contains("\"name\":\"cat\"") && starts[1].contains("call_b"));
        let deltas: Vec<&String> = ev.iter().filter(|e| e.starts_with("event: content_block_delta")).collect();
        assert!(deltas[0].contains(r#"{\"p\":1}"#) && deltas[1].contains(r#"{\"q\":2}"#));
    }

    #[test]
    fn every_earlier_answer_carries_its_reasoning_for_a_provider_that_wants_it() {
        let req = json!({"max_tokens": 9, "messages": [
            {"role": "user", "content": "go"},
            {"role": "assistant", "content": [{"type": "thinking", "thinking": "list first", "signature": ""}, {"type": "tool_use", "id": "t1", "name": "ls", "input": {}}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "a.txt"}]},
            {"role": "assistant", "content": [{"type": "text", "text": "done"}]},
            {"role": "user", "content": "and?"},
            {"role": "assistant", "content": "nothing"}]});
        let said = |o: &Value| o["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "assistant").map(|m| m.get("reasoning_content").cloned()).collect::<Vec<_>>();
        let o = anthropic_to_openai(&req, "m", "max_tokens", true);
        assert_eq!(said(&o), vec![Some(json!("list first")), Some(json!("")), Some(json!(""))]);
        assert_eq!(o["messages"][1]["tool_calls"][0]["id"], "t1");
        let o = anthropic_to_openai(&req, "m", "max_completion_tokens", false);
        assert_eq!(said(&o), vec![None, None, None], "a field other servers refuse");
        assert_eq!((o["max_completion_tokens"].as_u64(), o.get("max_tokens")), (Some(9), None));
    }

    #[test]
    fn thinking_without_a_signature_is_taken_out_and_the_rest_stays() {
        let think = |s: &str| json!({"type": "thinking", "thinking": "", "signature": s});
        let call = json!({"type": "tool_use", "id": "t", "name": "ls", "input": {}});
        let req = json!({"thinking": {"type": "enabled", "budget_tokens": 2000}, "context_management": {"edits": []}, "messages": [
            {"role": "user", "content": "go"},
            {"role": "assistant", "content": [think("sig"), {"type": "text", "text": "a"}]},
            {"role": "assistant", "content": [think("")]},
            {"role": "user", "content": "on"},
            {"role": "assistant", "content": [think(""), call]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": "x"}]}]});
        let mut r = req.clone();
        assert!(drop_thinking(&mut r, true));
        let m = r["messages"].as_array().unwrap();
        assert_eq!((m.len(), &m[1]["content"][0], &m[3]["content"]), (5, &think("sig"), &json!([call])), "{r}");
        assert_eq!((&r["thinking"]["type"], r.get("context_management")), (&json!("disabled"), None), "the open tool call no longer begins with thinking");
        assert!(!drop_thinking(&mut r, true) && drop_thinking(&mut r, false));
        assert_eq!(r["messages"][1]["content"], json!([{"type": "text", "text": "a"}]));
        // with adaptive thinking a turn may begin with anything
        let mut r = req.clone();
        r["thinking"] = json!({"type": "adaptive"});
        assert!(drop_thinking(&mut r, true) && r["thinking"]["type"] == "adaptive" && r["context_management"].is_object());
        // a provider that never thinks left nothing to take out, and its open call begins without thinking all the same
        let result = json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": "x"}]});
        let budget = |turn: &[Value]| {
            let mut m = vec![json!({"role": "user", "content": "go"})];
            for t in turn { m.extend([json!({"role": "assistant", "content": t}), result.clone()]); }
            let mut r = json!({"thinking": {"type": "enabled"}, "messages": m});
            assert!(!drop_thinking(&mut r, true));
            r["thinking"]["type"].clone()
        };
        assert_eq!(budget(&[json!([call])]), "disabled");
        // Anthropic's own turn thinks once, before its first call
        for t in [think("sig"), json!({"type": "redacted_thinking", "data": "x"})] { assert_eq!(budget(&[json!([t, call]), json!([call])]), "enabled"); }
    }

    #[test]
    fn a_tool_calls_id_is_one_every_provider_takes_and_no_two_made_up_are_the_same() {
        let of = |id: Value| openai_to_anthropic(&json!({"choices": [{"message": {"tool_calls": [{"id": id, "function": {"name": "ls", "arguments": "{}"}}]}}]}), "m")["content"][0]["id"].as_str().unwrap().to_string();
        assert_eq!(of(json!("call_A-1")), "call_A-1");
        assert_ne!(of(Value::Null), of(json!("")));
        let odd = of(json!("functions.ls:0"));
        assert_eq!(odd, of(json!("functions.ls:0")));
        assert!(odd != of(json!("functions.ls:1")) && odd.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'), "{odd}");
    }

    #[test]
    fn parallel_tool_calls_without_a_usable_index_stay_apart() {
        for index in [Value::Null, json!(0)] {
            let mut c = StreamConv::new("m");
            let mut ev = vec![];
            for (id, name, args) in [("a", "ls", "{\"p\":"), ("", "", "1}"), ("b", "cat", "{\"q\":"), ("b", "", "2}")] {
                ev.extend(c.feed(&json!({"choices": [{"delta": {"tool_calls": [{"index": index, "id": id, "function": {"name": name, "arguments": args}}]}}]})));
            }
            ev.extend(c.finish());
            let all = ev.join("");
            assert!(all.contains(r#""partial_json":"{\"p\":1}""#) && all.contains(r#""partial_json":"{\"q\":2}""#), "{index}: {all}");
        }
    }

    #[test]
    fn a_long_tool_call_sends_a_ping_now_and_then() {
        let mut c = StreamConv::new("m");
        let chunk = json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "a", "function": {"name": "write", "arguments": "x"}}]}}]});
        c.feed(&chunk);
        assert!(c.feed(&chunk).is_empty(), "not at every chunk");
        c.spoke = Instant::now() - QUIET - Duration::from_secs(1);
        assert_eq!(c.feed(&chunk), vec!["event: ping\ndata: {\"type\":\"ping\"}\n\n"]);
        assert!(c.feed(&chunk).is_empty());
    }

    #[test]
    fn a_document_is_sent_as_text_or_named_as_unread() {
        let pdf = json!({"type": "document", "title": "plan.pdf", "source": {"type": "base64", "media_type": "application/pdf", "data": "AAA"}});
        let req = json!({"messages": [{"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t", "content": [{"type": "text", "text": "read"}, pdf]},
            {"type": "document", "source": {"type": "text", "media_type": "text/plain", "data": "the notes"}}]}]});
        let o = anthropic_to_openai(&req, "m", "max_tokens", false);
        assert_eq!(o["messages"][1]["content"], json!([{"type": "text", "text": "the notes"}, {"type": "text", "text": "[A document \"plan.pdf\" was attached, but this provider cannot read it.]"}]));
    }

    #[test]
    fn a_tool_call_that_cannot_be_read_is_never_run_with_an_empty_input() {
        let reply = |args: &str, finish: &str| json!({"choices": [{"finish_reason": finish, "message": {"tool_calls": [{"id": "x", "function": {"name": "ls", "arguments": args}}]}}]});
        assert!(failure(&reply("{\"p\":", "tool_calls")).is_some());
        assert!(failure(&reply("", "tool_calls")).is_none() && failure(&reply("{}", "tool_calls")).is_none());
        // the token limit cut it: the answer stands without the call and says why it stopped
        let cut = reply("{\"p\":", "length");
        assert!(failure(&cut).is_none());
        let a = openai_to_anthropic(&cut, "m");
        assert_eq!((&a["content"], &a["stop_reason"]), (&json!([]), &json!("max_tokens")));
    }
}
