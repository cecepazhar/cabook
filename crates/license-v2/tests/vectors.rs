#![allow(clippy::unwrap_used, clippy::expect_used)]

use license_v2::{Keys, SignedToken, Status, device_id, verify};
use proptest::prelude::*;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../tests/vectors/kasus-lisensi.json")).unwrap()
}

fn keys(v: &Value) -> Keys {
    let mut keys = Keys::default();
    for (version, hex) in v["public_keys"].as_object().unwrap() {
        assert!(keys.add_hex(version.parse().unwrap(), hex.as_str().unwrap()));
    }
    keys
}

#[test]
fn every_licence_case_gives_the_expected_status() {
    let v = vectors();
    let device = &v["device"];
    let hwid = device_id(
        "cabook",
        device["machine_uid"].as_str().unwrap(),
        device["os"].as_str().unwrap(),
    );
    assert_eq!(hwid, device["expected_hwid"].as_str().unwrap());
    let keys = keys(&v);
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 15);
    for case in cases {
        // A missing or malformed cache is no token at all.
        let token: Option<SignedToken> = serde_json::from_value(case["token"].clone()).ok();
        let status = token.map_or(Status::NotLicensed, |t| {
            verify(
                &t,
                &keys,
                case["edition_sku"].as_str().unwrap(),
                &hwid,
                case["now"].as_i64().unwrap(),
                case["last_seen"].as_i64().unwrap(),
            )
        });
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            case["expected"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn no_keys_means_nothing_is_licensed() {
    let v = vectors();
    let token: SignedToken = serde_json::from_value(v["cases"][0]["token"].clone()).unwrap();
    let status = verify(&token, &Keys::default(), "CABOOKRMD", "x", 1_800_000_000, 0);
    assert_eq!(status, Status::NotLicensed);
}

proptest! {
    #[test]
    fn random_tokens_never_panic_or_unlock(payload in ".*", signature in ".*", version in 0u32..3) {
        let keys = keys(&vectors());
        let token = SignedToken { payload, signature, key_version: version };
        prop_assert_eq!(verify(&token, &keys, "CABOOKRMD", "x", 0, 0), Status::NotLicensed);
    }
}
