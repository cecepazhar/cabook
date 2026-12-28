//! Gate 7: backup, restore and the app lock on real encrypted databases in temporary folders.

use caf_core::cabook::archive::{self, Sealer};
use caf_core::cabook::{lock, migrate};
use caf_core::db::open_encrypted;
use rusqlite::{Connection, params};
use std::fs;
use std::path::{Path, PathBuf};

const KEY_A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const KEY_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
const PASSWORD: &str = "kata sandi cadangan";
const DAY: i64 = 24 * 3600 * 1000;
const NOW: i64 = 1_800_000_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cabook-{name}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn database(dir: &Path, key: &str) -> Connection {
    let mut conn = open_encrypted(dir, key).unwrap();
    migrate(&mut conn).unwrap();
    conn
}

/// A book with a person, an entry and a record for each of the four editions.
fn fill(conn: &Connection) {
    for (n, edition) in ["ramadan", "financial", "agenda", "anak"]
        .iter()
        .enumerate()
    {
        let book = format!("book-{edition}");
        conn.execute(
            "INSERT INTO books VALUES (?1, ?2, '1.0.0', ?2, '{}', ?3, ?3, NULL, 1, 'd', 'p', 'shared')",
            params![book, edition, NOW],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO people VALUES (?1, ?2, 'Ayah', 'dewasa', 0, 0, 1, 1, NULL, 1, 'd', 'p', 'shared')",
            params![format!("person-{n}"), book],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO entries VALUES (?1, ?2, 'a.b', 'D:2027-01-01', '', '', 'f', NULL, '12500.50', 1, 1, NULL, 1, 'd', 'p', 'shared')",
            params![format!("entry-{n}"), book],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO records VALUES (?1, ?2, 'a.t', 'M:2027-01', '', 0, '{\"judul\":\"x\"}', 1, 1, NULL, 1, 'd', 'p', 'shared')",
            params![format!("record-{n}"), book],
        )
        .unwrap();
    }
}

/// Every row of every table that a backup should carry.
fn logical(conn: &Connection) -> String {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .filter(|n: &String| {
            ![
                "schema_version",
                "license_tokens",
                "license_clock",
                "edition_packs",
            ]
            .contains(&n.as_str())
                && !n.starts_with("sqlite_")
                && !n.starts_with("ai_habits_fts")
        })
        .collect();
    let mut out = String::new();
    for table in tables {
        let mut stmt = conn.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let width = stmt.column_count();
        let mut rows: Vec<String> = stmt
            .query_map([], |r| {
                (0..width)
                    .map(|i| r.get_ref(i).map(|v| format!("{v:?}")))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|cells| cells.join("|"))
            })
            .unwrap()
            .map(Result::unwrap)
            .filter(|row| !row.contains("cabook.backup."))
            .collect();
        rows.sort();
        out.push_str(&format!("{table}: {rows:?}\n"));
    }
    out
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn backup_wipe_restore_gives_the_same_data_and_no_licence() {
    let (old, new, out) = (temp("old"), temp("new"), temp("out"));
    let source = database(&old, KEY_A);
    fill(&source);
    source
        .execute_batch(
            "INSERT INTO license_tokens VALUES ('K', 'p', 's', 1, 1);
             INSERT INTO license_clock VALUES (1, 99);",
        )
        .unwrap();
    let pdf = format!("{}.pdf", "a".repeat(64));
    fs::create_dir_all(old.join("library")).unwrap();
    fs::write(old.join("library").join(&pdf), b"%PDF-test").unwrap();

    let file = out.join("satu.cabook");
    let sealer = Sealer::new(PASSWORD).unwrap();
    archive::create(&source, &old, &sealer, true, &file, NOW).unwrap();
    let raw = fs::read(&file).unwrap();
    assert!(
        !raw.windows(4).any(|w| w == b"Ayah"),
        "data is not encrypted"
    );

    let mut target = database(&new, KEY_B);
    let safety = archive::restore(&mut target, &new, &file, PASSWORD, NOW).unwrap();
    assert_eq!(logical(&source), logical(&target));
    assert_eq!(count(&target, "books"), 4);
    assert_eq!(count(&target, "license_tokens"), 0);
    assert_eq!(count(&target, "license_clock"), 0);
    assert_eq!(
        fs::read(new.join("library").join(&pdf)).unwrap(),
        b"%PDF-test"
    );
    assert!(safety.is_file());
}

#[test]
fn a_bad_file_or_a_full_disk_leaves_the_data_alone() {
    let (old, new, out) = (temp("old"), temp("new"), temp("out"));
    let source = database(&old, KEY_A);
    fill(&source);
    let file = out.join("satu.cabook");
    archive::create(
        &source,
        &old,
        &Sealer::new(PASSWORD).unwrap(),
        false,
        &file,
        NOW,
    )
    .unwrap();

    let mut target = database(&new, KEY_B);
    target
        .execute_batch(
            "INSERT INTO books VALUES ('mine', 'contoh', '1', 'mine', '{}', 1, 1, NULL, 1, 'd', 'p', 'shared')",
        )
        .unwrap();
    let before = logical(&target);

    assert!(archive::restore(&mut target, &new, &file, "kata sandi yang salah", NOW).is_err());

    let good = fs::read(&file).unwrap();
    let mut damaged = good.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 1;
    for (name, bytes) in [("byte", damaged), ("cut", good[..good.len() - 40].to_vec())] {
        let bad = out.join(name);
        fs::write(&bad, bytes).unwrap();
        assert!(
            archive::restore(&mut target, &new, &bad, PASSWORD, NOW).is_err(),
            "{name}"
        );
    }

    // The safety copy cannot be written (here: its folder is a file, as a full disk would fail).
    fs::write(new.join("safety"), b"").unwrap();
    assert!(archive::restore(&mut target, &new, &file, PASSWORD, NOW).is_err());
    assert_eq!(before, logical(&target));

    // A backup that cannot be completed leaves no half file and keeps the old one.
    let blocked = out.join("blocked.cabook");
    fs::create_dir_all(&blocked).unwrap();
    assert!(
        archive::create(
            &source,
            &old,
            &Sealer::new(PASSWORD).unwrap(),
            false,
            &blocked,
            NOW
        )
        .is_err()
    );
    assert!(!out.join("blocked.cabook.part").exists());
}

#[test]
fn a_backup_from_an_older_schema_restores_and_a_newer_one_is_refused() {
    let (old, new, out) = (temp("old"), temp("new"), temp("out"));
    // A database that only had the first product migration.
    let mut source = open_encrypted(&old, KEY_A).unwrap();
    caf_core::migrations::run_product_migrations(
        &mut source,
        &caf_core::cabook::PRODUCT_MIGRATIONS[..1],
    )
    .unwrap();
    fill(&source);
    let file = out.join("lama.cabook");
    archive::create(
        &source,
        &old,
        &Sealer::new(PASSWORD).unwrap(),
        false,
        &file,
        NOW,
    )
    .unwrap();

    let mut target = database(&new, KEY_B);
    archive::restore(&mut target, &new, &file, PASSWORD, NOW).unwrap();
    assert_eq!(count(&target, "entries"), 4);
    let index: i64 = target
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'ix_entries_page'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the current schema is kept");

    let newer = out.join("baru.cabook");
    archive::create(
        &target,
        &new,
        &Sealer::new(PASSWORD).unwrap(),
        false,
        &newer,
        NOW,
    )
    .unwrap();
    assert!(archive::restore(&mut source, &old, &newer, PASSWORD, NOW).is_err());
}

#[test]
fn weekly_backup_keeps_eight_and_reminds_after_thirty_days() {
    let (dir, folder) = (temp("data"), temp("backups"));
    let conn = database(&dir, KEY_A);
    assert!(
        !archive::status(&conn, NOW).unwrap().remind,
        "nothing to lose yet"
    );
    fill(&conn);
    assert!(!archive::status(&conn, NOW + 29 * DAY).unwrap().remind);
    assert!(archive::status(&conn, NOW + 31 * DAY).unwrap().remind);

    for foreign in ["foto.jpg", "cabook-auto-catatan.cabook", "satu.cabook"] {
        fs::write(folder.join(foreign), b"mine").unwrap();
    }
    assert!(!archive::run_due(&conn, &dir, NOW).unwrap(), "not set up");
    // A backup made by hand does not put off the first file in the weekly folder.
    archive::mark_done(&conn, NOW).unwrap();
    archive::schedule(&conn, &folder, PASSWORD).unwrap();
    for week in 0..11 {
        assert!(archive::run_due(&conn, &dir, NOW + week * 7 * DAY).unwrap());
        assert!(!archive::run_due(&conn, &dir, NOW + week * 7 * DAY + DAY).unwrap());
    }
    let names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), archive::KEEP + 3, "{names:?}");
    assert!(!archive::status(&conn, NOW + 71 * DAY).unwrap().remind);

    // The automatic file opens with the password that was given once.
    let newest = names
        .iter()
        .filter(|n| n.starts_with("cabook-auto-2"))
        .max()
        .unwrap();
    let other = temp("other");
    let mut target = database(&other, KEY_B);
    archive::restore(&mut target, &other, &folder.join(newest), PASSWORD, NOW).unwrap();
    assert_eq!(count(&target, "books"), 4);
    // The restore did not bring the schedule of the other computer.
    assert!(archive::status(&target, NOW).unwrap().folder.is_none());

    // A failing run is remembered.
    fs::remove_dir_all(&folder).unwrap();
    assert!(archive::run_due(&conn, &dir, NOW + 200 * DAY).is_err());
    assert!(archive::status(&conn, NOW).unwrap().error.is_some());
}

#[test]
fn lock_recovery_and_the_way_back_keep_the_data_openable() {
    use caf_core::keyring;
    let dir = temp("lock");
    let secret = "a".repeat(64);
    let setup = keyring::initialize_vault_keyring(&secret).unwrap();
    keyring::save(&dir, &setup.keyring).unwrap();
    fs::write(dir.join("device_unlock.key"), &secret).unwrap();
    let dek = *setup.keys.dek;
    let opens = |password: &str| {
        keyring::unwrap_with_password(&keyring::load(&dir).unwrap(), password)
            .map(|k| *k.dek == dek)
            .unwrap_or(false)
    };

    assert!(!lock::enabled(&dir));
    assert!(lock::prepare(&dir, "pendek").is_err());
    let words = lock::prepare(&dir, PASSWORD).unwrap();
    assert_eq!(words.split(' ').count(), 24);
    assert!(lock::confirm(&dir, "salah semua").is_err());
    assert!(
        opens(&secret),
        "nothing changes before the code is confirmed"
    );
    lock::confirm(&dir, &words.to_uppercase()).unwrap();
    assert!(lock::enabled(&dir));
    assert!(opens(PASSWORD) && !opens(&secret));

    assert!(lock::recover(&dir, &words.replace(' ', "  "), "pendek").is_err());
    lock::recover(&dir, &words, "kata sandi baru sekali").unwrap();
    assert!(opens("kata sandi baru sekali") && !opens(PASSWORD));

    assert!(lock::disable(&dir, PASSWORD).is_err());
    assert!(lock::enabled(&dir));
    lock::disable(&dir, "kata sandi baru sekali").unwrap();
    assert!(!lock::enabled(&dir));
    let device = fs::read_to_string(dir.join("device_unlock.key")).unwrap();
    assert!(opens(&device));
}
