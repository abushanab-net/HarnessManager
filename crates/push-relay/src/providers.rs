use std::{future::Future, path::PathBuf, time::Duration};

use anyhow::{anyhow, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use companion_proto::push::Kind;
use reqwest::{Client, StatusCode};
use ring::{rand::SystemRandom, signature};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;

use super::{now_ms, Platform};

/// All an alert says. Android phones get the kind alone and word it themselves; these are Apple's.
fn alert(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Needs => Some("A session needs you"),
        Kind::Low => Some("An account is running low"),
        Kind::Reset => Some("An account has room again"),
        Kind::Switch => Some("A session moved to another account"),
        Kind::Live => None,
    }
}
const TOPIC: &str = "net.abushanab.harnessmanager";
const OAUTH: &str = "https://oauth2.googleapis.com/token";

pub(super) enum Delivery {
    Sent,
    InvalidToken,
}

pub(super) trait Provider: Send + Sync + 'static {
    fn send(
        &self,
        platform: Platform,
        token: &str,
        kind: Kind,
        collapse: &str,
    ) -> impl Future<Output = Result<Delivery>> + Send;

    /// Whether the provider knows the token, sending nothing to the phone. `Sent` where it cannot tell (APNs has no
    /// dry run).
    fn check(&self, platform: Platform, token: &str) -> impl Future<Output = Result<Delivery>> + Send;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApnsConfig {
    key_file: PathBuf,
    key_id: String,
    team_id: String,
    #[serde(default)]
    sandbox: bool,
}

#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
}

struct Fcm {
    project: String,
    email: String,
    key: signature::RsaKeyPair,
    bearer: Mutex<Option<(u64, String)>>,
}

struct Apns {
    cfg: ApnsConfig,
    key: signature::EcdsaKeyPair,
    bearer: Mutex<Option<(u64, String)>>,
}

pub(super) struct Providers {
    http: Client,
    fcm: Option<Fcm>,
    apns: Option<Apns>,
}

impl Providers {
    pub(super) fn new(fcm_file: Option<PathBuf>, apns: Option<ApnsConfig>) -> Result<Self> {
        let fcm = fcm_file
            .map(|path| -> Result<Fcm> {
                let a: ServiceAccount = serde_json::from_slice(&std::fs::read(path)?)?;
                let der = pem::parse(a.private_key)?;
                let key = signature::RsaKeyPair::from_pkcs8(der.contents())
                    .map_err(|_| anyhow!("invalid Firebase RSA key"))?;
                Ok(Fcm { project: a.project_id, email: a.client_email, key, bearer: Mutex::default() })
            })
            .transpose()?;
        let apns = apns
            .map(|cfg| -> Result<Apns> {
                let der = pem::parse(std::fs::read(&cfg.key_file)?)?;
                let key = signature::EcdsaKeyPair::from_pkcs8(
                    &signature::ECDSA_P256_SHA256_FIXED_SIGNING,
                    der.contents(),
                    &SystemRandom::new(),
                )
                .map_err(|_| anyhow!("invalid APNs P-256 key"))?;
                Ok(Apns { cfg, key, bearer: Mutex::default() })
            })
            .transpose()?;
        let http =
            Client::builder().timeout(Duration::from_secs(5)).redirect(reqwest::redirect::Policy::none()).build()?;
        Ok(Self { http, fcm, apns })
    }
}

fn jwt_input(header: Value, claims: Value) -> String {
    format!("{}.{}", URL_SAFE_NO_PAD.encode(header.to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()))
}

async fn forget_rejected_login(cache: &Mutex<Option<(u64, String)>>, used: &str, status: StatusCode) {
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        let mut cached = cache.lock().await;
        if cached.as_ref().is_some_and(|(_, token)| token == used) {
            *cached = None;
        }
    }
}

/// How long a push waits for a phone that is offline: a request is stale in a minute, a limit or a switch can wait.
fn keep_seconds(kind: Kind) -> u64 {
    match kind {
        Kind::Needs | Kind::Live => 60,
        Kind::Low | Kind::Reset | Kind::Switch => 3600,
    }
}

/// Data only: the app shows the alert itself, under the rules kept on the phone (which kinds, quiet hours). A request
/// is worth waking the phone for; a limit or a switch can wait for the phone's next wake.
fn fcm_message(token: &str, kind: Kind, collapse: &str) -> Value {
    let priority = match kind {
        Kind::Needs | Kind::Live => "HIGH",
        Kind::Low | Kind::Reset | Kind::Switch => "NORMAL",
    };
    let ttl = format!("{}s", keep_seconds(kind));
    json!({"message":{"token":token, "android":{"collapse_key":collapse,"priority":priority,"ttl":ttl}, "data":{"kind":kind.name()}}})
}

/// The topic, the push type, when it expires and the payload.
fn apns_message(kind: Kind, now: u64) -> (&'static str, &'static str, u64, Value) {
    let expires = now + keep_seconds(kind);
    match alert(kind) {
        Some(text) => (TOPIC, "alert", expires, json!({"aps":{"alert":text}})),
        None => (
            "net.abushanab.harnessmanager.push-type.liveactivity",
            "liveactivity",
            expires,
            json!({"aps":{"timestamp":now,"event":"update","content-state":{}}}),
        ),
    }
}

impl Fcm {
    async fn bearer(&self, http: &Client) -> Result<String> {
        let mut cached = self.bearer.lock().await;
        let now = now_ms() / 1000;
        if let Some((_, token)) = cached.as_ref().filter(|(until, _)| now < *until) {
            return Ok(token.clone());
        }
        let input = jwt_input(
            json!({"alg":"RS256","typ":"JWT"}),
            json!({"iss":self.email, "aud":OAUTH,
            "scope":"https://www.googleapis.com/auth/firebase.messaging", "iat":now, "exp":now+3600}),
        );
        let mut sig = vec![0; self.key.public().modulus_len()];
        self.key
            .sign(&signature::RSA_PKCS1_SHA256, &SystemRandom::new(), input.as_bytes(), &mut sig)
            .map_err(|_| anyhow!("sign Firebase assertion"))?;
        let assertion = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig));
        #[derive(Deserialize)]
        struct Token {
            access_token: String,
            expires_in: u64,
        }
        let t: Token = http
            .post(OAUTH)
            .form(&[("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"), ("assertion", &assertion)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        *cached = Some((now.saturating_add(t.expires_in.saturating_sub(60)), t.access_token.clone()));
        Ok(t.access_token)
    }

    /// With `validate_only` Firebase checks the message and its token and delivers nothing.
    async fn send(&self, http: &Client, token: &str, kind: Kind, collapse: &str, validate_only: bool) -> Result<Delivery> {
        let bearer = self.bearer(http).await?;
        let mut message = fcm_message(token, kind, collapse);
        if validate_only {
            message["validate_only"] = json!(true);
        }
        let response = http
            .post(format!("https://fcm.googleapis.com/v1/projects/{}/messages:send", self.project))
            .bearer_auth(&bearer)
            .json(&message)
            .send()
            .await?;
        let status = response.status();
        if status.is_success() {
            return Ok(Delivery::Sent);
        }
        forget_rejected_login(&self.bearer, &bearer, status).await;
        let error: Value = response.json().await?;
        let invalid = error["error"]["details"].as_array().into_iter().flatten().any(|d| {
            d["@type"] == "type.googleapis.com/google.firebase.fcm.v1.FcmError"
                && matches!(
                    (status, d["errorCode"].as_str()),
                    (StatusCode::NOT_FOUND, Some("UNREGISTERED")) | (StatusCode::BAD_REQUEST, Some("INVALID_ARGUMENT"))
                )
        });
        if invalid {
            Ok(Delivery::InvalidToken)
        } else {
            Err(anyhow!("FCM rejected the request"))
        }
    }
}

impl Apns {
    async fn bearer(&self, now: u64) -> Result<String> {
        let mut cached = self.bearer.lock().await;
        if let Some((_, token)) = cached.as_ref().filter(|(until, _)| now < *until) {
            return Ok(token.clone());
        }
        let input = jwt_input(json!({"alg":"ES256","kid":self.cfg.key_id}), json!({"iss":self.cfg.team_id,"iat":now}));
        let sig = self.key.sign(&SystemRandom::new(), input.as_bytes()).map_err(|_| anyhow!("sign APNs token"))?;
        let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()));
        *cached = Some((now + 50 * 60, token.clone()));
        Ok(token)
    }

    async fn send(&self, http: &Client, token: &str, kind: Kind, collapse: &str) -> Result<Delivery> {
        let now = now_ms() / 1000;
        let (topic, push_type, expires, payload) = apns_message(kind, now);
        let host = if self.cfg.sandbox { "api.sandbox.push.apple.com" } else { "api.push.apple.com" };
        let bearer = self.bearer(now).await?;
        let response = http
            .post(format!("https://{host}/3/device/{token}"))
            .version(reqwest::Version::HTTP_2)
            .bearer_auth(&bearer)
            .header("apns-topic", topic)
            .header("apns-push-type", push_type)
            .header("apns-collapse-id", collapse)
            .header("apns-expiration", expires.to_string())
            .json(&payload)
            .send()
            .await?;
        let status = response.status();
        if status.is_success() {
            return Ok(Delivery::Sent);
        }
        forget_rejected_login(&self.bearer, &bearer, status).await;
        let error: Value = response.json().await?;
        match (status, error["reason"].as_str()) {
            (StatusCode::GONE, Some("Unregistered" | "ExpiredToken"))
            | (StatusCode::BAD_REQUEST, Some("BadDeviceToken")) => Ok(Delivery::InvalidToken),
            _ => Err(anyhow!("APNs rejected the request")),
        }
    }
}

impl Provider for Providers {
    async fn send(&self, platform: Platform, token: &str, kind: Kind, collapse: &str) -> Result<Delivery> {
        match platform {
            Platform::Android => {
                self.fcm.as_ref().context("Firebase not configured")?.send(&self.http, token, kind, collapse, false).await
            }
            Platform::Ios => {
                self.apns.as_ref().context("APNs not configured")?.send(&self.http, token, kind, collapse).await
            }
        }
    }

    async fn check(&self, platform: Platform, token: &str) -> Result<Delivery> {
        match platform {
            Platform::Android => {
                self.fcm.as_ref().context("Firebase not configured")?.send(&self.http, token, Kind::Live, "check", true).await
            }
            Platform::Ios => Ok(Delivery::Sent),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_rejection_of_the_current_login_clears_the_cache() {
        for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
            let cache = Mutex::new(Some((123, "current".into())));
            forget_rejected_login(&cache, "superseded", status).await;
            forget_rejected_login(&cache, "current", StatusCode::SERVICE_UNAVAILABLE).await;
            assert!(cache.lock().await.is_some());
            forget_rejected_login(&cache, "current", status).await;
            assert!(cache.lock().await.is_none());
        }
    }

    #[test]
    fn provider_payloads_carry_the_kind_and_nothing_of_what_happened() {
        let android = |priority: &str, ttl: &str| json!({"collapse_key":"opaque","priority":priority,"ttl":ttl});
        for (kind, name, priority, ttl) in [
            (Kind::Needs, "needs", "HIGH", "60s"),
            (Kind::Live, "live", "HIGH", "60s"),
            (Kind::Low, "low", "NORMAL", "3600s"),
            (Kind::Reset, "reset", "NORMAL", "3600s"),
            (Kind::Switch, "switch", "NORMAL", "3600s"),
        ] {
            assert_eq!(
                fcm_message("device", kind, "opaque"),
                json!({"message":{"token":"device","android":android(priority, ttl),"data":{"kind":name}}})
            );
        }
        for (kind, expires, text) in [
            (Kind::Needs, 183, "A session needs you"),
            (Kind::Low, 3723, "An account is running low"),
            (Kind::Reset, 3723, "An account has room again"),
            (Kind::Switch, 3723, "A session moved to another account"),
        ] {
            assert_eq!(apns_message(kind, 123), (TOPIC, "alert", expires, json!({"aps":{"alert":text}})));
        }
        assert_eq!(
            apns_message(Kind::Live, 123),
            (
                "net.abushanab.harnessmanager.push-type.liveactivity",
                "liveactivity",
                183,
                json!({"aps":{"timestamp":123,"event":"update","content-state":{}}})
            )
        );
    }
}
