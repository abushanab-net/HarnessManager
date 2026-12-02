//! What of a request's or a session's text may leave this computer for a phone: the same text, with every value that
//! looks like a credential masked as `[hidden]`. The desktop keeps the text as stored; a phone (Summaries is enough,
//! and the hub mailbox's snapshot carries the same answers) gets it through `redact` only. Masked:
//! - the value after a known key prefix (`sk-`, `sk-ant-`, `ghp_`, `AIza`, ...);
//! - the whole value of `NAME=value` and of `--name value` (quoted or not, any characters) when the name holds token,
//!   secret, password, passwd, apikey, api_key, api-key, auth (not author), credential or private;
//! - the credential of an `Authorization:` header, and the word after `Bearer` or `Basic` when it is token-shaped;
//! - a token of 32 characters or more mixing upper case, lower case and digits;
//! - what follows `hrm ring enter`, `hrm computers keys enter` and `hrm key set <name>`, to the end of that command.
//!
//! It works on whole characters only (any text, any script), and redacting twice changes nothing more.

const MASK: &str = "[hidden]";

/// Prefixes that start a credential, with the fewest characters that must follow for it to count.
const PREFIXES: &[(&str, usize)] = &[
    ("sk-ant-", 8), ("sk-proj-", 8), ("sk-or-", 8), ("sk-", 16), ("ghp_", 16), ("gho_", 16), ("ghu_", 16), ("ghs_", 16), ("ghr_", 16),
    ("github_pat_", 16), ("glpat-", 16), ("AIza", 20), ("xoxb-", 8), ("xoxp-", 8), ("xoxa-", 8), ("xoxs-", 8), ("AKIA", 16), ("hf_", 16), ("rk_live_", 8), ("sk_live_", 8),
];

/// A name that says its value is secret: `OPENAI_API_KEY`, `--token`, `x-api-key`, `DB_PASSWORD`, `PHPSESSID`; not
/// `--key` or `--side`.
fn secret_name(name: &str) -> bool {
    let n = name.trim_start_matches(['-', '$', '{', '"', '\'']).to_ascii_lowercase();
    let n = n.strip_prefix("env:").unwrap_or(&n);
    ["token", "secret", "password", "passwd", "apikey", "api_key", "api-key", "credential", "private", "cookie", "session"].iter().any(|w| n.contains(w))
        || (n.contains("auth") && (!n.contains("author") || n.contains("authoriz")))
        || n == "sid" || ["sessid", "_sid", "-sid", ".sid"].iter().any(|e| n.ends_with(e))
}

/// A header whose value is secret: a secret name, or one that holds `key` (`X-Api-Key`, `X-Auth-Token`, `Cookie`).
fn secret_header(name: &str) -> bool { secret_name(name) || name.to_ascii_lowercase().contains("key") }

/// A cookie header (`Cookie`, `Set-Cookie`): every value it carries is masked.
fn cookie_header(name: &str) -> bool { name.trim_start_matches(['"', '\'']).to_ascii_lowercase().ends_with("cookie") }

fn name_char(c: char) -> bool { c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') }
/// What a key or token is made of.
fn key_char(c: char) -> bool { c.is_ascii_alphanumeric() || matches!(c, '_' | '-') }
fn quote(c: char) -> bool { matches!(c, '"' | '\'') }

/// A value masked inside the quotes, `;` and `)` around it, so the command still reads as one: a quoted value ends at
/// its closing quote, and what follows that stays. Nothing to hide in an empty one.
fn masked(v: &str) -> String {
    let lead = v.len() - v.trim_start_matches(quote).len();
    let body = &v[lead..];
    let end = match v[..lead].chars().last() {
        Some(q) => body.find(q).unwrap_or(body.len()),
        None => body.trim_end_matches(|c: char| quote(c) || matches!(c, ';' | ')')).len(),
    };
    if end == 0 { return v.to_string(); }
    format!("{}{MASK}{}", &v[..lead], &body[end..])
}

/// The quote a masked value opened and did not close (its words go on to that quote).
fn opens(v: &str) -> Option<char> {
    let q = v.chars().next().filter(|c| quote(*c))?;
    (v.chars().filter(|c| *c == q).count() == 1).then_some(q)
}

/// Token-shaped: what a `Bearer` or `Basic` credential looks like, not a word of prose (`basic Markdown`): 16
/// characters or more of a token's, with a digit or one of `+ / = _ -`.
fn token_shaped(w: &str) -> bool {
    let w = w.trim_matches(|c: char| quote(c) || matches!(c, ';' | ')' | ','));
    w.chars().count() >= 16 && w.chars().all(|c| c.is_ascii_alphanumeric() || "._~+/=-".contains(c)) && w.chars().any(|c| c.is_ascii_digit() || "+/=_-".contains(c))
}

/// One whitespace-free word with its credentials masked, and the quote a masked value left open.
fn word(w: &str) -> (String, Option<char>) {
    let cs: Vec<(usize, char)> = w.char_indices().collect();
    let at = |k: usize| cs.get(k).map_or(w.len(), |c| c.0);
    let mut out = String::with_capacity(w.len());
    let mut k = 0;
    while k < cs.len() {
        let (i, ch) = cs[k];
        // `name=value`, and a header written `Name:value`: the name is the run of name characters just before
        let header = ch == ':' && !w[i..].starts_with("://");
        if ch == '=' || header {
            let mut j = k;
            while j > 0 && name_char(cs[j - 1].1) { j -= 1; }
            let name = &w[at(j)..i];
            if if header { secret_header(name) } else { secret_name(name) } {
                // a quoted value runs to its closing quote; else an assignment's ends at `;`, `&` or a quote (what
                // follows it is the command's), a header's at a quote (a cookie carries `;` and `=` in its values)
                let e = match cs.get(k + 1).map(|c| c.1).filter(|c| quote(*c)) {
                    Some(q) => cs[k + 2..].iter().position(|c| c.1 == q).map_or(cs.len(), |p| k + 3 + p),
                    None => cs[k + 1..].iter().position(|c| quote(c.1) || (!header && matches!(c.1, ';' | '&'))).map_or(cs.len(), |p| k + 1 + p),
                };
                let v = &w[at(k + 1)..at(e)];
                out.push(ch);
                out.push_str(&masked(v));
                if e == cs.len() { if let Some(q) = opens(v) { return (out, Some(q)); } }
                k = e;
                continue;
            }
        }
        if k == 0 || !cs[k - 1].1.is_ascii_alphanumeric() {
            let rest = &w[i..];
            if let Some((p, min)) = PREFIXES.iter().find(|(p, _)| rest.starts_with(p)) {
                let skip = p.chars().count();
                let len = cs[k + skip..].iter().take_while(|c| key_char(c.1)).count();
                if len >= *min {
                    out.push_str(p);
                    out.push_str(MASK);
                    k += skip + len;
                    continue;
                }
            }
            // a long token, with base64's padding at its end; a secret's `NAME=` is the name rule's, below
            let name = cs[k..].iter().take_while(|c| name_char(c.1)).count();
            let named = cs.get(k + name).is_some_and(|c| c.1 == '=') && secret_name(&w[i..at(k + name)]);
            let len = if named { 0 } else { cs[k..].iter().take_while(|c| key_char(c.1) || c.1 == '+').count() };
            let run = &w[i..at(k + len)];
            if len >= 32 && run.contains(|c: char| c.is_ascii_uppercase()) && run.contains(|c: char| c.is_ascii_lowercase()) && run.contains(|c: char| c.is_ascii_digit()) {
                let pad = cs[k + len..].iter().take_while(|c| c.1 == '=').count();
                // padding ends the word (or its quote): `run=value` is a name and its value, never a token
                if pad == 0 || cs.get(k + len + pad).is_none_or(|c| quote(c.1) || matches!(c.1, ';' | ')' | ',')) {
                    out.push_str(MASK);
                    k += len + pad;
                    continue;
                }
            }
        }
        out.push(ch);
        k += 1;
    }
    (out, None)
}

/// What the next words are, after the one just read.
#[derive(Clone, Copy, PartialEq)]
enum Hide {
    No,
    /// The next word is a secret: `--token x`, `x-api-key: x`, `Authorization: Bearer x`.
    Next,
    /// The next word, when it is token-shaped (after `Bearer` or `Basic`, which prose uses too).
    NextToken,
    /// A cookie header's values: each word goes, and the next one too while this one ends with `;`.
    Cookie,
    /// After `Authorization:`: a scheme word stays and the one after it goes, or the next word goes.
    Scheme,
    /// One word stays (`hrm key set <name>`), the rest of the command goes.
    ThenRest,
    /// Everything up to the end of the command (`&&`, `||`, `|`, `;`): a key typed in groups is several words.
    Rest,
    /// The words of a quoted secret, up to its closing quote.
    Quoted(char),
}

/// `s` as a phone may see it: every credential-looking value masked, everything else as it was. A mask can make a
/// new shape (`--token&x=y` loses its `=`), so it runs again until nothing more changes: redacting twice is once.
pub(crate) fn redact(s: &str) -> String {
    let mut now = once(s);
    for _ in 0..8 {
        let again = once(&now);
        if again == now { break; }
        now = again;
    }
    now
}

/// One reading of `s`, word by word.
fn once(s: &str) -> String {
    let bare = |w: &str| w.trim_matches(|c: char| quote(c) || matches!(c, '`' | '(' | ')' | ';')).to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let (mut seen, mut hide) = (Vec::<String>::new(), Hide::No);
    let mut rest = s;
    while !rest.is_empty() {
        let after = rest.trim_start();
        out.push_str(&rest[..rest.len() - after.len()]);
        let w = &after[..after.find(char::is_whitespace).unwrap_or(after.len())];
        rest = &after[w.len()..];
        if w.is_empty() { continue; }
        let b = bare(w);
        let ends_command = matches!(w, "&&" | "||" | "|" | ";");
        // a secret word: masked, and a quote it opens carries the masking on
        let secret = |out: &mut String| -> Hide { out.push_str(&masked(w)); opens(w).map_or(Hide::No, Hide::Quoted) };
        match hide {
            Hide::Quoted(q) => match w.find(q) {
                // the closing quote: what is before it goes, what follows it is read as any word
                Some(pos) => {
                    if pos > 0 { out.push_str(MASK); }
                    out.push(q);
                    let (tail, open) = word(&w[pos + q.len_utf8()..]);
                    out.push_str(&tail);
                    hide = open.map_or(Hide::No, Hide::Quoted);
                    continue;
                }
                None => { out.push_str(MASK); continue; }
            },
            Hide::Next if !ends_command => { hide = secret(&mut out); continue; }
            Hide::NextToken if token_shaped(w) => { hide = secret(&mut out); continue; }
            Hide::Cookie if !ends_command => {
                out.push_str(&masked(w));
                hide = if w.trim_end_matches(quote).ends_with(';') { Hide::Cookie } else { opens(w).map_or(Hide::No, Hide::Quoted) };
                continue;
            }
            Hide::Scheme if !ends_command => {
                if matches!(b.as_str(), "bearer" | "basic" | "token" | "digest" | "negotiate") { out.push_str(w); hide = Hide::Next; } else { hide = secret(&mut out); }
                continue;
            }
            Hide::ThenRest if !ends_command => { out.push_str(w); hide = Hide::Rest; continue; }
            Hide::Rest if !ends_command => { out.push_str(&masked(w)); if w.ends_with(';') { hide = Hide::No; } continue; }
            _ => {}
        }
        let (masked_word, open) = word(w);
        out.push_str(&masked_word);
        let prev = |n: usize| seen.len().checked_sub(n).map(|j| seen[j].clone()).unwrap_or_default();
        let hrm = |n: usize| prev(n).trim_end_matches(".exe").ends_with("hrm");
        hide = if let Some(q) = open {
            Hide::Quoted(q)
        } else if b == "enter" && ((prev(1) == "ring" && hrm(2)) || (prev(1) == "keys" && prev(2) == "computers" && hrm(3))) {
            Hide::Rest
        } else if b == "set" && prev(1) == "key" && hrm(2) {
            Hide::ThenRest
        } else if b == "authorization:" {
            Hide::Scheme
        } else if matches!(b.as_str(), "bearer" | "basic") {
            Hide::NextToken
        } else if b.ends_with(':') && cookie_header(b.trim_end_matches(':')) {
            Hide::Cookie
        } else if (b.ends_with(':') && secret_header(b.trim_end_matches(':'))) || (b.starts_with('-') && !b.contains('=') && secret_name(&b)) {
            Hide::Next
        } else {
            Hide::No
        };
        if ends_command { seen.clear(); } else { seen.push(b); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn credentials_are_masked_and_the_rest_of_the_command_stays() {
        let cases = [
            ("hrm ring enter ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23-4567", "hrm ring enter [hidden]"),
            ("hrm computers keys enter \"abcd efgh\" && hrm computers keys status", "hrm computers keys enter \"[hidden] [hidden]\" && hrm computers keys status"),
            ("hrm.exe ring enter ABCD EFGH IJKL; echo done", "hrm.exe ring enter [hidden] [hidden] [hidden]; echo done"),
            ("hrm key set work sk-live-value", "hrm key set work [hidden]"),
            ("OPENAI_API_KEY=sk-proj-abcdefghijklmnop npm test", "OPENAI_API_KEY=[hidden] npm test"),
            ("export GITHUB_TOKEN=abc123; git push", "export GITHUB_TOKEN=[hidden]; git push"),
            // a quoted value with no known prefix, plain lowercase hex: all of it
            ("DB_PASSWORD='0123456789abcdef0123456789abcdef' psql", "DB_PASSWORD='[hidden]' psql"),
            ("SECRET=\"two words\" run", "SECRET=\"[hidden] [hidden]\" run"),
            ("curl -H 'Authorization: Bearer abc.def.ghi' https://x.io/a?api_key=zz&page=2", "curl -H 'Authorization: Bearer [hidden]' https://x.io/a?api_key=[hidden]&page=2"),
            ("curl -H \"Authorization: tok123\" x", "curl -H \"Authorization: [hidden]\" x"),
            ("curl -H \"x-api-key: sk-ant-api03-abcdefgh\" https://api.anthropic.com", "curl -H \"x-api-key: [hidden]\" https://api.anthropic.com"),
            ("gh auth login --with-token ghp_abcdefghijklmnopqrstuvwxyz0123", "gh auth login --with-token [hidden]"),
            ("echo ghp_abcdefghijklmnopqrstuvwxyz0123 | gh", "echo ghp_[hidden] | gh"),
            ("tool --api-key=AIzaSyA1234567890abcdefghijk run", "tool --api-key=[hidden] run"),
            ("deploy --password hunter2", "deploy --password [hidden]"),
            ("use Q2xhdWRlQ29kZUhhcm5lc3NNYW5hZ2VyMTIzNDU2 here", "use [hidden] here"),
            ("curl -H Basic dXNlcjpwYXNzd29yZDEyMw== y", "curl -H Basic [hidden] y"),
            ("PRIVATE_KEY=-----BEGIN x", "PRIVATE_KEY=[hidden] x"),
            ("curl -H 'Cookie: sid=abc; theme=dark' https://x.io", "curl -H 'Cookie: [hidden]; [hidden]' https://x.io"),
            ("curl -H Set-Cookie:SESSIONID=xyz;Path=/ x", "curl -H Set-Cookie:[hidden] x"),
            ("curl -H X-Api-Key:abc123 x", "curl -H X-Api-Key:[hidden] x"),
            ("curl -H \"X-Auth-Token: abc\" x", "curl -H \"X-Auth-Token: [hidden]\" x"),
            ("PHPSESSID=abc123 session_id=s1 run", "PHPSESSID=[hidden] session_id=[hidden] run"),
            ("TOKEN=abc;pwd", "TOKEN=[hidden];pwd"),
            ("TOKEN='a;b';pwd", "TOKEN='[hidden]';pwd"),
            ("Bearer dGhpcyBpcyBhIHRva2Vu=", "Bearer [hidden]"),
        ];
        for (text, want) in cases { assert_eq!(redact(text), want, "{text}"); }
    }

    #[test]
    fn ordinary_commands_and_prose_are_left_as_they_are() {
        for text in ["cargo test --workspace", "git show 4f2a9c1e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a39", "rm -rf target/debug/build", "notes.txt",
            "pip install scikit-learn sk-video", "D:\\Projects\\abushanab-net\\HarnessManager\\crates\\core\\src\\companion\\redact.rs", "npm run build -- --mode=production",
            "Which colour?", "git commit -m \"Keep the monkey keyboard\"", "sort --key 2 data.txt", "Use the basic layout or the bearer of bad news",
            "git log --author alice", "Write it in basic Markdown", "a basic token-free answer", "--side left", "https://x.io/a?b=1", "sha256sum 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  file"] {
            assert_eq!(redact(text), text);
        }
    }

    /// Any text, in any script, with separators of any width: never a panic, and redacting twice changes nothing more.
    #[test]
    fn any_text_redacts_without_a_panic_and_twice_is_once() {
        let pieces = ["=", "&", "?", "'", "\"", " ", "\u{3000}", "\u{2028}", "é", "名前", "🔑", "TOKEN", "--token", "Bearer", "Authorization:", "sk-", "ghp_",
            "hrm", "ring", "enter", "key", "set", "a", "Z9", "abcdefghijklmnopqrstuvwxyzABCDEF0123456789", ";", "&&", "\u{a0}", "＝", "؟", ":", "Cookie:", "X-Api-Key:", "sid", "://", "Basic"];
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        for _ in 0..5000 {
            let n = (next() % 24) as usize;
            let s: String = (0..n).map(|_| pieces[(next() % pieces.len() as u64) as usize]).collect();
            let once = redact(&s);
            assert_eq!(redact(&once), once, "{s:?}");
        }
        for s in ["TOKEN=é", "x?token=名前&y", "TOKEN='🔑", "--token\u{3000}secret", "Authorization:\u{2028}Bearer", "é=", "名=値"] {
            let once = redact(s);
            assert_eq!(redact(&once), once, "{s:?}");
        }
    }
}
