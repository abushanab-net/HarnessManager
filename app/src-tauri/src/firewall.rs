//! Windows Firewall and the pairing ports. Windows asks once, the first time the app listens, and the answer is often
//! "Public only" (or a dismissed prompt), so a phone or a computer on the home network, which Windows calls Private,
//! is refused without a word. `check` reads, without elevation, whether this program may take inbound connections on
//! the network the phone is offered first; `allow` adds one inbound allow rule for this program on Private networks
//! through one UAC prompt, only when the owner presses the button. Never Public, never another program's rules.
//! Elsewhere than Windows nothing is checked.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::{json, Value};

/// A check is kept this long: reading the rules takes a second or two.
#[cfg_attr(not(windows), allow(dead_code))]
const KEPT: Duration = Duration::from_secs(300);
#[cfg_attr(not(windows), allow(dead_code))]
static LAST: Mutex<Option<(Instant, Value)>> = Mutex::new(None);

#[cfg_attr(not(windows), allow(dead_code))]
fn each<'a>(q: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    // PowerShell writes a list of one as the item itself
    let v = &q[k];
    v.as_array().map(|a| a.iter().collect::<Vec<_>>()).unwrap_or_else(|| if v.is_object() { vec![v] } else { vec![] }).into_iter()
}

/// The decision from what Windows says: `rules` for this program (`{action, profile}`, the profile as flags: 0 any,
/// 1 domain, 2 private, 4 public), the connected networks (`profiles`: `{alias, category}`), the firewall profiles
/// that are on (`firewall`: `{name, enabled}`), and `iface`, the interface of the address offered first.
/// `{blocked, profile?, reason?: "block_rule"|"no_rule", fixable?}`; fixable only on a Private network.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn verdict(q: &Value, iface: Option<&str>) -> Value {
    let Some(category) = iface.and_then(|i| each(q, "profiles").find(|p| p["alias"] == i)).and_then(|p| p["category"].as_str()) else { return json!({"blocked": false}) };
    let (profile, bit) = match category { "Private" => ("Private", 2), "Public" => ("Public", 4), _ => ("Domain", 1) };
    if each(q, "firewall").any(|f| f["name"] == profile && f["enabled"] == "False") { return json!({"blocked": false, "profile": profile}); }
    let covers = |r: &Value| { let p = r["profile"].as_i64().unwrap_or(0); p == 0 || p & bit != 0 };
    let has = |action: &str| each(q, "rules").any(|r| r["action"] == action && covers(r));
    let reason = if has("Block") { "block_rule" } else if !has("Allow") { "no_rule" } else { return json!({"blocked": false, "profile": profile}) };
    json!({"blocked": true, "profile": profile, "reason": reason, "fixable": profile == "Private"})
}

/// Whether inbound connections to this app are likely refused on the network a phone is offered first; kept
/// `KEPT` unless `fresh`.
pub fn check(fresh: bool) -> Result<Value> {
    #[cfg(not(windows))]
    { let _ = fresh; Ok(json!({"blocked": false})) }
    #[cfg(windows)]
    {
        if !fresh {
            if let Some((at, v)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { if at.elapsed() < KEPT { return Ok(v.clone()); } }
        }
        let q: Value = serde_json::from_str(win::run(&win::check_script(&std::env::current_exe()?), false)?.trim())?;
        let p = hrm_core::sync::peer::pairing::lan_addresses(&hrm_core::sync::peer::pairing::interfaces());
        let v = verdict(&q, p.first().map(|(name, _)| name.as_str()));
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), v.clone()));
        Ok(v)
    }
}

/// Allow this program's inbound connections on Private networks (one UAC prompt), then check again.
pub fn allow() -> Result<Value> {
    #[cfg(not(windows))]
    { anyhow::bail!("only Windows needs this") }
    #[cfg(windows)]
    {
        win::run(&win::allow_script(&std::env::current_exe()?), true)?;
        check(true)
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::process::CommandExt;
    use std::path::Path;

    use anyhow::{bail, Result};
    use base64::Engine;

    /// PowerShell's own encoding of a script: UTF-16LE, base64. No quoting can go wrong on the way.
    fn encoded(script: &str) -> String { base64::engine::general_purpose::STANDARD.encode(script.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()) }

    /// PowerShell ends a quoted string at any of its five single quotes: each one is doubled to stay inside it.
    pub fn quoted(p: &Path) -> String {
        let s: String = p.display().to_string().chars().flat_map(|c| if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') { vec![c, c] } else { vec![c] }).collect();
        format!("'{s}'")
    }

    /// This program's enabled inbound rules, the connected networks and the firewall profiles on, as JSON.
    pub fn check_script(exe: &Path) -> String {
        format!(r#"$exe = {}
$r = @(Get-NetFirewallApplicationFilter -Program $exe -ErrorAction SilentlyContinue | Get-NetFirewallRule -ErrorAction SilentlyContinue | Where-Object {{ "$($_.Direction)" -eq 'Inbound' -and "$($_.Enabled)" -eq 'True' }} | ForEach-Object {{ @{{ action = "$($_.Action)"; profile = [int]$_.Profile }} }})
$p = @(Get-NetConnectionProfile -ErrorAction SilentlyContinue | ForEach-Object {{ @{{ alias = $_.InterfaceAlias; category = "$($_.NetworkCategory)" }} }})
$f = @(Get-NetFirewallProfile -PolicyStore ActiveStore -ErrorAction SilentlyContinue | ForEach-Object {{ @{{ name = "$($_.Name)"; enabled = "$($_.Enabled)" }} }})
@{{ rules = $r; profiles = $p; firewall = $f }} | ConvertTo-Json -Depth 4 -Compress"#, quoted(exe))
    }

    /// Run elevated: this program's inbound block rules stop covering Private (a rule on Private alone is turned
    /// off), and an allow rule for it on Private is added unless one is there.
    pub fn allow_script(exe: &Path) -> String {
        format!(r#"$ErrorActionPreference = 'Stop'
$exe = {}
try {{
  $mine = @(Get-NetFirewallApplicationFilter -Program $exe -ErrorAction SilentlyContinue | Get-NetFirewallRule | Where-Object {{ "$($_.Direction)" -eq 'Inbound' -and "$($_.Enabled)" -eq 'True' }})
  foreach ($r in @($mine | Where-Object {{ "$($_.Action)" -eq 'Block' }})) {{
    $n = [int]$r.Profile; if ($n -eq 0) {{ $n = 7 }}
    if (-not ($n -band 2)) {{ continue }}
    $keep = @(); if ($n -band 1) {{ $keep += 'Domain' }}; if ($n -band 4) {{ $keep += 'Public' }}
    if ($keep.Count) {{ $r | Set-NetFirewallRule -Profile $keep }} else {{ $r | Disable-NetFirewallRule }}
  }}
  if (-not @($mine | Where-Object {{ "$($_.Action)" -eq 'Allow' -and ([int]$_.Profile -eq 0 -or ([int]$_.Profile -band 2)) }}).Count) {{
    New-NetFirewallRule -DisplayName 'Harness Manager (private network)' -Description 'Lets your phone and your other computers reach Harness Manager on private networks.' -Direction Inbound -Action Allow -Program $exe -Profile Private | Out-Null
  }}
  exit 0
}} catch {{ exit 1 }}"#, quoted(exe))
    }

    /// `script` in a hidden PowerShell; `elevated` goes through one UAC prompt. Its output.
    pub fn run(script: &str, elevated: bool) -> Result<String> {
        let script = if elevated {
            format!("try {{ $p = Start-Process -FilePath powershell -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand','{}'; exit $p.ExitCode }} catch {{ exit 1223 }}", encoded(script))
        } else { script.to_string() };
        // Windows PowerShell writes to a pipe in the computer's old code page, which has no letter for many a network's name
        let script = format!("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n{script}");
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded(&script)]).creation_flags(0x0800_0000).output()?;
        match out.status.code() {
            Some(0) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
            Some(1223) => bail!("Windows did not get your permission, so nothing changed"),
            c => bail!("Windows Firewall did not take the change ({}): {}", c.map_or("stopped".into(), |c| format!("exit {c}")), String::from_utf8_lossy(&out.stderr).trim()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::verdict;

    fn q(rules: serde_json::Value) -> serde_json::Value {
        json!({"rules": rules, "profiles": [{"alias": "Pangolin", "category": "Public"}, {"alias": "Ethernet 2", "category": "Private"}],
            "firewall": [{"name": "Domain", "enabled": "True"}, {"name": "Private", "enabled": "True"}, {"name": "Public", "enabled": "True"}]})
    }

    /// The owner's case: Windows asked once and the answer allowed Public only; the home network is Private.
    #[test]
    fn allowed_on_public_only_is_blocked_on_the_private_home_network_and_fixable() {
        let v = verdict(&q(json!([{"action": "Allow", "profile": 4}, {"action": "Allow", "profile": 4}])), Some("Ethernet 2"));
        assert_eq!(v, json!({"blocked": true, "profile": "Private", "reason": "no_rule", "fixable": true}));
        // on the VPN, which Windows calls Public, that rule does let it in
        assert_eq!(verdict(&q(json!([{"action": "Allow", "profile": 4}])), Some("Pangolin"))["blocked"], false);
    }

    #[test]
    fn an_allow_rule_for_private_or_any_lets_it_in_and_a_block_rule_wins() {
        assert_eq!(verdict(&q(json!([{"action": "Allow", "profile": 2}])), Some("Ethernet 2")), json!({"blocked": false, "profile": "Private"}));
        assert_eq!(verdict(&q(json!({"action": "Allow", "profile": 0})), Some("Ethernet 2"))["blocked"], false, "a list of one, as PowerShell writes it");
        assert_eq!(verdict(&q(json!([{"action": "Allow", "profile": 2}, {"action": "Block", "profile": 3}])), Some("Ethernet 2"))["reason"], "block_rule");
        // no rule at all on a Public network: blocked, and the button is not offered (it never allows Public)
        assert_eq!(verdict(&q(json!([])), Some("Pangolin")), json!({"blocked": true, "profile": "Public", "reason": "no_rule", "fixable": false}));
    }

    #[cfg(windows)]
    #[test]
    fn a_networks_name_arrives_in_any_script() {
        assert_eq!(super::win::run("'B\u{fc}ro \u{634}\u{628}\u{643}\u{629}'", false).unwrap().trim(), "B\u{fc}ro \u{634}\u{628}\u{643}\u{629}");
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_with_any_apostrophe_is_one_string() {
        let exe = "C:\\Users\\O\u{2019}Neil\\it's \u{2018}here\u{201B}\u{201A}\\app.exe";
        assert_eq!(super::win::run(&super::win::quoted(std::path::Path::new(exe)), false).unwrap().trim(), exe);
    }

    #[test]
    fn nothing_is_said_when_the_firewall_is_off_or_the_network_is_unknown() {
        let mut off = q(json!([]));
        off["firewall"][1]["enabled"] = json!("False");
        assert_eq!(verdict(&off, Some("Ethernet 2"))["blocked"], false);
        assert_eq!(verdict(&q(json!([])), Some("Wi-Fi"))["blocked"], false, "an interface Windows lists no network for");
        assert_eq!(verdict(&q(json!([])), None)["blocked"], false, "no LAN address offered");
    }
}
