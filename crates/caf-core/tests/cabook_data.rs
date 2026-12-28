//! The data layer on a real SQLCipher database, using the public sample edition.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use caf_core::cabook::catalog::{self, Catalog};
use caf_core::cabook::service::{self, App, CellAddress, Licensed, PageQuery, Read, Write};
use caf_core::cabook::{self, Actor, LicenseGate, data, store, view};
use license_v2::Status;
use rusqlite::Connection;
use serde_json::{Value, json};

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Gate(bool);

impl LicenseGate for Gate {
    fn may_write(&self, _: &str) -> bool {
        self.0
    }
}

impl Licensed for Gate {
    fn status_of(&self, _: &str) -> Status {
        if self.0 {
            Status::Licensed
        } else {
            Status::NotLicensed
        }
    }
}

struct World {
    dir: tempfile::TempDir,
    conn: Connection,
    catalog: Catalog,
    actor: Actor,
}

fn open(path: &std::path::Path) -> Connection {
    let mut conn = caf_core::db::open_encrypted(path, KEY).unwrap();
    cabook::migrate(&mut conn).unwrap();
    conn
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let conn = open(dir.path());
    let now = chrono::NaiveDate::from_ymd_opt(2027, 1, 12)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap();
    World {
        conn,
        dir,
        catalog: Catalog::sample(),
        actor: Actor {
            profile_id: "p1".into(),
            device_id: "d1".into(),
            now_ms: 1_800_000_000_000,
            local_now: now,
        },
    }
}

impl World {
    fn write(&mut self, licensed: bool, request: &Write) -> Result<Value, caf_core::CafError> {
        let gate = Gate(licensed);
        let app = App {
            catalog: &self.catalog,
            licensing: &gate,
            actor: &self.actor,
        };
        service::write(&mut self.conn, &app, request)
    }

    fn ok(&mut self, request: Write) -> Value {
        self.write(true, &request)
            .unwrap_or_else(|e| panic!("{request:?}: {e}"))
    }

    fn read(&self, request: &Read) -> Value {
        let gate = Gate(true);
        let app = App {
            catalog: &self.catalog,
            licensing: &gate,
            actor: &self.actor,
        };
        service::read(&self.conn, &app, request).unwrap_or_else(|e| panic!("{request:?}: {e}"))
    }

    fn page(&self, book: &str, page: &str, period: Option<&str>) -> Value {
        let query = PageQuery {
            page: page.into(),
            period: period.map(str::to_string),
            ..PageQuery::default()
        };
        self.read(&Read::Page {
            book: book.into(),
            query,
        })
    }

    fn book(&mut self) -> (String, String) {
        let book = self.ok(Write::CreateBook {
            edition: "contoh".into(),
            title: "Keluarga".into(),
        })["id"]
            .as_str()
            .unwrap()
            .to_string();
        let person = self.ok(Write::AddPerson {
            book: book.clone(),
            name: "Ayah".into(),
            role: "dewasa".into(),
        })["id"]
            .as_str()
            .unwrap()
            .to_string();
        (book, person)
    }

    fn count(&self, sql: &str) -> i64 {
        self.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }
}

fn block<'v>(view: &'v Value, id: &str) -> &'v Value {
    view["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap_or_else(|| panic!("no block {id} in {view}"))
}

fn check(period: &str, person: &str, item: &str) -> CellAddress {
    CellAddress {
        block: "hari.ceklis".into(),
        period: period.into(),
        person: person.into(),
        item: item.into(),
        field: "v".into(),
    }
}

#[test]
fn the_database_file_is_encrypted() {
    let w = world();
    let header = std::fs::read(caf_core::paths::db_path(w.dir.path())).unwrap();
    assert!(header.len() > 16);
    assert_ne!(&header[..15], b"SQLite format 3");
}

#[test]
fn a_tick_survives_reopening_and_clearing_can_be_refilled() {
    let mut w = world();
    let (book, person) = w.book();
    let set = |w: &mut World, value: Value| {
        w.ok(Write::SetEntry {
            book: book.clone(),
            at: check("D:2027-01-12", &person, "olahraga"),
            value,
        });
    };
    set(&mut w, json!("done"));
    w.conn = open(w.dir.path());
    let view = w.page(&book, "hari", Some("D:2027-01-12"));
    let cells = serde_json::to_string(&block(&view, "ceklis")["cells"]).unwrap();
    assert!(cells.contains(r#""value":"done""#), "{cells}");

    set(&mut w, Value::Null);
    assert_eq!(
        w.count("SELECT count(*) FROM entries WHERE deleted_at IS NULL"),
        0
    );
    set(&mut w, json!("done"));
    assert_eq!(
        w.count("SELECT count(*) FROM entries WHERE deleted_at IS NULL"),
        1
    );
    // Every write has its change-log line.
    assert!(w.count("SELECT count(*) FROM change_log WHERE entity = 'entries'") >= 3);
}

#[test]
fn a_future_day_a_wrong_person_and_an_unknown_item_are_refused() {
    let mut w = world();
    let (book, person) = w.book();
    for at in [
        check("D:2027-01-13", &person, "olahraga"),
        check("D:2027-01-12", "nobody", "olahraga"),
        check("D:2027-01-12", &person, "tidak-ada"),
        check("D:2040-01-12", &person, "olahraga"),
        check("M:2027-01", &person, "olahraga"),
    ] {
        let request = Write::SetEntry {
            book: book.clone(),
            at: at.clone(),
            value: json!("done"),
        };
        assert!(w.write(true, &request).is_err(), "{at:?} was accepted");
    }
    assert_eq!(w.count("SELECT count(*) FROM entries"), 0);
}

/// Every variant of `Write`. A new variant does not compile until it is listed here, so it
/// cannot be added without being called without a licence.
fn every_write(book: &str, person: &str) -> Vec<Write> {
    let book = book.to_string();
    let start = chrono::NaiveDate::from_ymd_opt(2027, 2, 8).unwrap();
    let all = vec![
        Write::CreateBook {
            edition: "contoh".into(),
            title: "x".into(),
        },
        Write::RenameBook {
            book: book.clone(),
            title: "x".into(),
        },
        Write::DeleteBook { book: book.clone() },
        Write::AddPerson {
            book: book.clone(),
            name: "x".into(),
            role: "anak".into(),
        },
        Write::UpdatePerson {
            book: book.clone(),
            id: person.into(),
            name: "x".into(),
            role: "anak".into(),
            hidden: true,
        },
        Write::SetEntry {
            book: book.clone(),
            at: check("D:2027-01-12", person, "olahraga"),
            value: json!("done"),
        },
        Write::SaveRecord {
            book: book.clone(),
            block: "bulan.agenda".into(),
            period: "M:2027-01".into(),
            person: String::new(),
            id: None,
            values: serde_json::Map::new(),
        },
        Write::DeleteRecord {
            book: book.clone(),
            id: "x".into(),
        },
        Write::AddItem {
            book: book.clone(),
            list: "pos".into(),
            label: "x".into(),
        },
        Write::ChangeItem {
            book: book.clone(),
            list: "pos".into(),
            key: "dapur".into(),
            label: None,
            sort: None,
            hidden: true,
        },
        Write::AddField {
            book,
            block: "mulai.profil".into(),
            label: "x".into(),
            kind: edition_format::FieldType::Text,
        },
        Write::SetMonthStart {
            edition: "contoh".into(),
            year: 1448,
            month: 9,
            start,
        },
    ];
    for w in &all {
        match w {
            Write::CreateBook { .. }
            | Write::RenameBook { .. }
            | Write::DeleteBook { .. }
            | Write::AddPerson { .. }
            | Write::UpdatePerson { .. }
            | Write::SetEntry { .. }
            | Write::SaveRecord { .. }
            | Write::DeleteRecord { .. }
            | Write::AddItem { .. }
            | Write::ChangeItem { .. }
            | Write::AddField { .. }
            | Write::SetMonthStart { .. } => {}
        }
    }
    all
}

#[test]
fn every_write_is_refused_without_a_licence_and_reading_still_works() {
    let mut w = world();
    let (book, person) = w.book();
    let before = w.count("SELECT count(*) FROM change_log");
    for request in every_write(&book, &person) {
        let error = w
            .write(false, &request)
            .expect_err(&format!("{request:?} was accepted"));
        assert!(
            error.to_string().contains("read only"),
            "{request:?}: {error}"
        );
    }
    assert_eq!(w.count("SELECT count(*) FROM change_log"), before);
    assert_eq!(w.page(&book, "mulai", None)["page"], "mulai");
}

#[test]
fn a_table_row_feeds_the_budget_and_totals_use_exact_decimals() {
    let mut w = world();
    let (book, _) = w.book();
    let plan = CellAddress {
        block: "bulan.anggaran".into(),
        period: "M:2027-01".into(),
        person: String::new(),
        item: "dapur".into(),
        field: "rencana".into(),
    };
    w.ok(Write::SetEntry {
        book: book.clone(),
        at: plan,
        value: json!("1500000"),
    });
    let values = json!({"uraian": "Beras", "pos": "dapur", "jumlah": "3", "harga": "33333"});
    w.ok(Write::SaveRecord {
        book: book.clone(),
        block: "hari.belanja".into(),
        period: "D:2027-01-12".into(),
        person: String::new(),
        id: None,
        values: values.as_object().unwrap().clone(),
    });
    let view = w.page(&book, "bulan", Some("M:2027-01"));
    // 3 x 33333, only in the row the expense was filed under.
    let cells = &block(&view, "anggaran")["cells"];
    assert_eq!(cells[0][0]["value"], "1500000", "{cells}");
    assert_eq!(cells[0][1]["value"], "99999", "{cells}");
    assert_eq!(cells[1][1]["value"], "0", "{cells}");
    let total = &block(&view, "rekap")["tiles"][0]["results"][0]["value"];
    assert_eq!(total, "99999", "{view}");
}

#[test]
fn a_user_item_and_a_hidden_item_keep_their_data() {
    let mut w = world();
    let (book, person) = w.book();
    let key = w.ok(Write::AddItem {
        book: book.clone(),
        list: "kebiasaan".into(),
        label: "Berkebun".into(),
    })["key"]
        .as_str()
        .unwrap()
        .to_string();
    w.ok(Write::SetEntry {
        book: book.clone(),
        at: check("D:2027-01-12", &person, &key),
        value: json!("done"),
    });
    let view = w.page(&book, "hari", Some("D:2027-01-12"));
    assert!(view.to_string().contains("Berkebun"));
    w.ok(Write::ChangeItem {
        book: book.clone(),
        list: "kebiasaan".into(),
        key: key.clone(),
        label: Some("Berkebun".into()),
        sort: None,
        hidden: true,
    });
    let view = w.page(&book, "hari", Some("D:2027-01-12"));
    assert!(!view.to_string().contains("Berkebun"));
    assert_eq!(
        w.count("SELECT count(*) FROM entries WHERE deleted_at IS NULL"),
        1
    );
}

#[test]
fn a_preview_shows_sample_data_and_writes_nothing() {
    let w = world();
    let before = w.count("SELECT count(*) FROM change_log");
    for page in ["mulai", "hari", "bulan"] {
        let view = w.read(&Read::Demo {
            edition: "contoh".into(),
            query: PageQuery {
                page: page.into(),
                ..PageQuery::default()
            },
        });
        assert_eq!(view["demo"], true);
        assert_eq!(view["writable"], false);
    }
    assert_eq!(w.count("SELECT count(*) FROM change_log"), before);
    assert_eq!(w.count("SELECT count(*) FROM books"), 0);
}

#[test]
fn loading_only_the_needed_days_shows_what_loading_everything_shows() {
    let mut w = world();
    w.actor.local_now = chrono::NaiveDate::from_ymd_opt(2027, 12, 31)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap();
    let (book, person) = w.book();
    // Ticks and expenses spread over the year, with runs across month borders.
    for day in [
        "01-30", "01-31", "02-01", "02-02", "06-15", "11-30", "12-01",
    ] {
        w.ok(Write::SetEntry {
            book: book.clone(),
            at: check(&format!("D:2027-{day}"), &person, "olahraga"),
            value: json!("done"),
        });
        let values = json!({"uraian": day, "pos": "dapur", "jumlah": "1", "harga": "1000"});
        w.ok(Write::SaveRecord {
            book: book.clone(),
            block: "hari.belanja".into(),
            period: format!("D:2027-{day}"),
            person: String::new(),
            id: None,
            values: values.as_object().unwrap().clone(),
        });
    }
    let head = data::book(&w.conn, &book).unwrap();
    let edition = w.catalog.get("contoh").unwrap();
    let hijri = store::hijri(&w.conn).unwrap();
    let today = w.actor.local_now.date();
    for (page, period) in [
        ("hari", "D:2027-02-01"),
        ("hari", "D:2027-06-15"),
        ("bulan", "M:2027-01"),
        ("bulan", "M:2027-02"),
        ("bulan", "M:2027-12"),
        ("mulai", "B"),
    ] {
        let request = view::PageRequest {
            page,
            period: Some(period),
            date: None,
            person: None,
            show_hidden: false,
        };
        let blocks = view::blocks_of(edition, page);
        let render = |reach: &data::Reach| {
            let loaded = data::load(&w.conn, edition, &head, &blocks, reach).unwrap();
            view::page(edition, &hijri, &loaded, w.actor.local_now, &request).unwrap()
        };
        let needed = view::reach(edition, &hijri, today, &request, &blocks);
        assert_eq!(
            render(&needed),
            render(&data::Reach::default()),
            "{page} {period}"
        );
    }
}

/// The sample edition as a later version: one item renamed, one added, one gone.
fn next_version() -> edition_format::Edition {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editions/contoh");
    let mut raw = catalog::read_source(&dir).unwrap();
    let mut manifest: Value = serde_json::from_slice(&raw["edition.json"]).unwrap();
    manifest["version"] = json!("99.0.0");
    let mut lists: Value = serde_json::from_slice(&raw["lists.json"]).unwrap();
    let items = lists["lists"]["kebiasaan"]["items"].as_array_mut().unwrap();
    items.retain(|i| i["key"] != "rencana-esok");
    let reading = items.iter_mut().find(|i| i["key"] == "membaca").unwrap();
    reading["label"]["id"] = json!("Membaca buku");
    items.push(json!({"key": "minum-air", "label": {"id": "Minum air", "en": "Drink water"}}));
    raw.insert(
        "edition.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    raw.insert("lists.json".into(), serde_json::to_vec(&lists).unwrap());
    edition_format::parse_and_validate(&raw).unwrap_or_else(|e| panic!("{e:#?}"))
}

#[test]
fn a_pack_update_keeps_user_items_and_every_tick() {
    let mut w = world();
    let (book, person) = w.book();
    let own = w.ok(Write::AddItem {
        book: book.clone(),
        list: "kebiasaan".into(),
        label: "Tahajud".into(),
    })["key"]
        .as_str()
        .unwrap()
        .to_string();
    for item in ["rencana-esok", own.as_str()] {
        w.ok(Write::SetEntry {
            book: book.clone(),
            at: check("D:2027-01-12", &person, item),
            value: json!("done"),
        });
    }
    let rows_before = w.count("SELECT count(*) FROM entries WHERE deleted_at IS NULL");

    w.catalog.add(next_version());

    let rows = |show_hidden: bool| {
        let view = w.read(&Read::Page {
            book: book.clone(),
            query: PageQuery {
                page: "hari".into(),
                period: Some("D:2027-01-12".into()),
                show_hidden,
                ..PageQuery::default()
            },
        });
        let grid = block(&view, "ceklis").clone();
        grid["rows"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(r, row)| {
                (
                    row["label"]["id"].as_str().unwrap().to_string(),
                    grid["cells"][r][0]["value"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let labels: Vec<String> = rows(false).into_iter().map(|r| r.0).collect();
    assert_eq!(labels, ["Olahraga", "Membaca buku", "Minum air", "Tahajud"]);
    let all = rows(true);
    assert!(all.contains(&("Tahajud".into(), json!("done"))), "{all:?}");
    // The dropped item is still readable, under its key.
    assert!(
        all.contains(&("rencana-esok".into(), json!("done"))),
        "{all:?}"
    );
    assert_eq!(
        w.count("SELECT count(*) FROM entries WHERE deleted_at IS NULL"),
        rows_before
    );
}
