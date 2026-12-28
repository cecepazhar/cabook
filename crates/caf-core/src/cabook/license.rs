//! Licence client: activate, refresh, transfer and the gate every write goes through.
//! A network failure changes nothing. A revoked or released answer drops the token.

use super::catalog::FREE_SKU;
use super::{LicenseGate, db_err, invalid};
use crate::error::{CafError, DbError, IoError};
use license_v2::{Keys, SignedToken, Status};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Duration;

const REFRESH_AFTER_SECS: i64 = 7 * 24 * 3600;
const DEFAULT_SERVER: &str = "https://gcc.fathforce.com";

/// The keys built into this binary. Without `CA_LICENSE_PUBKEY_V1` at build time there is
/// none, so nothing paid can be unlocked.
pub fn built_in_keys() -> Keys {
    let mut keys = Keys::default();
    for (version, hex) in [
        (1, option_env!("CA_LICENSE_PUBKEY_V1")),
        (2, option_env!("CA_LICENSE_PUBKEY_V2")),
    ] {
        if let Some(hex) = hex {
            keys.add_hex(version, hex);
        }
    }
    keys
}

pub fn server_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("CABOOK_GCC_URL") {
        return url;
    }
    DEFAULT_SERVER.to_string()
}

pub fn this_device() -> Result<String, CafError> {
    #[cfg(not(target_os = "android"))]
    let uid = machine_uid::get()
        .map_err(|e| CafError::Io(IoError::Generic(format!("no machine id: {e}"))))?;
    #[cfg(target_os = "android")]
    let uid = crate::paths::device_id()?;
    Ok(license_v2::device_id("cabook", &uid, std::env::consts::OS))
}

pub fn tokens(conn: &Connection) -> Result<Vec<(String, SignedToken, i64)>, CafError> {
    let mut stmt = conn
        .prepare("SELECT license_key, payload, signature, key_version, verified_at FROM license_tokens ORDER BY verified_at")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                SignedToken {
                    payload: r.get(1)?,
                    signature: r.get(2)?,
                    key_version: r.get(3)?,
                },
                r.get(4)?,
            ))
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Remembers the latest time seen and returns the value from before this call.
fn ratchet(conn: &Connection, now: i64) -> Result<i64, CafError> {
    let seen: Option<i64> = conn
        .query_row(
            "SELECT last_seen FROM license_clock WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    conn.execute(
        "INSERT INTO license_clock (id, last_seen) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET last_seen = max(last_seen, excluded.last_seen)",
        [now],
    )
    .map_err(db_err)?;
    Ok(seen.unwrap_or(now))
}

/// The licence state at one moment.
#[derive(Debug, Clone)]
pub struct Licensing {
    keys: Keys,
    device: String,
    tokens: Vec<SignedToken>,
    now: i64,
    last_seen: i64,
}

impl Licensing {
    pub fn load(conn: &Connection, keys: Keys, device: String, now: i64) -> Result<Self, CafError> {
        let last_seen = ratchet(conn, now)?;
        let tokens = tokens(conn)?.into_iter().map(|t| t.1).collect();
        Ok(Self {
            keys,
            device,
            tokens,
            now,
            last_seen,
        })
    }

    pub fn status(&self, sku: &str) -> Status {
        if sku == FREE_SKU {
            return Status::Licensed;
        }
        license_v2::best(
            &self.tokens,
            &self.keys,
            sku,
            &self.device,
            self.now,
            self.last_seen,
        )
    }
}

impl LicenseGate for Licensing {
    fn may_write(&self, sku: &str) -> bool {
        self.status(sku) == Status::Licensed
    }
}

/// What the server said, reduced to what the screen needs.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Answer {
    Activated {
        products: Vec<String>,
    },
    DeviceLimit {
        transfer_available_at: Option<String>,
    },
    TransferLimit {
        transfer_available_at: Option<String>,
    },
    Refused {
        message: String,
    },
    Offline,
}

enum Reply {
    /// The server answered in its own format.
    Server { status: u16, body: Value },
    /// No answer, or something that is not the server (captive portal, proxy error).
    NoAnswer,
}

fn post(server: &str, action: &str, body: &Value) -> Reply {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{server}/api/v1/licenses/{action}");
    let Ok(mut response) = agent.post(&url).send_json(body) else {
        return Reply::NoAnswer;
    };
    let status = response.status().as_u16();
    match response.body_mut().read_json::<Value>() {
        Ok(body) if body.get("success").is_some_and(Value::is_boolean) => {
            Reply::Server { status, body }
        }
        _ => Reply::NoAnswer,
    }
}

fn succeeded(body: &Value) -> bool {
    body.get("success").and_then(Value::as_bool) == Some(true)
}

/// Looks for a field in `data`, `error` or at the top level.
fn find<'v>(body: &'v Value, key: &str) -> Option<&'v Value> {
    [body.get("data"), body.get("error"), Some(body)]
        .into_iter()
        .flatten()
        .find_map(|v| v.get(key))
}

fn message(body: &Value) -> String {
    find(body, "message")
        .or_else(|| body.get("error"))
        .and_then(Value::as_str)
        .unwrap_or("the server refused the request")
        .to_string()
}

fn has_code(body: &Value, code: &str) -> bool {
    ["code", "error"]
        .iter()
        .any(|k| find(body, k).and_then(Value::as_str) == Some(code))
}

/// A token is stored only when its signature verifies and it is bound to this device.
fn store_token(
    conn: &Connection,
    keys: &Keys,
    device: &str,
    license_key: &str,
    body: &Value,
    now: i64,
) -> Result<Vec<String>, CafError> {
    let token: SignedToken = find(body, "signed_token")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .ok_or_else(|| invalid("the server sent no signed token"))?;
    let payload = license_v2::signed_payload(&token, keys)
        .filter(|p| p.hwid == device)
        .ok_or_else(|| invalid("the token from the server does not verify on this computer"))?;
    conn.execute(
        "INSERT INTO license_tokens (license_key, payload, signature, key_version, verified_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(license_key) DO UPDATE SET payload = excluded.payload, signature = excluded.signature,
         key_version = excluded.key_version, verified_at = excluded.verified_at",
        params![license_key, token.payload, token.signature, token.key_version, now],
    )
    .map_err(db_err)?;
    Ok(payload.products)
}

fn drop_token(conn: &Connection, license_key: &str) -> Result<(), CafError> {
    conn.execute(
        "DELETE FROM license_tokens WHERE license_key = ?1",
        [license_key],
    )
    .map(|_| ())
    .map_err(|e| CafError::Db(DbError::Generic(e.to_string())))
}

fn key_input(key: &str) -> Result<&str, CafError> {
    let key = key.trim();
    let plain = key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if key.len() < 8 || key.len() > 128 || !plain {
        return Err(invalid("that does not look like a licence key"));
    }
    Ok(key)
}

pub struct Client<'a> {
    pub server: &'a str,
    pub keys: &'a Keys,
    pub device: &'a str,
    pub now: i64,
}

impl Client<'_> {
    pub fn activate(
        &self,
        conn: &Connection,
        license_key: &str,
        transfer: bool,
    ) -> Result<Answer, CafError> {
        let license_key = key_input(license_key)?;
        let body = json!({
            "license_key": license_key,
            "device_id": self.device,
            "device_name": "CABook",
            "platform": std::env::consts::OS,
            "transfer": transfer,
        });
        let Reply::Server { status, body } = post(self.server, "activate", &body) else {
            return Ok(Answer::Offline);
        };
        if status == 200 && succeeded(&body) {
            let products = store_token(conn, self.keys, self.device, license_key, &body, self.now)?;
            return Ok(Answer::Activated { products });
        }
        let next = find(&body, "transfer_available_at")
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
        Ok(if has_code(&body, "transfer_limit") {
            Answer::TransferLimit {
                transfer_available_at: next,
            }
        } else if has_code(&body, "device_limit") {
            Answer::DeviceLimit {
                transfer_available_at: next,
            }
        } else {
            Answer::Refused {
                message: message(&body),
            }
        })
    }

    /// Asks the server about one token. Only a clear refusal removes it.
    fn verify(&self, conn: &Connection, license_key: &str) -> Result<(), CafError> {
        let body = json!({"license_key": license_key, "device_id": self.device});
        let Reply::Server { status, body } = post(self.server, "verify", &body) else {
            return Ok(());
        };
        // A good answer may still say that the licence is over, or no longer on this computer.
        let ended = ["valid", "device_registered"]
            .iter()
            .any(|k| find(&body, k).and_then(Value::as_bool) == Some(false));
        if status == 200 && succeeded(&body) && ended {
            drop_token(conn, license_key)?;
        } else if status == 200 && succeeded(&body) {
            // A bad token in a good answer leaves the old one in place.
            let _ = store_token(conn, self.keys, self.device, license_key, &body, self.now);
        } else if matches!(status, 400 | 403 | 404 | 410) && !succeeded(&body) {
            drop_token(conn, license_key)?;
        }
        Ok(())
    }

    /// The daily job: tokens older than a week are checked again. `force` checks all.
    pub fn refresh(&self, conn: &Connection, force: bool) -> Result<(), CafError> {
        for (license_key, _, verified_at) in tokens(conn)? {
            if force || self.now - verified_at > REFRESH_AFTER_SECS {
                self.verify(conn, &license_key)?;
            }
        }
        Ok(())
    }
}
