//! Pairing a phone with a computer showing a code. As between two computers: SPAKE2 with the six digits as the
//! password and the two ids as the identities (the phone is A), then payloads sealed under the key both derived, the
//! phone's first. A phone that typed a wrong code cannot open what comes back, and the computer counts the failure
//! when it cannot open the phone's. Both sides show three words derived from the key, so the owner can see that the
//! phone on the screen is the one in their hand; the computer seals nothing back until the owner approves.

use anyhow::{anyhow, bail, Context, Result};
use chacha20poly1305::aead::Aead;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};

use crate::api::Grants;
use crate::{b64, random, unb64};

/// The phone's side, between its first message and the computer's answer.
pub struct Pairing {
    st: Spake2<Ed25519Group>,
}

/// The key both sides hold once the exchange is done.
pub struct Keyed {
    key: Vec<u8>,
}

/// Six digits; eight for the secret a hub invite carries beside the hub's own code.
fn check_code(code: &str) -> Result<&str> {
    let code = code.trim();
    if ![6, 8].contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_digit()) { bail!("the code is six digits"); }
    Ok(code)
}

impl Pairing {
    /// The phone (A) starts: its message, base64, goes to `POST /pair/phone/start` with its id.
    pub fn start(code: &str, phone_id: &str, desktop_id: &str) -> Result<(Pairing, String)> {
        let (st, msg) = Spake2::<Ed25519Group>::start_a(&Password::new(check_code(code)?.as_bytes()), &Identity::new(phone_id.as_bytes()), &Identity::new(desktop_id.as_bytes()));
        Ok((Pairing { st }, b64(&msg)))
    }

    /// The computer's answer in: the key. A wrong code still gives a key here; it shows when nothing opens.
    pub fn finish(self, their_msg: &str) -> Result<Keyed> {
        let key = self.st.finish(&unb64(their_msg)?).map_err(|_| anyhow!("the pairing exchange failed"))?;
        Ok(Keyed { key })
    }
}

/// The computer's side (B): the phone's message in, the key and the computer's message (base64) out.
pub fn answer(code: &str, phone_id: &str, desktop_id: &str, their_msg: &str) -> Result<(Keyed, String)> {
    let (st, msg) = Spake2::<Ed25519Group>::start_b(&Password::new(check_code(code)?.as_bytes()), &Identity::new(phone_id.as_bytes()), &Identity::new(desktop_id.as_bytes()));
    let key = st.finish(&unb64(their_msg)?).map_err(|_| anyhow!("the pairing exchange failed"))?;
    Ok((Keyed { key }, b64(&msg)))
}

impl Keyed {
    /// `nonce ++ ciphertext`, base64, of the value's JSON.
    pub fn seal<T: Serialize>(&self, v: &T) -> Result<String> {
        let nonce = random::<12>()?;
        let ct = ChaCha20Poly1305::new_from_slice(&self.key)?.encrypt(&Nonce::from(nonce), serde_json::to_vec(v)?.as_slice()).map_err(|_| anyhow!("seal"))?;
        Ok(b64(&[nonce.as_slice(), &ct].concat()))
    }

    /// What the other side sealed; fails as "the code did not match" when the keys differ.
    pub fn open<T: for<'de> Deserialize<'de>>(&self, s: &str) -> Result<T> {
        let b = unb64(s)?;
        if b.len() < 12 { bail!("short payload"); }
        let nonce = Nonce::from(<[u8; 12]>::try_from(&b[..12])?);
        let pt = ChaCha20Poly1305::new_from_slice(&self.key)?.decrypt(&nonce, &b[12..]).map_err(|_| anyhow!("the code did not match"))?;
        serde_json::from_slice(&pt).context("the payload")
    }

    /// The three words both sides show: the same key gives the same words.
    pub fn words(&self) -> [&'static str; 3] {
        let h = Sha256::new().chain_update(b"harness-manager phone words v1").chain_update(&self.key).finalize();
        [crate::words::WORDS[h[0] as usize], crate::words::WORDS[h[1] as usize], crate::words::WORDS[h[2] as usize]]
    }
}

/// A certificate's fingerprint as the QR code carries it: SHA-256 of its DER, hex.
pub fn fingerprint(cert_der: &[u8]) -> String { hex::encode(Sha256::digest(cert_der)) }

/// What the QR code says: `hm-phone:1?h=<host:port>&c=<code>&f=<fingerprint>`, and when the computer has more than
/// one address, the others after the first in `a=<host:port>,<host:port>…`, in the order to try them. An app that
/// reads only `h` still pairs at the first.
pub fn qr(hosts: &[String], code: &str, fingerprint: &str) -> String {
    let (first, rest) = hosts.split_first().map_or(("", &[][..]), |(f, r)| (f.as_str(), r));
    let more = if rest.is_empty() { String::new() } else { format!("&a={}", rest.join(",")) };
    format!("hm-phone:1?h={first}&c={code}&f={fingerprint}{more}")
}

/// A QR code read back: `(the addresses in order, h first; code; fingerprint)`.
pub fn parse_qr(s: &str) -> Result<(Vec<String>, String, String)> {
    let q = s.trim().strip_prefix("hm-phone:1?").context("not a Harness Manager pairing code")?;
    let find = |k: &str| q.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|v| v.strip_prefix('='))).map(String::from);
    let get = |k: &str| find(k).with_context(|| format!("the pairing code has no {k}"));
    let (h, c, f) = (get("h")?, get("c")?, get("f")?);
    check_code(&c)?;
    let mut hosts = vec![h];
    for a in find("a").unwrap_or_default().split(',').map(str::trim).filter(|a| !a.is_empty()) {
        if !hosts.iter().any(|h| h == a) { hosts.push(a.into()); }
    }
    Ok((hosts, c, f))
}

/// What the phone seals to the computer in `POST /pair/phone/finish`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhonePayload {
    pub id: String,
    pub name: String,
    /// "ios" or "android".
    pub platform: String,
    pub cert_pem: String,
    /// Ed25519, base64.
    pub pubkey: String,
    /// X25519, base64.
    pub x25519: String,
}

impl PhonePayload {
    pub fn of(id: &crate::PhoneIdentity, name: &str, platform: &str) -> Result<PhonePayload> {
        Ok(PhonePayload { id: id.id.clone(), name: name.into(), platform: platform.into(), cert_pem: id.cert()?.0, pubkey: id.pubkey(), x25519: id.x25519_public() })
    }
}

/// What the computer seals back once the owner approved (`GET /pair/phone/result`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DesktopPayload {
    pub id: String,
    pub name: String,
    pub cert_pem: String,
    pub pubkey: String,
    /// Where the companion API answers: `host:port`, the pairing's host first.
    pub address_hints: Vec<String>,
    pub hub_url: Option<String>,
    pub hub_token: Option<String>,
    pub grants: Grants,
    /// The computer's X25519 key, base64: what the phone seals its mailbox messages to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x25519: Option<String>,
    /// This pairing, fresh at each approval through the hub: every mailbox message names it, so one written in an earlier
    /// pairing on the same mailbox is not this one's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enrollment: Option<String>,
}

/// `GET /pair/phone/result`: `pending`, `approved` with the sealed `DesktopPayload`, or `refused`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PairResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    /// Milliseconds until the code expires, for the "Waiting for approval" screen.
    #[serde(default)]
    pub expires_in: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn both_sides_derive_one_key_and_the_same_words() {
        let (p, msg) = Pairing::start("123456", "phone-1", "desk-1").unwrap();
        let (desk, back) = answer("123456", "phone-1", "desk-1", &msg).unwrap();
        let phone = p.finish(&back).unwrap();
        assert_eq!(phone.words(), desk.words());
        let sealed = phone.seal(&serde_json::json!({"a": 1})).unwrap();
        assert_eq!(desk.open::<Value>(&sealed).unwrap()["a"], 1);
    }

    #[test]
    fn a_wrong_code_opens_nothing_and_shows_other_words() {
        let (p, msg) = Pairing::start("123456", "phone-1", "desk-1").unwrap();
        let (desk, back) = answer("654321", "phone-1", "desk-1", &msg).unwrap();
        let phone = p.finish(&back).unwrap();
        let e = desk.open::<Value>(&phone.seal(&1).unwrap()).unwrap_err();
        assert!(format!("{e:#}").contains("did not match"));
        assert_ne!(phone.words(), desk.words());
        assert!(Pairing::start("12345", "p", "d").is_err());
    }

    #[test]
    fn the_qr_code_reads_back() {
        let s = qr(&["pc.local:4242".into()], "012345", "ab12");
        assert_eq!(s, "hm-phone:1?h=pc.local:4242&c=012345&f=ab12");
        assert_eq!(parse_qr(&s).unwrap(), (vec!["pc.local:4242".into()], "012345".into(), "ab12".into()));
        assert!(parse_qr("hm-phone:1?h=x&c=1&f=y").is_err());
        assert!(parse_qr("https://example.com").is_err());
    }

    /// Several addresses: `h` is the first, so an app that reads only `h` (up to 1.16.0) still pairs; the rest ride in
    /// `a`, in order, and a code from before `a` reads back as one address.
    #[test]
    fn several_addresses_ride_in_order_beside_the_first() {
        let hosts: Vec<String> = vec!["192.168.1.20:51234".into(), "100.64.0.2:51234".into(), "PC.local:51234".into(), "PC:51234".into()];
        let s = qr(&hosts, "012345", "ab12");
        assert_eq!(s, "hm-phone:1?h=192.168.1.20:51234&c=012345&f=ab12&a=100.64.0.2:51234,PC.local:51234,PC:51234");
        assert_eq!(parse_qr(&s).unwrap().0, hosts);
        // what an app up to 1.16.0 read: h, c and f, whatever follows
        let old = |k: &str| s.strip_prefix("hm-phone:1?").unwrap().split('&').find_map(|kv| kv.strip_prefix(k).and_then(|v| v.strip_prefix('='))).unwrap().to_string();
        assert_eq!((old("h"), old("c"), old("f")), ("192.168.1.20:51234".into(), "012345".into(), "ab12".into()));
        // a repeated or empty entry is dropped; the order kept
        assert_eq!(parse_qr("hm-phone:1?h=a:1&c=012345&f=ab&a=b:1,,a:1,c:1").unwrap().0, vec!["a:1".to_string(), "b:1".into(), "c:1".into()]);
    }
}
