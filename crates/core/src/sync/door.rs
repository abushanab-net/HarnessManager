//! Adding a computer to the hub with a code and an approval. The computer already there shows six digits it made
//! itself; the new one runs SPAKE2 with them through the hub (`crates/hub/src/door.rs`), which never gets the digits
//! and could only guess, three times. Both show three words from the key they agreed on. Nothing is sealed back until
//! the owner approves; then the ring key goes over with the approval, and the hub gives the new computer its token.
//! Neither side keeps a thread: whoever shows the dialog calls `step` every second.

use anyhow::{anyhow, bail, Context, Result};
use companion_proto::pairing::{answer, Pairing};
use companion_proto::Keyed;
use serde_json::{json, Value};

use super::hub::{self, Hub};
use super::vault;
use crate::sync::folder;
use crate::util::now_ms;
use crate::Ctx;

/// The side showing the code, in the exchange. Not its device id: the new computer does not know that yet.
const HOST: &str = "hrm-hub-door";
const FAILURES: u32 = 3;
const OLD_HUB: &str = "this hub runs an earlier version, without approvals: update the hub, then try again";

fn old_hub(e: anyhow::Error) -> anyhow::Error { if format!("{e:#}").contains("answered 404") { anyhow!(OLD_HUB) } else { e } }

/// The computer showing the code.
pub struct Host {
    code: String,
    door: String,
    expires_at: i64,
    /// "waiting", "confirm", "approved", "refused" or "failed".
    state: &'static str,
    error: Option<String>,
    failures: u32,
    keys: Vec<(String, Keyed)>,
    /// Who waits for the owner: the knock, its key and its device record.
    asking: Option<(String, Keyed, Value)>,
}

impl Host {
    pub fn start(ctx: &Ctx) -> Result<Host> {
        // without the ring key there is nothing to hand over
        hub::ring_key(ctx)?;
        let r = Hub::open(ctx)?.post_json("/v1/door", &json!({})).map_err(old_hub)?;
        let code = format!("{:06}", getrandom::u32().map_err(|e| anyhow!("random bytes: {e}"))? % 1_000_000);
        Ok(Host { code, door: r["door"].as_str().context("the hub answered without an invitation")?.into(), expires_at: r["expires_at"].as_i64().unwrap_or(0), state: "waiting", error: None, failures: 0, keys: vec![], asking: None })
    }

    pub fn attempt(&self) -> &str { &self.door }

    /// `{attempt, code, expires_at, state, computer?: {name, os}, words?, error?}`.
    pub fn status(&self) -> Value {
        let mut v = json!({"attempt": self.door, "code": self.code, "expires_at": self.expires_at, "state": self.state, "error": self.error});
        if let Some((_, key, rec)) = &self.asking { v["computer"] = json!({"name": rec["name"], "os": rec["os"]}); v["words"] = json!(key.words()); }
        v
    }

    fn fail(&mut self, why: &str) { self.state = "failed"; self.error = Some(why.into()); }

    fn say(&self, hub: &Hub, knock: &str, v: &Value) -> Result<()> { hub.post(&format!("/v1/door/{}/{knock}", self.door), v) }

    /// Look at the door once: answer who knocked, and open what the new computer sealed. A request that got no answer
    /// is made again at the next step.
    pub fn step(&mut self, ctx: &Ctx) -> Result<Value> {
        if !matches!(self.state, "waiting" | "confirm") { return Ok(self.status()); }
        if now_ms() >= self.expires_at { self.fail("the code expired"); return Ok(self.status()); }
        match self.look(ctx) {
            Err(e) if e.chain().any(|c| c.is::<reqwest::Error>()) => Ok(self.status()),
            r => r,
        }
    }

    fn look(&mut self, ctx: &Ctx) -> Result<Value> {
        let hub = Hub::open(ctx)?;
        // a door the hub no longer has: another computer shows a newer code, or the hub restarted
        let Some(list) = hub.get_live(&format!("/v1/door/{}", self.door))? else { self.fail("this code is no longer good; show a new one"); return Ok(self.status()) };
        for k in list.as_array().into_iter().flatten() {
            let (id, device) = (k["knock"].as_str().unwrap_or(""), k["device"].as_str().unwrap_or(""));
            if let Some((asking, ..)) = &self.asking {
                if asking == id && k["ended"] == true { self.fail("the other computer stopped waiting"); }
                continue;
            }
            if k["ended"] == true { continue; }
            if k["answered"] == false {
                let Ok((key, msg)) = answer(&self.code, device, HOST, k["msg"].as_str().unwrap_or("")) else { let _ = self.say(&hub, id, &json!({"refuse": "wrong"})); continue };
                // kept before the answer is sent: the hub can have it although its own reply got lost
                self.keys.retain(|(kid, _)| kid != id);
                self.keys.push((id.into(), key));
                self.say(&hub, id, &json!({"answer": msg}))?;
            } else if let (Some(sealed), Some(i)) = (k["payload"].as_str(), self.keys.iter().position(|(kid, _)| kid == id)) {
                let key = self.keys.remove(i).1;
                match key.open::<Value>(sealed) {
                    // the record names the computer the key was made with, and is signed by its own key
                    Ok(rec) if rec["id"] == device && device != ctx.settings.device_id && super::peer::identity::record_ok(&rec) => { self.asking = Some((id.into(), key, rec)); self.state = "confirm"; }
                    _ => {
                        self.failures += 1;
                        crate::log::warn(&format!("hub: a computer tried a wrong code ({} of {FAILURES})", self.failures));
                        let _ = self.say(&hub, id, &json!({"refuse": "wrong"}));
                        if self.failures >= FAILURES { self.fail("three wrong codes; show a new one"); self.close(ctx); break; }
                    }
                }
            }
        }
        Ok(self.status())
    }

    /// The owner approves the computer shown: it gets the ring key and the vault key, and the hub its record.
    pub fn approve(&mut self, ctx: &Ctx) -> Result<Value> {
        let Some((knock, key, rec)) = self.asking.as_ref().filter(|_| self.state == "confirm") else { bail!("no computer waits for approval") };
        let payload = key.seal(&json!({"rings": hub::ring_seeds(ctx), "vault": vault::seed_to_give(ctx)?}))?;
        self.say(&Hub::open(ctx)?, knock, &json!({"device": rec, "payload": payload}))?;
        crate::log::info(&format!("hub: {} was approved", rec["name"].as_str().unwrap_or("")));
        self.state = "approved";
        Ok(self.status())
    }

    pub fn refuse(&mut self, ctx: &Ctx) -> Result<Value> {
        let Some((knock, ..)) = self.asking.as_ref().filter(|_| self.state == "confirm") else { bail!("no computer waits for approval") };
        self.say(&Hub::open(ctx)?, knock, &json!({"refuse": "refused"}))?;
        self.state = "refused";
        self.close(ctx);
        Ok(self.status())
    }

    /// The code is good for nothing more; the hub forgets it by itself when this does not reach it.
    pub fn close(&self, ctx: &Ctx) { if let Ok(h) = Hub::open(ctx) { let _ = h.delete(&format!("/v1/door/{}", self.door)); } }
}

/// The new computer.
pub struct Guest {
    hub: Hub,
    path: String,
    expires_at: i64,
    pairing: Option<Pairing>,
    key: Option<Keyed>,
    shown: bool,
}

/// Where the new computer stands after a step.
pub enum Step { Waiting(Value), Joined(Box<Ctx>) }

impl Guest {
    pub fn start(ctx: &Ctx, url: &str, code: &str) -> Result<Guest> {
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        let me = &ctx.settings.device_id;
        let (pairing, msg) = Pairing::start(&code, me, HOST)?;
        let hub = Hub::at(&hub::normalize_url(url)?, "")?;
        let r = hub.post_json("/v1/join/knock", &json!({"device": me, "msg": msg})).map_err(old_hub)?;
        let id = r["knock"].as_str().context("the hub answered without a place to wait")?;
        Ok(Guest { path: format!("/v1/join/knock/{id}"), hub, expires_at: r["expires_at"].as_i64().unwrap_or(0), pairing: Some(pairing), key: None, shown: false })
    }

    /// `{state: "waiting", expires_at, words?}`: the words once the other computer answered.
    pub fn status(&self) -> Value { json!({"state": "waiting", "expires_at": self.expires_at, "words": self.key.as_ref().map(|k| k.words())}) }

    /// Look once for the other computer's word. An error is how it ended; a request that got no answer is made again at
    /// the next step.
    pub fn step(&mut self, ctx: &Ctx) -> Result<Step> {
        if now_ms() >= self.expires_at { bail!("the code expired; ask for a new one on the other computer"); }
        match self.look(ctx) {
            Err(e) if e.chain().any(|c| c.is::<reqwest::Error>()) => Ok(Step::Waiting(self.status())),
            r => r,
        }
    }

    fn look(&mut self, ctx: &Ctx) -> Result<Step> {
        let Some(st) = self.hub.get_live(&self.path)? else { bail!("the code is no longer good; ask for a new one on the other computer") };
        match st["state"].as_str().unwrap_or("") {
            "waiting" => {
                if let (Some(msg), true) = (st["answer"].as_str(), self.pairing.is_some()) {
                    let key = self.pairing.take().context("the pairing exchange failed")?.finish(msg)?;
                    self.key = Some(key);
                }
                if let Some(key) = self.key.as_ref().filter(|_| !self.shown) {
                    self.hub.put_json(&self.path, &json!({"payload": key.seal(&folder::device_record(ctx)?)?}))?;
                    self.shown = true;
                }
                Ok(Step::Waiting(self.status()))
            }
            "approved" => {
                let key = self.key.as_ref().context("the approval came before the exchange")?;
                let p: Value = key.open(st["payload"].as_str().unwrap_or("")).context("the approval did not come from the computer that showed the code")?;
                let rings: Vec<String> = serde_json::from_value(p["rings"].clone()).context("the approval has no recovery key")?;
                hub::ring_take(ctx, &rings)?;
                let fresh = hub::joined(ctx, &self.hub.base, &st)?;
                // it is on the hub by now: without the vault key only key sync waits, and that key can be typed
                if let Some(v) = p["vault"].as_str() { if let Err(e) = vault::set_seed(&fresh, v) { crate::log::warn(&format!("key sync: the vault key of the approval: {e:#}")); } }
                Ok(Step::Joined(Box::new(fresh)))
            }
            "wrong" => bail!("that code is wrong; check it and try again"),
            "refused" => bail!("the other computer rejected this one"),
            _ => bail!("the invitation is over; ask for a new code on the other computer"),
        }
    }

    pub fn cancel(&self) { let _ = self.hub.delete(&self.path); }
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
