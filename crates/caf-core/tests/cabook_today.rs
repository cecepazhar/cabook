//! Today, while no day of the calendar is current, shows the summaries the edition asks for.

use caf_core::cabook::catalog::{Catalog, read_source};
use caf_core::cabook::service::{App, Licensed, Read, Write, read, write};
use caf_core::cabook::{Actor, LicenseGate, migrate};
use caf_core::db::open_encrypted;
use edition_format::{Edition, parse_and_validate};
use license_v2::Status;
use serde_json::{Value, json};
use std::path::PathBuf;

struct Gate;
impl LicenseGate for Gate {
    fn may_write(&self, _: &str) -> bool {
        true
    }
}
impl Licensed for Gate {
    fn status_of(&self, _: &str) -> Status {
        Status::Licensed
    }
}

/// The example edition with one summary on its book page, listed or not.
fn source(listed: &str) -> Result<Edition, String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../editions/contoh");
    let mut files = read_source(&dir).unwrap();
    for (name, text) in &mut files {
        if name == "pages/mulai.json" {
            let mut page: Value = serde_json::from_slice(text).unwrap();
            page["blocks"].as_array_mut().unwrap().push(json!({
                "id": "sisa", "type": "summary", "title": {"id": "Sisa", "en": "Left"},
                "tiles": [{"label": {"id": "Anggota", "en": "Members"}, "format": "number",
                    "source": {"op": "expr", "expr": "2+1", "vars": {}}}]
            }));
            *text = serde_json::to_vec(&page).unwrap();
        }
        if name == "edition.json" {
            let mut manifest: Value = serde_json::from_slice(text).unwrap();
            manifest["today_off_season"] = json!([listed]);
            *text = serde_json::to_vec(&manifest).unwrap();
        }
    }
    parse_and_validate(&files).map_err(|e| format!("{e:?}"))
}

fn cards(now: &str) -> Vec<Value> {
    let mut catalog = Catalog::default();
    let edition = source("mulai.sisa").unwrap();
    let key = edition.manifest.key.clone();
    catalog.add(edition);
    let dir = tempfile::tempdir().unwrap();
    let mut conn = open_encrypted(&dir.path().join("db"), &"a".repeat(64)).unwrap();
    migrate(&mut conn).unwrap();
    let actor = Actor {
        profile_id: "p".into(),
        device_id: "d".into(),
        now_ms: 1_000_000,
        local_now: now.parse().unwrap(),
    };
    let app = App {
        catalog: &catalog,
        licensing: &Gate,
        actor: &actor,
    };
    let request: Write =
        serde_json::from_value(json!({"op": "create_book", "edition": key, "title": "Buku"}))
            .unwrap();
    write(&mut conn, &app, &request).unwrap();
    let today = read(&conn, &app, &Read::Today).unwrap();
    today["cards"].as_array().unwrap().clone()
}

#[test]
fn before_the_first_day_the_first_card_of_a_book_carries_the_summary() {
    let cards = cards("2026-12-29T10:00:00");
    assert_eq!(cards[0]["offSeason"][0]["id"], "sisa", "{cards:?}");
    assert_eq!(
        cards[0]["offSeason"][0]["tiles"][0]["results"][0]["value"],
        "3"
    );
    assert!(cards[1..].iter().all(|c| c.get("offSeason").is_none()));
}

#[test]
fn on_a_day_of_the_calendar_it_is_not_there() {
    let cards = cards("2027-01-12T10:00:00");
    assert!(!cards.is_empty());
    assert!(
        cards.iter().all(|c| c.get("offSeason").is_none()),
        "{cards:?}"
    );
}

#[test]
fn a_block_that_does_not_exist_is_refused() {
    let problem = source("mulai.anggota").unwrap_err();
    assert!(problem.contains("today_off_season"), "{problem}");
}
