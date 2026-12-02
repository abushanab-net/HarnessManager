//! What of a request's text may leave this computer for a phone: the same text, with every value that looks like a
//! credential masked. A permission's command is stored verbatim for the desktop; a phone (Summaries is enough, and
//! the hub mailbox's snapshot carries the same answer) gets it through `redact` only. Masked: values after known key
//! prefixes (`sk-`, `sk-ant-`, `ghp_`, `AIza`, ...), long tokens that mix upper case, lower case and digits,
//! `NAME=value` and `--name value` where the name speaks of a key, token, secret, password or credential, what
//! follows `Bearer`, `Basic` or an `Authorization:` header, and the argument of `hrm ring enter`, `hrm computers keys
//! enter` and `hrm key set <name>`.

const MASK: &str = "[hidden]";

/// Prefixes that start a credential, with the fewest characters that must follow for it to count.
const PREFIXES: &[(&str, usize)] = &[
    ("sk-ant-", 8), ("sk-proj-", 8), ("sk-or-", 8), ("sk-", 16), ("ghp_", 16), ("gho_", 16), ("ghu_", 16), ("ghs_", 16), ("ghr_", 16),
    ("github_pat_", 16), ("glpat-", 16), ("AIza", 20), ("xoxb-", 8), ("xoxp-", 8), ("xoxa-", 8), ("xoxs-", 8), ("AKIA", 16), ("hf_", 16), ("rk_live_", 8), ("sk_live_", 8),
];

/// A name that says its value is secret: `OPENAI_API_KEY`, `--token`, `x-api-key`, `password`.
fn secret_name(name: &str) -> bool {
    let n = name.trim_start_matches(['-', '$', '{']).to_ascii_lowercase();
    let n = n.strip_prefix("env:").unwrap_or(&n);
    !n.is_empty() && (["key", "token", "secret", "passw", "pwd", "credential", "bearer", "cookie"].iter().any(|w| n.contains(w)) || n.ends_with("auth") || n == "authorization")
}

/// A character a credential is made of.
fn tokenish(c: char) -> bool { c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '=' | '.' | '~') }

/// The value of a `name=value` or `name:value` runs to the next separator.
fn value_end(s: &str, from: usize) -> usize { s[from..].find(|c: char| c.is_whitespace() || matches!(c, '&' | ';' | ',' | '"' | '\'' | ')' | '`')).map_or(s.len(), |i| from + i) }

/// One whitespace-free piece of the text, with its credentials masked.
fn word(w: &str) -> String {
    let mut out = String::with_capacity(w.len());
    let mut i = 0;
    while i < w.len() {
        let rest = &w[i..];
        let boundary = i == 0 || !w[..i].ends_with(|c: char| c.is_ascii_alphanumeric());
        // `name=value`: the name is the run of name characters just before the `=`
        if rest.starts_with('=') {
            let name_start = w[..i].rfind(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '$' | '{'))).map_or(0, |p| p + 1);
            let end = value_end(w, i + 1);
            if end > i + 1 && secret_name(&w[name_start..i]) {
                out.push('=');
                out.push_str(MASK);
                i = end;
                continue;
            }
        }
        if boundary {
            if let Some((p, min)) = PREFIXES.iter().find(|(p, _)| rest.starts_with(p)) {
                let len = rest[p.len()..].find(|c: char| !tokenish(c)).unwrap_or(rest.len() - p.len());
                if len >= *min {
                    out.push_str(p);
                    out.push_str(MASK);
                    i += p.len() + len;
                    continue;
                }
            }
            // a long token: no `=` inside it (that is a `name=value`), only base64's padding at its end
            let body = rest.find(|c: char| c == '=' || !tokenish(c)).unwrap_or(rest.len());
            let after = rest[body..].trim_start_matches('=');
            let len = if after.starts_with(tokenish) { body } else { rest.len() - after.len() };
            let run = &rest[..len];
            if len >= 32 && run.contains(|c: char| c.is_ascii_uppercase()) && run.contains(|c: char| c.is_ascii_lowercase()) && run.contains(|c: char| c.is_ascii_digit()) {
                out.push_str(MASK);
                i += len;
                continue;
            }
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// What the next words are, after the one just read.
#[derive(Clone, Copy, PartialEq)]
enum Hide {
    No,
    /// This many words are a secret: `Bearer x`, `--token x`, `x-api-key: x`.
    Words(usize),
    /// One word stays (`hrm key set <name>`), the rest of the command goes.
    ThenRest,
    /// Everything up to the end of the command (`&&`, `||`, `|`, `;`): a key typed in groups is several words.
    Rest,
}

/// A secret word, masked inside the quotes and the `;` or `)` around it, so the command still reads as one.
fn masked(w: &str) -> String {
    let lead = w.len() - w.trim_start_matches(['"', '\'']).len();
    let body = &w[lead..];
    let tail = body.len() - body.trim_end_matches(['"', '\'', ';', ')']).len();
    format!("{}{MASK}{}", &w[..lead], &body[body.len() - tail..])
}

/// `s` as a phone may see it: every credential-looking value masked, everything else as it was.
pub(crate) fn redact(s: &str) -> String {
    let bare = |w: &str| w.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | ';')).to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let (mut seen, mut hide) = (Vec::<String>::new(), Hide::No);
    let mut rest = s;
    while !rest.is_empty() {
        let ws = rest.len() - rest.trim_start().len();
        out.push_str(&rest[..ws]);
        let after = &rest[ws..];
        let w = &after[..after.find(char::is_whitespace).unwrap_or(after.len())];
        rest = &after[w.len()..];
        if w.is_empty() { continue; }
        let b = bare(w);
        let ends_command = matches!(w, "&&" | "||" | "|" | ";");
        match hide {
            Hide::Words(n) if !ends_command => { out.push_str(&masked(w)); hide = if n > 1 { Hide::Words(n - 1) } else { Hide::No }; continue; }
            Hide::ThenRest if !ends_command => { out.push_str(w); hide = Hide::Rest; continue; }
            Hide::Rest if !ends_command => {
                out.push_str(&masked(w));
                if w.ends_with(';') { hide = Hide::No; }
                continue;
            }
            _ => hide = Hide::No,
        }
        out.push_str(&word(w));
        let prev = |n: usize| seen.len().checked_sub(n).map(|j| seen[j].clone()).unwrap_or_default();
        let hrm = |n: usize| { let p = prev(n); p.trim_end_matches(".exe").ends_with("hrm") };
        hide = if b == "enter" && ((prev(1) == "ring" && hrm(2)) || (prev(1) == "keys" && prev(2) == "computers" && hrm(3))) {
            Hide::Rest
        } else if b == "set" && prev(1) == "key" && hrm(2) {
            Hide::ThenRest
        } else if b == "authorization:" {
            Hide::Words(2)
        } else if matches!(b.as_str(), "bearer" | "basic") || (b.ends_with(':') && secret_name(b.trim_end_matches(':'))) || (b.starts_with('-') && !b.contains('=') && secret_name(&b)) {
            Hide::Words(1)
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
            ("curl -H 'Authorization: Bearer abc.def.ghi' https://x.io/a?api_key=zz&page=2", "curl -H 'Authorization: [hidden] [hidden]' https://x.io/a?api_key=[hidden]&page=2"),
            ("curl -H \"x-api-key: sk-ant-api03-abcdefgh\" https://api.anthropic.com", "curl -H \"x-api-key: [hidden]\" https://api.anthropic.com"),
            ("gh auth login --with-token ghp_abcdefghijklmnopqrstuvwxyz0123", "gh auth login --with-token [hidden]"),
            ("echo ghp_abcdefghijklmnopqrstuvwxyz0123 | gh", "echo ghp_[hidden] | gh"),
            ("tool --api-key=AIzaSyA1234567890abcdefghijk run", "tool --api-key=[hidden] run"),
            ("deploy --password hunter2", "deploy --password [hidden]"),
            ("use Q2xhdWRlQ29kZUhhcm5lc3NNYW5hZ2VyMTIzNDU2 here", "use [hidden] here"),
        ];
        for (text, want) in cases { assert_eq!(redact(text), want, "{text}"); }
    }

    #[test]
    fn ordinary_commands_and_paths_are_left_as_they_are() {
        for text in ["cargo test --workspace", "git show 4f2a9c1e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a39", "rm -rf target/debug/build", "notes.txt",
            "pip install scikit-learn sk-video", "D:\\Projects\\abushanab-net\\HarnessManager\\crates\\core\\src\\companion\\redact.rs", "npm run build -- --mode=production",
            "Which colour?", "git commit -m \"Keep the monkey keyboard\""] {
            assert_eq!(redact(text), text);
        }
    }
}
