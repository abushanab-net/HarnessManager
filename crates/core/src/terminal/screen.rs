//! What a tool's screen says, read before a key is typed into it for somebody who does not see it. Grok is the one
//! tool answered this way: its hooks can refuse a tool call and cannot approve one, and they cannot wake it.
//! Pure functions on the rows of a screen, so they are tested on every system; the terminal itself is Windows'.

/// The labels that approve one call and nothing wider, and the ones that refuse one, as Grok 1.0.116 draws them.
/// "Always allow", "don't ask again" and "during this session" are never among them.
const ALLOW: [&str; 4] = ["Yes", "Yes, proceed", "Yes, allow once", "Yes, send once"];
const DENY: [&str; 4] = ["No", "No, reject", "No, reject (type to add feedback)", "No, and tell Grok what to do differently"];

/// A row without the frame around it.
fn bare(row: &str) -> &str { row.trim_matches(|c: char| c.is_whitespace() || ('\u{2500}'..='\u{257f}').contains(&c)) }

/// Only what is said: no space, no frame. A long command is broken over rows wherever the width ends.
fn dense(s: &str) -> String { s.chars().filter(|c| !c.is_whitespace() && !('\u{2500}'..='\u{257f}').contains(c)).collect() }

/// `3 (•) Yes, proceed` as `(3, "Yes, proceed")`.
fn option(row: &str) -> Option<(char, &str)> {
    let row = bare(row);
    let digit = row.chars().next().filter(char::is_ascii_digit)?;
    let rest = row[1..].trim_start().strip_prefix('(')?;
    let (mark, label) = rest.split_once(')')?;
    (mark.chars().count() == 1).then_some((digit, label.trim()))
}

/// Whether the screen asks for permission for the call that says `about` (its command, file or tool name).
pub fn asks(rows: &[String], about: &str) -> bool { key(rows, true, about).is_some() && key(rows, false, about).is_some() }

/// The key that approves (`allow`) or refuses, once, the call the screen asks about. None unless the whole of `about`
/// stands above the options: a call cut short on the screen, or another one, is answered by who sees it.
pub fn key(rows: &[String], allow: bool, about: &str) -> Option<char> {
    let first = rows.iter().position(|r| option(r).is_some())?;
    let about = dense(about);
    // the prompt is drawn under the conversation, which may name the same command: only the rows of the prompt count
    let top = rows[..first].iter().rposition(|r| bare(r).is_empty() && !r.contains('│')).map(|i| i + 1).unwrap_or(0);
    if about.is_empty() || !dense(&rows[top..first].join("")).contains(&about) { return None; }
    let labels: &[&str] = if allow { &ALLOW } else { &DENY };
    let mut found = rows[first..].iter().filter_map(|r| option(r)).filter(|(_, l)| labels.contains(l)).map(|(k, _)| k);
    let k = found.next()?;
    found.next().is_none().then_some(k)
}

/// Whether the tool waits at its prompt with nothing typed there: the row of keys under it names the prompt's own,
/// and not Enter to send, which shows once there is text of the user's.
pub fn at_empty_prompt(rows: &[String]) -> bool {
    let Some(last) = rows.iter().rev().find(|r| !r.trim().is_empty()) else { return false };
    let prompt = rows.iter().any(|r| bare(r).starts_with('>') && r.contains('│'));
    prompt && !last.contains("Enter:send") && !rows.iter().any(|r| option(r).is_some()) && !rows.iter().any(|r| r.contains("[stop]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(s: &str) -> Vec<String> { s.lines().map(String::from).collect() }

    /// As Grok 1.0.116 drew it on 26 Dec 2026.
    const ASKS: &str = "\
     ♦ Running New-Item other.txt

  │
  │  >  say hello
  │  │ New-Item made-by-grok.txt
  │  ← widen scope · e edit pattern
  │
  │  1 (○) Always allow: New-Item made-by-grok.txt
  │  3 (•) Yes, proceed
  │  4 (○) No, reject (type to add feedback)
  │  5 (○) Never allow: New-Item made-by-grok.txt
  │    (○) Yes, and don't ask again for anything (always-approve mode)
  │
  1/5:select  │  Tab:next option  │  Ctrl+c:cancel";

    #[test]
    fn the_key_is_the_one_beside_yes_or_no_once_and_only_for_the_call_on_the_screen() {
        let r = rows(ASKS);
        assert_eq!((key(&r, true, "New-Item made-by-grok.txt"), key(&r, false, "New-Item made-by-grok.txt")), (Some('3'), Some('4')));
        assert!(asks(&r, "New-Item made-by-grok.txt"));
        assert_eq!(key(&r, true, "New-Item other.txt"), None, "another call, which only the conversation names");
        assert_eq!(key(&r, true, "New-Item made-by-grok.txt; rm x"), None, "the screen does not show all of it");
        assert_eq!(key(&r, true, ""), None);
        // the numbers of an edit's prompt differ, and its wider choice is never taken
        let edit = rows("  │  Edit src/a.rs\n  │\n  │  1 (○) Yes, allow all edits during this session\n  │  2 (•) Yes\n  │  3 (○) No, and tell Grok what to do differently\n");
        assert_eq!((key(&edit, true, "src/a.rs"), key(&edit, false, "src/a.rs")), (Some('2'), Some('3')));
        let wider = rows("  │  cargo test\n  │  1 (•) Yes, and don't ask again for anything (always-approve mode)\n  │  2 (○) No\n");
        assert_eq!(key(&wider, true, "cargo test"), None);
        // a long command goes on in the next row
        let long = rows("  │  │ cargo test --workspace --all-tar\n  │  │ gets -- --nocapture\n  │  1 (•) Yes, proceed\n  │  2 (○) No\n");
        assert_eq!(key(&long, true, "cargo test --workspace --all-targets -- --nocapture"), Some('1'));
    }

    #[test]
    fn a_message_is_typed_only_at_an_empty_prompt() {
        let at = |typed: &str, keys: &str| at_empty_prompt(&rows(&format!("     All done.\n  ┌────┐\n  │ > {typed}   │\n  └────┘\n  {keys}\n")));
        assert!(at("", "Shift+Tab:mode  │  Ctrl+x:shortcuts"));
        assert!(at("a suggestion of Grok's", "Tab/→:accept suggestion  │  Shift+Tab:mode"));
        assert!(!at("half a sentence", "Enter:send  │  Alt+Enter:newline  │  Shift+Tab:mode"), "the user is writing");
        assert!(!at_empty_prompt(&rows(ASKS)), "a prompt for permission is open");
        assert!(!at_empty_prompt(&rows("    ♦ say hello… 8.6s     10.0s [stop]\n  │ >   │\n  Shift+Tab:mode")), "it works");
        assert!(!at_empty_prompt(&[]));
    }
}
