//! The reader library: private copies, notes that survive removal, and ranged reads.

use caf_core::cabook::{Actor, library, migrate};
use caf_core::db::open_encrypted;
use rusqlite::Connection;
use serde_json::json;

fn actor(now_ms: i64) -> Actor {
    Actor {
        profile_id: "p".into(),
        device_id: "d".into(),
        now_ms,
        local_now: chrono::NaiveDateTime::default(),
    }
}

fn setup() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = open_encrypted(&dir.path().join("db"), &"a".repeat(64)).unwrap();
    migrate(&mut conn).unwrap();
    (dir, conn)
}

#[test]
fn a_pdf_is_copied_once_and_its_notes_come_back_after_removal() {
    let (dir, mut conn) = setup();
    let source = dir.path().join("Buku Saya.pdf");
    let bytes = b"%PDF-1.7\n0123456789".to_vec();
    std::fs::write(&source, &bytes).unwrap();

    let id = library::import(&mut conn, &actor(1), dir.path(), &source).unwrap();
    let again = library::import(&mut conn, &actor(2), dir.path(), &source).unwrap();
    assert_eq!(id, again);
    assert_eq!(library::list(&conn).unwrap().len(), 1);
    assert_eq!(library::list(&conn).unwrap()[0].title, "Buku Saya");
    assert_eq!(
        std::fs::read(&source).unwrap(),
        bytes,
        "the original is untouched"
    );

    assert_eq!(
        library::chunk(&conn, dir.path(), &id, 0, 8).unwrap(),
        b"%PDF-1.7"
    );
    assert_eq!(
        library::chunk(&conn, dir.path(), &id, 9, 100).unwrap(),
        b"0123456789"
    );
    assert!(library::chunk(&conn, dir.path(), &id, 0, library::MAX_CHUNK + 1).is_err());

    library::set_state(&conn, &actor(3), &id, 2, 5, &json!({"zoom": 1.5})).unwrap();
    assert!(library::set_state(&conn, &actor(3), &id, 6, 5, &json!({})).is_err());
    assert_eq!(library::list(&conn).unwrap()[0].last_page, 2);

    let note = serde_json::from_value(json!({
        "kind": "highlight", "page": 2, "color": "yellow", "quote": "kata penting",
        "anchor": [[1.0, 2.0, 30.0, 12.0]], "body": "ingat"
    }))
    .unwrap();
    library::add_note(&mut conn, &actor(4), &id, &note).unwrap();
    let bare = serde_json::from_value(json!({"kind": "highlight", "page": 1})).unwrap();
    assert!(library::add_note(&mut conn, &actor(4), &id, &bare).is_err());

    library::remove(&mut conn, &actor(5), &id).unwrap();
    assert!(library::list(&conn).unwrap().is_empty());
    assert!(library::chunk(&conn, dir.path(), &id, 0, 8).is_err());
    assert_eq!(
        library::import(&mut conn, &actor(6), dir.path(), &source).unwrap(),
        id
    );
    assert_eq!(library::notes(&conn, &id).unwrap().len(), 1);
    let text = library::notes_markdown(&conn, &id).unwrap();
    assert!(
        text.contains("## Halaman 2") && text.contains("\"kata penting\": ingat"),
        "{text}"
    );
}

#[test]
fn a_file_that_is_not_a_pdf_is_refused() {
    let (dir, mut conn) = setup();
    let source = dir.path().join("foto.pdf");
    std::fs::write(&source, b"GIF89a").unwrap();
    assert!(library::import(&mut conn, &actor(1), dir.path(), &source).is_err());
    assert!(!dir.path().join("library").exists());
}
