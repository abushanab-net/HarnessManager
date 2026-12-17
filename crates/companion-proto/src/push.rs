//! Signed relay requests. The body is the exact byte sequence sent over HTTP.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

pub const TIMESTAMP: &str = "x-hrm-timestamp";
pub const SIGNATURE: &str = "x-hrm-signature";
pub const WAKE_PATH: &str = "/v1/wake";

#[derive(Serialize, Deserialize)]
pub struct Registration {
    pub relay_handle: String,
    pub secret: String,
}

/// What a wake announces, and all it says: a request opened (`needs`), a Live Activity to refresh (`live`), a limit
/// window under the low mark (`low`), a window that was low and has reset (`reset`), a session moved to another
/// account at a limit (`switch`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Needs,
    Live,
    Low,
    Reset,
    Switch,
}

impl Kind {
    /// The word on the wire, and the phone's name for the alert.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Needs => "needs",
            Kind::Live => "live",
            Kind::Low => "low",
            Kind::Reset => "reset",
            Kind::Switch => "switch",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wake {
    pub relay_handle: String,
    pub kind: Kind,
    pub collapse_id: String,
}

pub fn request_mac(key: &[u8; 32], method: &str, path: &str, timestamp: u64, body: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::new_from_slice(key).expect("HMAC accepts a 32-byte key");
    mac.update(format!("{method}\n{path}\n{timestamp}\n").as_bytes());
    mac.update(body);
    mac
}

pub fn signature(key: &[u8; 32], method: &str, path: &str, timestamp: u64, body: &[u8]) -> String {
    hex::encode(request_mac(key, method, path, timestamp, body).finalize().into_bytes())
}

/// The phone registers its device token (`platform`: "android" or "ios") with the relay at `relay_url`, the origin its
/// computer names in `Hello::push_relay_url`: a handle and the secret that signs wakes for it, which the phone hands
/// to each of its computers with `Client::push_register_signed`. Registering the same token again retires the handle
/// it had. HTTPS, or plain HTTP to a private address written as one, as for the hub.
pub async fn register(relay_url: &str, platform: &str, token: &str) -> anyhow::Result<Registration> {
    use anyhow::Context;
    let relay = crate::mailbox::HubHttp::new(relay_url, "").context("the push relay's address")?;
    let r = relay.json("POST", "/v1/register", Some(serde_json::json!({"platform": platform, "token": token}))).await.context("the push relay")?;
    Ok(serde_json::from_value(r)?)
}
