//! The PDF reader's library: private copies of the user's PDF files, where the reader left
//! off, and their bookmarks, highlights, and notes. Reading is free: no licence is involved.

use super::{Actor, db_err, invalid};
use crate::error::{CafError, IoError};
use crate::sync;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const COLORS: [&str; 5] = ["yellow", "green", "blue", "pink", "purple"];
/// Largest slice of a file handed to the reader at once.
pub const MAX_CHUNK: u64 = 4 * 1024 * 1024;
const MAX_TEXT: usize = 20_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub title: String,
    pub size: u64,
    pub pages: Option<u32>,
    pub last_page: u32,
    /// Zoom, rotation, and layout as the reader stored them.
    pub view: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub id: String,
    pub kind: String,
    pub page: u32,
    pub color: Option<String>,
    pub quote: Option<String>,
    /// Rectangles in PDF coordinates, so they hold at any zoom and rotation.
    pub anchor: Option<Vec<[f32; 4]>>,
    pub body: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewNote {
    pub kind: String,
    pub page: u32,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub anchor: Option<Vec<[f32; 4]>>,
    #[serde(default)]
    pub body: String,
}

fn io_err(e: std::io::Error) -> CafError {
    CafError::Io(IoError::Generic(e.to_string()))
}

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("library")
}

fn file_of(conn: &Connection, data_dir: &Path, id: &str) -> Result<PathBuf, CafError> {
    let sha: String = conn
        .query_row(
            "SELECT sha256 FROM documents WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| invalid("unknown document"))?;
    // The hash names the file; anything else would let a restored row point elsewhere.
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("this document has a broken file reference"));
    }
    Ok(folder(data_dir).join(format!("{sha}.pdf")))
}

pub fn list(conn: &Connection) -> Result<Vec<Document>, CafError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, size_bytes, page_count, last_page, view_json FROM documents
             WHERE deleted_at IS NULL ORDER BY updated_at DESC, title",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| {
            let view: String = r.get(5)?;
            Ok(Document {
                id: r.get(0)?,
                title: r.get(1)?,
                size: r.get::<_, i64>(2)?.try_into().unwrap_or_default(),
                pages: r.get(3)?,
                last_page: r.get(4)?,
                view: serde_json::from_str(&view).unwrap_or(Value::Null),
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Copies a PDF into the library. The original is never touched. The same content is kept
/// once, and importing a removed document brings it back with its notes.
pub fn import(
    conn: &mut Connection,
    a: &Actor,
    data_dir: &Path,
    source: &Path,
) -> Result<String, CafError> {
    let bytes = fs::read(source).map_err(io_err)?;
    // The marker may follow a little leading junk; readers accept that.
    let head = bytes.get(..bytes.len().min(1024)).unwrap_or_default();
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(invalid("this file is not a PDF"));
    }
    let sha = hex::encode(Sha256::digest(&bytes));
    let library = folder(data_dir);
    fs::create_dir_all(&library).map_err(io_err)?;
    let target = library.join(format!("{sha}.pdf"));
    if fs::metadata(&target).map_or(true, |m| m.len() != bytes.len() as u64) {
        let part = library.join(format!("{sha}.part"));
        fs::write(&part, &bytes).map_err(io_err)?;
        fs::rename(&part, &target).map_err(io_err)?;
    }

    let title: String = source
        .file_stem()
        .map(|s| s.to_string_lossy().chars().take(200).collect())
        .unwrap_or_else(|| "PDF".to_string());
    let tx = conn.transaction().map_err(db_err)?;
    let known: Option<(String, i64)> = tx
        .query_row(
            "SELECT id, rev FROM documents WHERE sha256 = ?1 ORDER BY deleted_at IS NOT NULL LIMIT 1",
            [&sha],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let id = if let Some((id, rev)) = known {
        tx.execute(
            "UPDATE documents SET deleted_at = NULL, updated_at = ?1, rev = rev + 1 WHERE id = ?2",
            params![a.now_ms, id],
        )
        .map_err(db_err)?;
        sync::update(&tx, "documents", &id, rev + 1, &a.profile_id, &a.device_id)?;
        id
    } else {
        let id = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO documents (id, title, sha256, size_bytes, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, 'shared')",
            params![id, title, sha, bytes.len() as i64, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        sync::insert(&tx, "documents", &id, &a.profile_id, &a.device_id)?;
        id
    };
    tx.commit().map_err(db_err)?;
    Ok(id)
}

/// Takes a document off the list. The copy and the notes stay, so it can be brought back.
pub fn remove(conn: &mut Connection, a: &Actor, id: &str) -> Result<(), CafError> {
    soft_delete(conn, a, "documents", id)
}

fn soft_delete(conn: &mut Connection, a: &Actor, table: &str, id: &str) -> Result<(), CafError> {
    let tx = conn.transaction().map_err(db_err)?;
    let rev: i64 = tx
        .query_row(
            &format!("SELECT rev FROM {table} WHERE id = ?1 AND deleted_at IS NULL"),
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| invalid("this entry no longer exists"))?;
    tx.execute(
        &format!(
            "UPDATE {table} SET deleted_at = ?1, updated_at = ?1, rev = rev + 1 WHERE id = ?2"
        ),
        params![a.now_ms, id],
    )
    .map_err(db_err)?;
    sync::soft_delete(&tx, table, id, rev + 1, &a.profile_id, &a.device_id)?;
    tx.commit().map_err(db_err)
}

/// Remembers where the reader is. Not logged for sync: it is the state of this device.
pub fn set_state(
    conn: &Connection,
    a: &Actor,
    id: &str,
    last_page: u32,
    pages: u32,
    view: &Value,
) -> Result<(), CafError> {
    if last_page < 1 || last_page > pages.max(1) {
        return Err(invalid("page out of range"));
    }
    let view = view.to_string();
    if view.len() > MAX_TEXT {
        return Err(invalid("view state too large"));
    }
    let changed = conn
        .execute(
            "UPDATE documents SET last_page = ?1, page_count = ?2, view_json = ?3, updated_at = ?4
             WHERE id = ?5 AND deleted_at IS NULL",
            params![last_page, pages, view, a.now_ms, id],
        )
        .map_err(db_err)?;
    if changed == 0 {
        return Err(invalid("unknown document"));
    }
    Ok(())
}

/// A slice of a document's file, shorter at the end of the file.
pub fn chunk(
    conn: &Connection,
    data_dir: &Path,
    id: &str,
    offset: u64,
    length: u64,
) -> Result<Vec<u8>, CafError> {
    if length > MAX_CHUNK {
        return Err(invalid("chunk too large"));
    }
    let mut file = fs::File::open(file_of(conn, data_dir, id)?).map_err(io_err)?;
    file.seek(SeekFrom::Start(offset)).map_err(io_err)?;
    let mut out = Vec::new();
    file.take(length).read_to_end(&mut out).map_err(io_err)?;
    Ok(out)
}

pub fn notes(conn: &Connection, document: &str) -> Result<Vec<Note>, CafError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, kind, page, color, quote, anchor_json, body FROM document_notes
             WHERE document_id = ?1 AND deleted_at IS NULL ORDER BY page, created_at, id",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map([document], |r| {
            let anchor: Option<String> = r.get(5)?;
            Ok(Note {
                id: r.get(0)?,
                kind: r.get(1)?,
                page: r.get(2)?,
                color: r.get(3)?,
                quote: r.get(4)?,
                anchor: anchor.and_then(|a| serde_json::from_str(&a).ok()),
                body: r.get(6)?,
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

fn check_text(color: Option<&str>, quote: Option<&str>, body: &str) -> Result<(), CafError> {
    if color.is_some_and(|c| !COLORS.contains(&c)) {
        return Err(invalid("unknown colour"));
    }
    if body.len() > MAX_TEXT || quote.is_some_and(|q| q.len() > MAX_TEXT) {
        return Err(invalid("text too long"));
    }
    Ok(())
}

pub fn add_note(
    conn: &mut Connection,
    a: &Actor,
    document: &str,
    note: &NewNote,
) -> Result<String, CafError> {
    if !["bookmark", "highlight", "note"].contains(&note.kind.as_str()) || note.page < 1 {
        return Err(invalid("unknown kind of note"));
    }
    check_text(note.color.as_deref(), note.quote.as_deref(), &note.body)?;
    let rects = note.anchor.as_deref().unwrap_or_default();
    if note.kind == "highlight" && (rects.is_empty() || note.color.is_none()) {
        return Err(invalid("a highlight needs a place and a colour"));
    }
    if rects.len() > 500 || rects.iter().flatten().any(|v| !v.is_finite()) {
        return Err(invalid("bad highlight place"));
    }
    let anchor = (!rects.is_empty()).then(|| serde_json::json!(rects).to_string());
    let tx = conn.transaction().map_err(db_err)?;
    tx.query_row(
        "SELECT 1 FROM documents WHERE id = ?1 AND deleted_at IS NULL",
        [document],
        |_| Ok(()),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| invalid("unknown document"))?;
    let id = uuid::Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO document_notes (id, document_id, kind, page, color, quote, anchor_json, body, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10, ?11, 'shared')",
        params![id, document, note.kind, note.page, note.color, note.quote, anchor, note.body, a.now_ms, a.device_id, a.profile_id],
    )
    .map_err(db_err)?;
    sync::insert(&tx, "document_notes", &id, &a.profile_id, &a.device_id)?;
    tx.commit().map_err(db_err)?;
    Ok(id)
}

pub fn update_note(
    conn: &mut Connection,
    a: &Actor,
    id: &str,
    body: &str,
    color: Option<&str>,
) -> Result<(), CafError> {
    check_text(color, None, body)?;
    let tx = conn.transaction().map_err(db_err)?;
    let rev: i64 = tx
        .query_row(
            "SELECT rev FROM document_notes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| invalid("this entry no longer exists"))?;
    tx.execute(
        "UPDATE document_notes SET body = ?1, color = COALESCE(?2, color), updated_at = ?3, rev = rev + 1 WHERE id = ?4",
        params![body, color, a.now_ms, id],
    )
    .map_err(db_err)?;
    sync::update(
        &tx,
        "document_notes",
        id,
        rev + 1,
        &a.profile_id,
        &a.device_id,
    )?;
    tx.commit().map_err(db_err)
}

pub fn delete_note(conn: &mut Connection, a: &Actor, id: &str) -> Result<(), CafError> {
    soft_delete(conn, a, "document_notes", id)
}

/// The notes of one document as Markdown, ordered by page.
pub fn notes_markdown(conn: &Connection, document: &str) -> Result<String, CafError> {
    let title: String = conn
        .query_row(
            "SELECT title FROM documents WHERE id = ?1 AND deleted_at IS NULL",
            [document],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| invalid("unknown document"))?;
    let mut out = format!("# {title}\n");
    let mut page = 0;
    for note in notes(conn, document)? {
        if note.page != page {
            page = note.page;
            out.push_str(&format!("\n## Halaman {page}\n\n"));
        }
        match note.kind.as_str() {
            "bookmark" => out.push_str("- Penanda"),
            "highlight" => out.push_str(&format!(
                "- Sorotan: \"{}\"",
                note.quote.unwrap_or_default().replace('\n', " ")
            )),
            _ => out.push_str("- Catatan"),
        }
        if !note.body.is_empty() {
            out.push_str(&format!(": {}", note.body.replace('\n', "\n  ")));
        }
        out.push('\n');
    }
    Ok(out)
}
