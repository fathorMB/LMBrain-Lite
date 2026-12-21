//! The HTTP server of an instance (#98).
//!
//! | Endpoint | Auth | Does |
//! | --- | --- | --- |
//! | `GET /v1/hello` | none | machine name, app version, project hash |
//! | `POST /v1/pair/start` | none | makes a PIN that this computer shows |
//! | `POST /v1/pair/confirm` | PIN | checks the proof, keeps the key |
//! | `GET /v1/snapshot` | key | the signed snapshot of this checkout |
//!
//! The server accepts only private addresses.

use std::{io::Read, net::IpAddr};

use lmbrain_core::peering::{build_snapshot, now_secs};
use serde::Deserialize;

use super::{
    crypto, PeeringService, PendingResponder, LOCKOUT_FAILURES, LOCKOUT_SECS, NONCE_MEMORY_SECS,
    PIN_ATTEMPTS, PIN_LIFETIME_SECS, REVEAL_SECS, STARTS_PER_ADDRESS, START_WINDOW_SECS,
};

/// The largest request body that the server reads.
const MAX_BODY: u64 = 16 * 1024;

/// True for loopback, private IPv4 (RFC 1918), link-local and IPv6 ULA
/// addresses.
pub fn is_private_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_address(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// An answer: the status, the body, and extra headers.
pub(crate) struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    pub headers: Vec<(String, String)>,
}

impl Answer {
    fn json(status: u16, value: serde_json::Value) -> Self {
        Self {
            status,
            body: value.to_string().into_bytes(),
            headers: Vec::new(),
        }
    }

    fn text(status: u16, text: &str) -> Self {
        Self {
            status,
            body: text.as_bytes().to_vec(),
            headers: Vec::new(),
        }
    }
}

/// A request, without the network.
pub(crate) struct Call<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub header: &'a dyn Fn(&str) -> Option<String>,
    pub body: &'a [u8],
    /// The address of the caller.
    pub remote: Option<IpAddr>,
}

pub(crate) fn respond(service: &PeeringService, mut request: tiny_http::Request) {
    let remote = request.remote_addr().map(|address| address.ip());
    let private = remote.is_some_and(is_private_address);
    let answer = if !private {
        Answer::text(403, "Only private addresses can connect.")
    } else {
        let mut body = Vec::new();
        let _ = request.as_reader().take(MAX_BODY).read_to_end(&mut body);
        let headers: Vec<(String, String)> = request
            .headers()
            .iter()
            .map(|header| {
                (
                    header.field.as_str().as_str().to_ascii_lowercase(),
                    header.value.as_str().to_string(),
                )
            })
            .collect();
        let header = |name: &str| {
            let name = name.to_ascii_lowercase();
            headers
                .iter()
                .find(|(field, _)| *field == name)
                .map(|(_, value)| value.clone())
        };
        let method = request.method().as_str().to_string();
        let path = request.url().split('?').next().unwrap_or("").to_string();
        handle(
            service,
            &Call {
                method: &method,
                path: &path,
                header: &header,
                body: &body,
                remote,
            },
        )
    };
    let mut response = tiny_http::Response::from_data(answer.body).with_status_code(answer.status);
    let content_type =
        tiny_http::Header::from_bytes("Content-Type", "application/json").expect("a valid header");
    response.add_header(content_type);
    for (name, value) in answer.headers {
        if let Ok(header) = tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response.add_header(header);
        }
    }
    let _ = request.respond(response);
}

/// True when a `Host` header names this server by an address or by a
/// `.local` name. A different name can come from DNS rebinding: a web page
/// that sends requests to the LAN through a browser.
pub fn host_is_allowed(host: &str) -> bool {
    let host = host.trim();
    let name = if let Some(rest) = host.strip_prefix('[') {
        // `[::1]:47821`
        rest.split(']').next().unwrap_or("")
    } else {
        match host.rsplit_once(':') {
            Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
            _ => host,
        }
    };
    name.parse::<IpAddr>().is_ok() || name.to_ascii_lowercase().ends_with(".local")
}

/// Answer one request. The network part calls it, and the tests too.
pub(crate) fn handle(service: &PeeringService, call: &Call<'_>) -> Answer {
    // A browser always sends `Origin` with a cross-site request. The apps never do.
    if (call.header)("Origin").is_some() {
        return Answer::text(403, "Requests from a web page are refused.");
    }
    match (call.header)("Host") {
        Some(host) if host_is_allowed(&host) => {}
        _ => return Answer::text(403, "The Host header is not an address of this computer."),
    }
    match (call.method, call.path) {
        ("GET", "/v1/hello") => {
            let settings = service.settings();
            Answer::json(
                200,
                serde_json::json!({
                    "v": 1,
                    "machine": settings.machine_name,
                    "project": service.inner.own_project().unwrap_or_else(|| "none".into()),
                    "app": service.inner.app_version,
                }),
            )
        }
        ("POST", "/v1/pair/start") => pair_start(service, call),
        ("POST", "/v1/pair/reveal") => pair_reveal(service, call.body),
        ("POST", "/v1/pair/confirm") => pair_confirm(service, call.body),
        ("GET", "/v1/snapshot") => snapshot(service, call),
        _ => Answer::text(404, "Not found."),
    }
}

#[derive(Deserialize)]
struct PairStart {
    machine: String,
    /// The hash of the public key of the initiator.
    commitment: String,
}

fn pair_start(service: &PeeringService, call: &Call<'_>) -> Answer {
    let Ok(start) = serde_json::from_slice::<PairStart>(call.body) else {
        return Answer::text(400, "The request is not valid.");
    };
    let Some(machine) = lmbrain_core::machine::normalize_machine_name(&start.machine) else {
        return Answer::text(400, "The machine name is not valid.");
    };
    let settings = service.settings();
    if !settings.enabled {
        return Answer::text(403, "Peering is off on this computer.");
    }
    if machine == settings.machine_name {
        return Answer::text(
            409,
            "The two computers have the same machine name. Change one in Settings.",
        );
    }
    // A paired name keeps its key: a second pairing cannot replace it.
    if settings.paired.iter().any(|peer| peer.machine == machine) {
        return Answer::text(
            409,
            "This computer is already paired with that name. Remove the pairing on the two computers first.",
        );
    }
    let now = now_secs();
    let locked_until = service.inner.lockout.lock().unwrap().1;
    if locked_until > now {
        return Answer::text(
            429,
            &format!(
                "Too many wrong PINs. Try again in {} seconds.",
                locked_until - now
            ),
        );
    }
    if start.commitment.len() != 64 || !start.commitment.chars().all(|c| c.is_ascii_hexdigit()) {
        return Answer::text(400, "The commitment is not valid.");
    }
    // Each start gives a new verification code. A limit for each address
    // stops a search for a code that agrees with a different screen.
    if let Some(address) = call.remote {
        let mut starts = service.inner.starts.lock().unwrap();
        starts.retain(|_, times| {
            times.retain(|at| now.saturating_sub(*at) < START_WINDOW_SECS);
            !times.is_empty()
        });
        let recent = starts.entry(address).or_default();
        if recent.len() >= STARTS_PER_ADDRESS {
            return Answer::text(429, "Too many pairing requests. Try again later.");
        }
        recent.push(now);
    }
    {
        // A request that waits is never replaced: it expires, or the operator
        // declines it.
        let current = service.inner.responder.lock().unwrap();
        if current
            .as_ref()
            .is_some_and(|pending| pending.expires > now)
        {
            return Answer::text(
                409,
                "A different pairing waits on this computer. Decline it there, or wait two minutes.",
            );
        }
    }
    let (secret, responder_public) = crypto::new_key_pair();
    *service.inner.responder.lock().unwrap() = Some(PendingResponder {
        machine,
        pin: crypto::new_pin(),
        commitment: start.commitment.to_ascii_lowercase(),
        secret: Some(secret),
        revealed: false,
        check: String::new(),
        accepted: false,
        expires: now + REVEAL_SECS,
        attempts: 0,
        shared: [0; 32],
        initiator_public: String::new(),
        responder_public: responder_public.clone(),
    });
    Answer::json(200, serde_json::json!({ "public": responder_public }))
}

#[derive(Deserialize)]
struct PairReveal {
    machine: String,
    public: String,
}

/// The initiator sends its public key after it received the key of this
/// side. The key must agree with the commitment of `pair/start`.
fn pair_reveal(service: &PeeringService, body: &[u8]) -> Answer {
    let Ok(reveal) = serde_json::from_slice::<PairReveal>(body) else {
        return Answer::text(400, "The request is not valid.");
    };
    let mut slot = service.inner.responder.lock().unwrap();
    let Some(pending) = slot.as_mut().filter(|pending| pending.expires > now_secs()) else {
        return Answer::text(409, "No pairing waits on this computer.");
    };
    if lmbrain_core::machine::normalize_machine_name(&reveal.machine).as_deref()
        != Some(pending.machine.as_str())
        || pending.revealed
    {
        return Answer::text(409, "A different computer started this pairing.");
    }
    // A false reveal from a different device does not cancel the real one.
    if crypto::commitment(&reveal.public) != pending.commitment {
        return Answer::text(403, "The key does not agree with the commitment.");
    }
    let Some(secret) = pending.secret.take() else {
        return Answer::text(409, "The pairing has no key.");
    };
    let shared = match crypto::agree(secret, &reveal.public) {
        Ok(shared) => shared,
        Err(error) => {
            *slot = None;
            return Answer::text(400, &error);
        }
    };
    pending.check = crypto::check_code(&shared, &reveal.public, &pending.responder_public);
    pending.shared = shared;
    pending.initiator_public = reveal.public;
    pending.revealed = true;
    pending.expires = now_secs() + PIN_LIFETIME_SECS;
    drop(slot);
    // Only now does the operator see the request.
    service.emit();
    Answer::json(200, serde_json::json!({ "revealed": true }))
}

#[derive(Deserialize)]
struct PairConfirm {
    machine: String,
    proof: String,
}

fn pair_confirm(service: &PeeringService, body: &[u8]) -> Answer {
    let Ok(confirm) = serde_json::from_slice::<PairConfirm>(body) else {
        return Answer::text(400, "The request is not valid.");
    };
    let own = service.settings().machine_name;
    let mut slot = service.inner.responder.lock().unwrap();
    let Some(pending) = slot.as_mut() else {
        return Answer::text(409, "No pairing waits on this computer.");
    };
    if pending.expires <= now_secs() {
        *slot = None;
        drop(slot);
        service.emit();
        return Answer::text(409, "The PIN expired. Start the pairing again.");
    }
    if lmbrain_core::machine::normalize_machine_name(&confirm.machine).as_deref()
        != Some(pending.machine.as_str())
    {
        return Answer::text(409, "A different computer started this pairing.");
    }
    if !pending.revealed || !pending.accepted {
        return Answer::text(
            428,
            "Accept the pairing on the other computer first. Then type the PIN that it shows.",
        );
    }
    let key = crypto::pairing_key(
        &pending.shared,
        &pending.pin,
        &pending.initiator_public,
        &pending.responder_public,
    );
    let expected = format!("pair-proof\ninitiator\n{}\n{own}", pending.machine);
    if !crypto::verify_mac(&key, &expected, &confirm.proof) {
        pending.attempts += 1;
        if pending.attempts >= PIN_ATTEMPTS {
            *slot = None;
        }
        drop(slot);
        // Count each wrong PIN, from any computer, for the lockout.
        {
            let mut lockout = service.inner.lockout.lock().unwrap();
            lockout.0 += 1;
            if lockout.0 >= LOCKOUT_FAILURES {
                *lockout = (0, now_secs() + LOCKOUT_SECS);
                *service.inner.responder.lock().unwrap() = None;
            }
        }
        service.emit();
        return Answer::text(403, "The PIN is not correct.");
    }
    let machine = pending.machine.clone();
    *slot = None;
    drop(slot);
    if let Err(error) = service.store_pairing(&machine, &key) {
        return Answer::text(500, &error);
    }
    let proof = crypto::pairing_proof(&key, "responder", &machine, &own);
    Answer::json(200, serde_json::json!({ "proof": proof }))
}

fn snapshot(service: &PeeringService, call: &Call<'_>) -> Answer {
    let settings = service.settings();
    if !settings.enabled {
        return Answer::text(403, "Peering is off on this computer.");
    }
    let Some(machine) = (call.header)("X-LMB-Machine") else {
        return Answer::text(401, "The request has no machine.");
    };
    if !settings.paired.iter().any(|peer| peer.machine == machine) {
        return Answer::text(401, "This computer is not paired with the caller.");
    }
    let Some(key) = service.inner.keys.get(&machine) else {
        return Answer::text(401, "The pairing key is missing.");
    };
    let time: u64 = match (call.header)("X-LMB-Time").and_then(|value| value.parse().ok()) {
        Some(time) => time,
        None => return Answer::text(401, "The request has no time."),
    };
    if !crypto::time_is_fresh(time, now_secs()) {
        return Answer::text(401, "The clocks of the two computers do not agree.");
    }
    let nonce = (call.header)("X-LMB-Nonce").unwrap_or_default();
    if nonce.len() < 16 || nonce.len() > 64 {
        return Answer::text(401, "The request has no nonce.");
    }
    let signature = (call.header)("X-LMB-Signature").unwrap_or_default();
    if !crypto::verify_mac(
        &key,
        &crypto::request_message(call.method, call.path, time, &nonce, call.body),
        &signature,
    ) {
        return Answer::text(401, "The signature is not correct.");
    }
    {
        // A request that the server saw before is a replay.
        let now = now_secs();
        let mut nonces = service.inner.nonces.lock().unwrap();
        nonces.retain(|_, seen| now.saturating_sub(*seen) <= NONCE_MEMORY_SECS);
        if nonces.insert(nonce, now).is_some() {
            return Answer::text(401, "The request was sent before.");
        }
    }
    let Some(workspace) = service.workspace() else {
        return Answer::text(409, "No workspace is open on this computer.");
    };
    let Some(project) = workspace.project.clone() else {
        return Answer::text(409, "The workspace on this computer has no origin.");
    };
    if (call.header)("X-LMB-Project").as_deref() != Some(project.as_str()) {
        return Answer::text(409, "The two computers have different projects open.");
    }
    let snapshot = build_snapshot(
        &workspace.root,
        &settings.machine_name,
        &service.inner.app_version,
        &project,
    );
    let body = serde_json::to_vec(&snapshot).unwrap_or_default();
    let time = now_secs();
    let signature = crypto::mac(&key, &crypto::response_message(call.path, time, &body));
    Answer {
        status: 200,
        body,
        headers: vec![
            ("X-LMB-Time".into(), time.to_string()),
            ("X-LMB-Signature".into(), signature),
        ],
    }
}
