//! Gate 3: a killed writer loses no acknowledged write, and a large book still opens fast.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use caf_core::cabook::catalog::Catalog;
use caf_core::cabook::service::{self, App, CellAddress, Licensed, PageQuery, Read, Write};
use caf_core::cabook::{self, Actor, LicenseGate};
use license_v2::Status;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const CHILD: &str = "CABOOK_GATE3_CHILD";
const WRITES: usize = 1000;
const ROUNDS: usize = 20;

struct Owned;

impl LicenseGate for Owned {
    fn may_write(&self, _: &str) -> bool {
        true
    }
}

impl Licensed for Owned {
    fn status_of(&self, _: &str) -> Status {
        Status::Licensed
    }
}

fn open(dir: &Path) -> Connection {
    let mut conn = caf_core::db::open_encrypted(dir, KEY).unwrap();
    cabook::migrate(&mut conn).unwrap();
    conn
}

fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2027, 1, 12).unwrap()
}

fn actor() -> Actor {
    Actor {
        profile_id: "p1".into(),
        device_id: "d1".into(),
        now_ms: 1_800_000_000_000,
        local_now: today().and_hms_opt(20, 0, 0).unwrap(),
    }
}

fn write(conn: &mut Connection, catalog: &Catalog, request: &Write) -> Value {
    let mut actor = actor();
    // Late in the year, so every day of it may be ticked.
    actor.local_now = chrono::NaiveDate::from_ymd_opt(2027, 12, 31)
        .unwrap()
        .and_hms_opt(20, 0, 0)
        .unwrap();
    let app = App {
        catalog,
        licensing: &Owned,
        actor: &actor,
    };
    service::write(conn, &app, request).unwrap_or_else(|e| panic!("{request:?}: {e}"))
}

fn book(conn: &mut Connection, catalog: &Catalog) -> (String, String) {
    let id = |v: Value| v["id"].as_str().unwrap().to_string();
    let book = id(write(
        conn,
        catalog,
        &Write::CreateBook {
            edition: "contoh".into(),
            title: "Gerbang".into(),
        },
    ));
    let person = id(write(
        conn,
        catalog,
        &Write::AddPerson {
            book: book.clone(),
            name: "Ayah".into(),
            role: "dewasa".into(),
        },
    ));
    (book, person)
}

const ITEMS: [&str; 3] = ["olahraga", "membaca", "rencana-esok"];

/// Write number `i` ticks one item of one day of the book's first year.
fn slot(i: usize) -> (String, &'static str) {
    let first = chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    let day = first + chrono::Days::new((i / ITEMS.len()) as u64);
    (format!("D:{day}"), ITEMS[i % ITEMS.len()])
}

/// Runs only when the kill test starts it as a child process.
#[test]
fn kill_child_writer() {
    let Some(dir) = std::env::var_os(CHILD) else {
        return;
    };
    let catalog = Catalog::sample();
    let mut conn = open(Path::new(&dir));
    let (book, person) = book(&mut conn, &catalog);
    let mut out = std::io::stdout();
    for i in 0..WRITES {
        let (period, item) = slot(i);
        let request = Write::SetEntry {
            book: book.clone(),
            at: CellAddress {
                block: "hari.ceklis".into(),
                period,
                person: person.clone(),
                item: item.into(),
                field: "v".into(),
            },
            // "membaca" has its own states.
            value: json!(if item == "membaca" { "penuh" } else { "done" }),
        };
        write(&mut conn, &catalog, &request);
        // The write has returned, so it is acknowledged.
        writeln!(out, "ack {i}").unwrap();
        out.flush().unwrap();
    }
}

#[test]
fn a_killed_writer_keeps_every_acknowledged_write() {
    for round in 0..ROUNDS {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["kill_child_writer", "--exact", "--nocapture"])
            .env(CHILD, dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // A different point each round, never the last write.
        let kill_at = 1 + (round * 97 + 13) % (WRITES - 100);
        let mut acked = Vec::new();
        let mut killed = false;
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let line = line.unwrap();
            // The harness prints its own lines, so look for the marker inside them.
            if let Some(i) = line.split("ack ").nth(1).and_then(|n| n.parse().ok()) {
                let i: usize = i;
                acked.push(i);
            }
            if !killed && acked.len() >= kill_at {
                child.kill().unwrap();
                killed = true;
            }
        }
        child.wait().unwrap();
        assert!(killed, "round {round}: the writer stopped by itself");
        assert!(acked.len() < WRITES, "round {round}: killed too late");

        let conn = open(dir.path());
        let ok: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ok, "ok", "round {round}");
        let mut find = conn
            .prepare(
                "SELECT count(*) FROM entries
                 WHERE period_key = ?1 AND item_key = ?2 AND deleted_at IS NULL",
            )
            .unwrap();
        for i in &acked {
            let (period, item) = slot(*i);
            let found: i64 = find.query_row([&period, item], |r| r.get(0)).unwrap();
            assert_eq!(
                found, 1,
                "round {round}: write {i} was acknowledged and is gone"
            );
        }
        println!("round {round}: {} acknowledged, all present", acked.len());
    }
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "the time budget is for release builds: run with --release"
)]
fn a_page_of_a_book_with_100_000_entries_opens_in_200_ms() {
    let catalog = Catalog::sample();
    let dir = tempfile::tempdir().unwrap();
    let mut conn = open(dir.path());
    let (book, person) = book(&mut conn, &catalog);
    // 100,000 ticks: 4,000 days, 5 items, 5 persons.
    conn.execute(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 99999)
         INSERT INTO entries (id, book_id, block_ref, period_key, person_id, item_key, field_key,
            value_text, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
         SELECT 'g' || i, ?1, 'hari.ceklis', 'D:' || date('2027-01-12', '-' || (i / 25) || ' days'),
            CASE i % 5 WHEN 0 THEN ?2 ELSE 'x' || (i % 5) END,
            CASE (i / 5) % 5 WHEN 0 THEN 'olahraga' ELSE 'k' || ((i / 5) % 5) END,
            'v', 'done', 0, 0, 'd1', 'p1', 'shared' FROM n",
        rusqlite::params![book, person],
    )
    .unwrap();

    let actor = actor();
    let app = App {
        catalog: &catalog,
        licensing: &Owned,
        actor: &actor,
    };
    for page in ["hari", "bulan"] {
        let request = Read::Page {
            book: book.clone(),
            query: PageQuery {
                page: page.into(),
                ..PageQuery::default()
            },
        };
        let mut times: Vec<u128> = (0..5)
            .map(|_| {
                let start = Instant::now();
                let view = service::read(&conn, &app, &request).unwrap();
                assert_eq!(view["page"], page);
                start.elapsed().as_millis()
            })
            .collect();
        times.sort_unstable();
        println!("page {page}: median {} ms, all {times:?}", times[2]);
        assert!(times[2] <= 200, "page {page}: {times:?} ms");
    }
}
