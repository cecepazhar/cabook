//! GCC License v2 (standard GCC-SEC-02, rules a to e). Every doubt ends in
//! [`Status::NotLicensed`]. The caller supplies the clock and the last time it saw.

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A clock that went back further than this needs an online check.
const CLOCK_TOLERANCE_SECS: i64 = 300;

/// What the server sends in `data.signed_token`, kept exactly as received.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedToken {
    pub payload: String,
    pub signature: String,
    pub key_version: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Payload {
    pub v: u32,
    pub lic_id: String,
    pub sku: String,
    pub products: Vec<String>,
    pub hwid: String,
    pub exp: i64,
    #[serde(default)]
    pub iat: i64,
    #[serde(default)]
    pub lic_exp: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Licensed,
    Expired,
    NeedsOnline,
    NotLicensed,
}

/// Public keys by `key_version`.
#[derive(Debug, Clone, Default)]
pub struct Keys(BTreeMap<u32, VerifyingKey>);

impl Keys {
    /// Adds a key given as 64 hex characters. Returns `false` when it is not a key.
    pub fn add_hex(&mut self, version: u32, hex: &str) -> bool {
        let Some(key) = unhex(hex).and_then(|b| VerifyingKey::from_bytes(&b).ok()) else {
            return false;
        };
        self.0.insert(version, key);
        true
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// Stable device id: hex SHA-256 of `"<prefix>-hwid-v1\0" + machine uid + "\0" + OS`.
pub fn device_id(prefix: &str, machine_uid: &str, os: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(format!("{prefix}-hwid-v1\0{machine_uid}\0{os}"));
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The payload of a token whose signature is good. Nothing else of the token is trusted.
pub fn signed_payload(token: &SignedToken, keys: &Keys) -> Option<Payload> {
    let key = keys.0.get(&token.key_version)?;
    let signature = STANDARD.decode(&token.signature).ok()?;
    let signature = Signature::from_slice(&signature).ok()?;
    key.verify(token.payload.as_bytes(), &signature).ok()?;
    let payload: Payload = serde_json::from_str(&token.payload).ok()?;
    (payload.v == 2).then_some(payload)
}

/// Verifies one token for one product on one device. Times are Unix seconds.
pub fn verify(
    token: &SignedToken,
    keys: &Keys,
    sku: &str,
    hwid: &str,
    now: i64,
    last_seen: i64,
) -> Status {
    let Some(payload) = signed_payload(token, keys) else {
        return Status::NotLicensed;
    };
    if !payload.products.iter().any(|p| p == sku) || payload.hwid != hwid {
        return Status::NotLicensed;
    }
    if now < last_seen.saturating_sub(CLOCK_TOLERANCE_SECS) {
        return Status::NeedsOnline;
    }
    if now < payload.exp {
        Status::Licensed
    } else {
        Status::Expired
    }
}

/// The best status over all stored tokens: one good token is enough.
pub fn best(
    tokens: &[SignedToken],
    keys: &Keys,
    sku: &str,
    hwid: &str,
    now: i64,
    last_seen: i64,
) -> Status {
    let rank = |s: Status| match s {
        Status::Licensed => 3,
        Status::NeedsOnline => 2,
        Status::Expired => 1,
        Status::NotLicensed => 0,
    };
    tokens
        .iter()
        .map(|t| verify(t, keys, sku, hwid, now, last_seen))
        .max_by_key(|s| rank(*s))
        .unwrap_or(Status::NotLicensed)
}
