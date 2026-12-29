//! Gate 6: the licence client against a mock server.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use axum::Router;
use axum::http::StatusCode;
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use caf_core::cabook::license::{Answer, Client, Licensing, tokens};
use caf_core::cabook::{self, LicenseGate};
use ed25519_dalek::{Signer, SigningKey};
use license_v2::{Keys, Status};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const DB_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const DEVICE: &str = "this-device";
const NOW: i64 = 1_800_000_000;
const KEY: &str = "TEST-KEY-0001";

fn signer() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn keys() -> Keys {
    let hex: String = signer()
        .verifying_key()
        .to_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut keys = Keys::default();
    assert!(keys.add_hex(1, &hex));
    keys
}

fn token(hwid: &str) -> Value {
    let payload = json!({"v": 2, "lic_id": "L1", "sku": "CABOOKRMD", "products": ["CABOOKRMD"],
        "hwid": hwid, "exp": NOW + 1000})
    .to_string();
    let signature = STANDARD.encode(signer().sign(payload.as_bytes()).to_bytes());
    json!({"success": true, "data": {"signed_token": {
        "payload": payload, "signature": signature, "key_version": 1}}})
}

/// What the mock answers next: status and raw body.
type Next = Arc<Mutex<(u16, String)>>;

fn mock() -> (String, Next) {
    let next: Next = Arc::new(Mutex::new((200, String::new())));
    let shared = next.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            // The body is read first: an unread one makes Windows reset the connection at times,
            // and the client then sees no answer at all.
            let answer = move |_body: String| {
                let shared = shared.clone();
                async move {
                    let (status, body) = shared.lock().unwrap().clone();
                    (StatusCode::from_u16(status).unwrap(), body)
                }
            };
            let app = Router::new()
                .route("/api/v1/licenses/activate", post(answer.clone()))
                .route("/api/v1/licenses/verify", post(answer));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            axum::serve(listener, app).await.unwrap();
        });
    });
    (url, next)
}

fn database() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = caf_core::db::open_encrypted(dir.path(), DB_KEY).unwrap();
    cabook::migrate(&mut conn).unwrap();
    (dir, conn)
}

fn may_write(conn: &Connection) -> bool {
    Licensing::load(conn, keys(), DEVICE.into(), NOW)
        .unwrap()
        .may_write("CABOOKRMD")
}

fn answer(next: &Next, status: u16, body: &Value) {
    *next.lock().unwrap() = (status, body.to_string());
}

#[test]
fn activation_refresh_and_every_refusal() {
    let (url, next) = mock();
    let (_dir, conn) = database();
    let keys = keys();
    let client = Client {
        server: &url,
        keys: &keys,
        device: DEVICE,
        now: NOW,
    };
    let activate = || client.activate(&conn, KEY, false).unwrap();
    assert!(!may_write(&conn), "no token yet");

    // A token for another computer is not stored.
    answer(&next, 200, &token("another-device"));
    assert!(client.activate(&conn, KEY, false).is_err());
    assert!(tokens(&conn).unwrap().is_empty());

    answer(&next, 200, &token(DEVICE));
    assert_eq!(
        activate(),
        Answer::Activated {
            products: vec!["CABOOKRMD".into()]
        }
    );
    assert!(may_write(&conn));

    // Nothing that is not a clear refusal from the server removes the token.
    let offline = Client {
        server: "http://127.0.0.1:9",
        keys: &keys,
        device: DEVICE,
        now: NOW,
    };
    offline.refresh(&conn, true).unwrap();
    assert_eq!(
        offline.activate(&conn, KEY, false).unwrap(),
        Answer::Offline
    );
    for (status, body) in [
        (200, "<html>hotel wifi</html>".to_string()),
        (403, "<html>proxy</html>".to_string()),
        (500, json!({"success": false, "error": "boom"}).to_string()),
        (
            429,
            json!({"success": false, "error": "slow_down"}).to_string(),
        ),
    ] {
        *next.lock().unwrap() = (status, body);
        client.refresh(&conn, true).unwrap();
        assert!(may_write(&conn), "{status} must change nothing");
    }

    // Released to another computer, or revoked: the token goes at once.
    for (status, code) in [(403, "device_released"), (410, "revoked")] {
        answer(&next, 200, &token(DEVICE));
        activate();
        answer(&next, status, &json!({"success": false, "error": code}));
        client.refresh(&conn, true).unwrap();
        assert!(!may_write(&conn), "{code}");
        assert!(tokens(&conn).unwrap().is_empty(), "{code}");
    }

    // GCC answers 200 for a revoked licence or an unbound device, and says so in the data.
    for field in ["valid", "device_registered"] {
        answer(&next, 200, &token(DEVICE));
        activate();
        let mut data = json!({"valid": true, "device_registered": true, "signed_token": null});
        data[field] = json!(false);
        answer(&next, 200, &json!({"success": true, "data": data}));
        client.refresh(&conn, true).unwrap();
        assert!(tokens(&conn).unwrap().is_empty(), "{field}");
    }

    let date = "2027-12-28T00:00:00Z";
    answer(
        &next,
        409,
        &json!({"success": false, "error": "device_limit", "transfer_available_at": date}),
    );
    assert_eq!(
        activate(),
        Answer::DeviceLimit {
            transfer_available_at: Some(date.into())
        }
    );
    answer(
        &next,
        409,
        &json!({"success": false, "error": "transfer_limit"}),
    );
    assert_eq!(
        activate(),
        Answer::TransferLimit {
            transfer_available_at: None
        }
    );
}

#[test]
fn a_week_old_token_is_checked_and_a_fresh_one_is_left_alone() {
    let (url, next) = mock();
    let (_dir, conn) = database();
    let keys = keys();
    let at = |now| Client {
        server: &url,
        keys: &keys,
        device: DEVICE,
        now,
    };
    answer(&next, 200, &token(DEVICE));
    at(NOW).activate(&conn, KEY, false).unwrap();
    answer(&next, 403, &json!({"success": false, "error": "revoked"}));
    at(NOW + 6 * 86_400).refresh(&conn, false).unwrap();
    assert_eq!(tokens(&conn).unwrap().len(), 1);
    at(NOW + 8 * 86_400).refresh(&conn, false).unwrap();
    assert!(tokens(&conn).unwrap().is_empty());
    assert_eq!(
        Licensing::load(&conn, keys.clone(), DEVICE.into(), NOW + 8 * 86_400)
            .unwrap()
            .status("CABOOKRMD"),
        Status::NotLicensed
    );
}
