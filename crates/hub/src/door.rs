//! Adding a computer: one on the hub opens the door and shows a six-digit code, the new one knocks, and the owner
//! approves it on the first. The hub only carries what the two say: a SPAKE2 exchange with the code as the password,
//! which the hub never gets, then the new computer's sealed record. The token is minted when the computer at the door
//! admits that record. One door at a time, in memory: a hub that restarts forgets it and the owner shows a new code.

use super::*;

/// Knocks one door takes; a body is at most `JOIN_BODY_MAX`.
const KNOCKS: usize = 64;

pub(super) struct Door { id: String, by: String, expires_at: i64, closed: bool, knocks: Vec<Knock> }

/// `msg`, `answer`: the two sides of the exchange. `payload`: sealed by the new computer. `end`: how it ended.
struct Knock { id: String, device: String, msg: String, answer: Option<String>, payload: Option<String>, end: Option<Value> }

fn over() -> Response { fail(StatusCode::GONE, "the invitation is over; show a new code on the other computer") }

fn random_id() -> Result<String, Response> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(internal)?;
    Ok(hex::encode(raw))
}

fn knock_in<'a>(door: &'a mut Option<Door>, id: &str) -> Result<&'a mut Knock, Response> {
    let d = door.as_mut().filter(|d| d.expires_at > now_ms()).ok_or_else(over)?;
    let closed = d.closed;
    d.knocks.iter_mut().find(|k| k.id == id && (!closed || k.end.is_some())).ok_or_else(over)
}

/// The door as its own computer sees it.
fn mine<'a>(door: &'a mut Option<Door>, me: &str) -> Result<&'a mut Door, Response> {
    door.as_mut().filter(|d| d.by == me && !d.closed && d.expires_at > now_ms()).ok_or_else(over)
}

fn computer(hub: &Hub, headers: &HeaderMap) -> Result<String, Response> {
    match hub.who(headers)? { Who::Device(id) => Ok(id), Who::Admin => Err(fail(StatusCode::FORBIDDEN, "a computer's token is needed")) }
}

impl Hub {
    fn door(&self) -> std::sync::MutexGuard<'_, Option<Door>> { self.door.lock().unwrap_or_else(|e| e.into_inner()) }
}

/// The hub started over.
pub(super) fn shut(hub: &Hub) { *hub.door() = None; }

pub(super) async fn open(State(hub): St, headers: HeaderMap) -> Reply {
    let by = computer(&hub, &headers)?;
    let d = Door { id: random_id()?, by, expires_at: now_ms() + INVITE_MS, closed: false, knocks: vec![] };
    let said = json!({"door": d.id, "expires_at": d.expires_at});
    *hub.door() = Some(d);
    Ok(Json(said).into_response())
}

pub(super) async fn look(State(hub): St, headers: HeaderMap, Path(id): Path<String>) -> Reply {
    let me = computer(&hub, &headers)?;
    let mut door = hub.door();
    let d = mine(&mut door, &me)?;
    if d.id != id { return Err(over()); }
    let list: Vec<Value> = d.knocks.iter().map(|k| json!({"knock": k.id, "device": k.device, "msg": k.msg, "answered": k.answer.is_some(), "payload": k.payload, "ended": k.end.is_some()})).collect();
    Ok(Json(Value::Array(list)).into_response())
}

pub(super) async fn close(State(hub): St, headers: HeaderMap, Path(id): Path<String>) -> Reply {
    let me = computer(&hub, &headers)?;
    if let Some(d) = hub.door().as_mut().filter(|d| d.by == me && d.id == id) { d.closed = true; }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
pub(super) struct Say { answer: Option<String>, refuse: Option<String>, device: Option<Value>, payload: Option<String> }

/// The computer at the door says something to a knock: its side of the exchange, a refusal, or the admission of the
/// record it opened, with what it sealed for the new computer.
pub(super) async fn say(State(hub): St, headers: HeaderMap, Path((id, knock)): Path<(String, String)>, Json(s): Json<Say>) -> Reply {
    let me = computer(&hub, &headers)?;
    let mut door = hub.door();
    let d = mine(&mut door, &me)?;
    if d.id != id { return Err(over()); }
    let k = d.knocks.iter_mut().find(|k| k.id == knock && k.end.is_none()).ok_or_else(|| fail(StatusCode::GONE, "the other computer stopped waiting"))?;
    if let Some(a) = s.answer { k.answer = Some(a); }
    if let Some(why) = s.refuse { k.end = Some(json!({"state": why})); }
    if let (Some(rec), Some(payload)) = (s.device, s.payload) {
        let (rid, record) = checked_record(&rec)?;
        if rid != k.device { return Err(fail(StatusCode::BAD_REQUEST, "the record is another computer's")); }
        let token = random_id()?;
        let db = hub.lock();
        // removed since it authenticated: it admits nobody
        still(&db, &me, &Hub::token_hash(&headers))?;
        let known: Option<String> = db.query_row("select record from devices where id = ?", [&rid], |r| r.get(0)).optional().map_err(internal)?;
        if !known_ok(known.as_deref(), &record) { return Err(fail(StatusCode::FORBIDDEN, "a computer with this id is on the hub already, under another key")); }
        let devices = hub.admit(&db, &rid, &record, &token).map_err(internal)?;
        drop(db);
        k.end = Some(json!({"state": "approved", "token": token, "devices": devices, "payload": payload}));
        // a code lets one computer in: the next to try it is told so at once
        d.closed = true;
        hub.emit("device", &rid);
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
pub(super) struct NewKnock { device: String, msg: String }

/// A new computer knocks. Counted like a wrong join, right or wrong: only the computer at the door can tell.
pub(super) async fn knock(State(hub): St, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(b): Json<NewKnock>) -> Reply {
    hub.join_admit(&client(peer, &headers))?;
    if !safe_name(&b.device) || b.device.len() > 80 || b.msg.len() > 256 { return Err(fail(StatusCode::BAD_REQUEST, "not a knock")); }
    let mut door = hub.door();
    let d = door.as_mut().filter(|d| !d.closed && d.expires_at > now_ms()).ok_or_else(|| fail(StatusCode::GONE, "no computer is showing a code now; choose Add a computer… on the other one"))?;
    if d.knocks.len() >= KNOCKS { return Err(fail(StatusCode::TOO_MANY_REQUESTS, "too many computers tried this code; show a new one")); }
    let id = random_id()?;
    let said = json!({"knock": id, "expires_at": d.expires_at});
    d.knocks.push(Knock { id, device: b.device, msg: b.msg, answer: None, payload: None, end: None });
    Ok(Json(said).into_response())
}

pub(super) async fn knocked(State(hub): St, Path(id): Path<String>) -> Reply {
    let mut door = hub.door();
    let k = knock_in(&mut door, &id)?;
    Ok(Json(k.end.clone().unwrap_or_else(|| json!({"state": "waiting", "answer": k.answer}))).into_response())
}

#[derive(Deserialize)]
pub(super) struct Payload { payload: String }

/// The new computer's sealed record, once: what the owner is asked about never changes under them.
pub(super) async fn show(State(hub): St, Path(id): Path<String>, Json(b): Json<Payload>) -> Reply {
    knock_in(&mut hub.door(), &id)?.payload.get_or_insert(b.payload);
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The new computer stopped waiting.
pub(super) async fn walk_away(State(hub): St, Path(id): Path<String>) -> Reply {
    knock_in(&mut hub.door(), &id)?.end.get_or_insert(json!({"state": "left"}));
    Ok(StatusCode::NO_CONTENT.into_response())
}
