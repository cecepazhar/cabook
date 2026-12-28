//! The `.cabook` backup file: a ZIP holding `manifest.json`, the encrypted database dump
//! `vault.cafbak` and, if asked for, the PDFs of the reader library. The PDFs are not encrypted.
//!
//! A restore verifies the whole file first, keeps a safety copy of the current data, and
//! replaces the database in one transaction. Licence data is never part of it.

use super::{db_err, invalid};
use crate::backup::{self, BackupPayload, LOCAL_TABLES, TableDump};
use crate::error::{CafError, IoError};
use aes_gcm::aead::{OsRng, rand_core::RngCore};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params_from_iter, types::Value as Sql};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const FORMAT: u32 = 1;
const VAULT: &str = "vault.cafbak";
const MANIFEST: &str = "manifest.json";
/// Automatic files kept in the backup folder.
pub const KEEP: usize = 8;
const AUTO_PREFIX: &str = "cabook-auto-";
const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;
const REMIND_MS: i64 = 30 * 24 * 3600 * 1000;
/// Settings of this installation in `app_kv`; a backup neither carries nor replaces them.
const LOCAL_KEYS: &str = "cabook.backup.";
/// The AI key and settings of this computer stay here too.
const AI_KEYS: &str = "cabook.ai.";

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    kind: String,
    format: u32,
    app_version: String,
    created_at: i64,
    /// Name in the ZIP to SHA-256.
    files: BTreeMap<String, String>,
}

/// A password turned into a key once, so it is never stored.
pub struct Sealer {
    salt: [u8; 32],
    key: Zeroizing<[u8; 32]>,
}

impl Sealer {
    pub fn new(password: &str) -> Result<Self, CafError> {
        if password.chars().count() < crate::vault::MIN_PASSWORD_LEN {
            return Err(invalid("the backup password needs at least 12 characters"));
        }
        let mut salt = [0u8; 32];
        OsRng.fill_bytes(&mut salt);
        let key = backup::passphrase_key(password, &salt)?;
        Ok(Self { salt, key })
    }
}

fn io_err(e: std::io::Error) -> CafError {
    CafError::Io(IoError::Generic(e.to_string()))
}

fn zip_err(e: zip::result::ZipError) -> CafError {
    invalid(format!("not a readable backup file: {e}"))
}

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn library_name(name: &str) -> bool {
    name.strip_suffix(".pdf")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn schema(conn: &Connection) -> Result<i32, CafError> {
    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |r| r.get(0),
    )
    .map_err(db_err)
}

fn dump(conn: &Connection, now_ms: i64) -> Result<BackupPayload, CafError> {
    let mut tables = backup::dump_database_tables(conn)?;
    for table in tables.iter_mut().filter(|t| t.name == "app_kv") {
        table.rows.retain(|row| {
            !row.first()
                .and_then(serde_json::Value::as_str)
                .is_some_and(|k| k.starts_with(LOCAL_KEYS) || k.starts_with(AI_KEYS))
        });
    }
    Ok(BackupPayload {
        app_id: backup::APP_ID.to_string(),
        schema_version: schema(conn)?,
        created_at: u64::try_from(now_ms / 1000).unwrap_or(0),
        tables,
    })
}

/// Writes a backup to `dest`. An existing file there is replaced only by a complete, readable
/// new one.
pub fn create(
    conn: &Connection,
    data_dir: &Path,
    sealer: &Sealer,
    include_library: bool,
    dest: &Path,
    now_ms: i64,
) -> Result<(), CafError> {
    let mut files: Vec<(String, Vec<u8>)> = vec![(
        VAULT.to_string(),
        backup::seal(&dump(conn, now_ms)?, &sealer.salt, &sealer.key)?,
    )];
    if include_library {
        let library = data_dir.join("library");
        if library.is_dir() {
            for entry in fs::read_dir(&library).map_err(io_err)? {
                let entry = entry.map_err(io_err)?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if library_name(&name) {
                    let bytes = fs::read(entry.path()).map_err(io_err)?;
                    files.push((format!("library/{name}"), bytes));
                }
            }
        }
    }
    let manifest = Manifest {
        kind: "backup".into(),
        format: FORMAT,
        app_version: env!("CARGO_PKG_VERSION").into(),
        created_at: now_ms,
        files: files.iter().map(|(n, b)| (n.clone(), sha(b))).collect(),
    };
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let manifest = serde_json::to_vec_pretty(&manifest).map_err(|e| invalid(e.to_string()))?;
    for (name, bytes) in std::iter::once((MANIFEST.to_string(), manifest)).chain(files) {
        zip.start_file(name, options).map_err(zip_err)?;
        zip.write_all(&bytes).map_err(io_err)?;
    }
    let bytes = zip.finish().map_err(zip_err)?.into_inner();
    write_atomic(dest, &bytes)
}

fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), CafError> {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let written = File::create(&part)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&part, dest));
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written.map_err(io_err)
}

struct Verified {
    payload: BackupPayload,
    library: Vec<(String, Vec<u8>)>,
}

fn read_backup(path: &Path, password: &str) -> Result<Verified, CafError> {
    let file = File::open(path).map_err(io_err)?;
    let mut zip = ZipArchive::new(file).map_err(zip_err)?;
    let mut read = |name: &str| -> Result<Vec<u8>, CafError> {
        let mut entry = zip.by_name(name).map_err(zip_err)?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(io_err)?;
        Ok(bytes)
    };
    let manifest: Manifest = serde_json::from_slice(&read(MANIFEST)?)
        .map_err(|_| invalid("the backup manifest is damaged"))?;
    if manifest.kind != "backup" {
        return Err(invalid("this .cabook file is not a backup"));
    }
    if manifest.format > FORMAT {
        return Err(invalid("this backup was made by a newer CABook"));
    }
    let mut vault = None;
    let mut library = Vec::new();
    for (name, hash) in &manifest.files {
        let bytes = read(name)?;
        if &sha(&bytes) != hash {
            return Err(invalid("the backup file is damaged"));
        }
        match name.strip_prefix("library/") {
            Some(pdf) if library_name(pdf) => library.push((pdf.to_string(), bytes)),
            None if name == VAULT => vault = Some(bytes),
            _ => return Err(invalid("the backup holds an unexpected file")),
        }
    }
    let vault = vault.ok_or_else(|| invalid("the backup holds no data"))?;
    let payload = backup::open_sealed(&vault, password)?;
    Ok(Verified { payload, library })
}

fn columns_of(conn: &Connection, table: &str) -> Result<BTreeSet<String>, CafError> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info(?1)")
        .map_err(db_err)?;
    let names = stmt
        .query_map([table], |r| r.get::<_, String>(0))
        .map_err(db_err)?
        .collect::<Result<_, _>>()
        .map_err(db_err)?;
    Ok(names)
}

fn cell(value: &serde_json::Value) -> Result<Sql, CafError> {
    use base64::Engine;
    use serde_json::Value as Json;
    Ok(match value {
        Json::Null => Sql::Null,
        Json::Bool(b) => Sql::Integer(i64::from(*b)),
        Json::Number(n) => n
            .as_i64()
            .map(Sql::Integer)
            .or_else(|| n.as_f64().map(Sql::Real))
            .ok_or_else(|| invalid("a number in the backup is out of range"))?,
        Json::String(s) => Sql::Text(s.clone()),
        Json::Object(map) => Sql::Blob(
            map.get("$b64")
                .and_then(Json::as_str)
                .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
                .ok_or_else(|| invalid("a value in the backup is damaged"))?,
        ),
        Json::Array(_) => return Err(invalid("a value in the backup is damaged")),
    })
}

fn replace_tables(conn: &mut Connection, tables: &[TableDump]) -> Result<(), CafError> {
    // Names and columns come from the file: only those this database already has are used.
    let current: BTreeSet<String> = backup::dump_database_tables(conn)?
        .into_iter()
        .map(|t| t.name)
        .collect();
    for table in tables {
        if !current.contains(&table.name) {
            return Err(invalid(format!("unknown table in backup: {}", table.name)));
        }
        let known = columns_of(conn, &table.name)?;
        if table.columns.iter().any(|c| !known.contains(c)) {
            return Err(invalid(format!("unknown column in {}", table.name)));
        }
    }
    let tx = conn.transaction().map_err(db_err)?;
    for name in current
        .iter()
        .filter(|n| !LOCAL_TABLES.contains(&n.as_str()))
    {
        let keep = if name == "app_kv" {
            format!(" WHERE key NOT LIKE '{LOCAL_KEYS}%' AND key NOT LIKE '{AI_KEYS}%'")
        } else {
            String::new()
        };
        tx.execute(&format!("DELETE FROM \"{name}\"{keep}"), [])
            .map_err(db_err)?;
    }
    for table in tables {
        if LOCAL_TABLES.contains(&table.name.as_str()) || table.columns.is_empty() {
            continue;
        }
        let columns: Vec<String> = table.columns.iter().map(|c| format!("\"{c}\"")).collect();
        let marks = vec!["?"; columns.len()].join(", ");
        let sql = format!(
            "INSERT INTO \"{}\" ({}) VALUES ({marks})",
            table.name,
            columns.join(", ")
        );
        let mut insert = tx.prepare(&sql).map_err(db_err)?;
        for row in &table.rows {
            if row.len() != columns.len() {
                return Err(invalid("a row in the backup is damaged"));
            }
            let values = row.iter().map(cell).collect::<Result<Vec<_>, _>>()?;
            insert.execute(params_from_iter(values)).map_err(db_err)?;
        }
    }
    let broken: bool = tx
        .prepare("PRAGMA foreign_key_check")
        .and_then(|mut s| s.exists([]))
        .map_err(db_err)?;
    if broken {
        return Err(invalid("the backup is inconsistent"));
    }
    tx.commit().map_err(db_err)
}

/// Replaces the data with the content of `path`. Returns where the safety copy of the previous
/// data is; it opens with the same password. Nothing changes unless every step succeeds.
pub fn restore(
    conn: &mut Connection,
    data_dir: &Path,
    path: &Path,
    password: &str,
    now_ms: i64,
) -> Result<PathBuf, CafError> {
    let backup = read_backup(path, password)?;
    if backup.payload.schema_version > schema(conn)? {
        return Err(invalid("this backup was made by a newer CABook"));
    }
    let safety = data_dir.join("safety");
    fs::create_dir_all(&safety).map_err(io_err)?;
    let safety = safety.join(format!("pre-restore-{}.cabook", stamp(now_ms)));
    create(
        conn,
        data_dir,
        &Sealer::new(password)?,
        false,
        &safety,
        now_ms,
    )?;

    // Library files are named by their content, so adding them cannot overwrite a different one.
    if !backup.library.is_empty() {
        let library = data_dir.join("library");
        fs::create_dir_all(&library).map_err(io_err)?;
        for (name, bytes) in &backup.library {
            let target = library.join(name);
            if !target.is_file() {
                write_atomic(&target, bytes)?;
            }
        }
    }

    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(db_err)?;
    let replaced = replace_tables(conn, &backup.payload.tables);
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(db_err)?;
    replaced.map(|()| safety)
}

fn stamp(now_ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(now_ms)
        .unwrap_or_default()
        .format("%Y%m%d-%H%M%S")
        .to_string()
}

fn setting(conn: &Connection, name: &str) -> Result<Option<String>, CafError> {
    conn.query_row(
        "SELECT value FROM app_kv WHERE key = ?1",
        [format!("{LOCAL_KEYS}{name}")],
        |r| r.get(0),
    )
    .optional()
    .map_err(db_err)
}

fn set_setting(conn: &Connection, name: &str, value: Option<&str>) -> Result<(), CafError> {
    let key = format!("{LOCAL_KEYS}{name}");
    match value {
        Some(v) => conn.execute(
            "INSERT INTO app_kv (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [&key, v],
        ),
        None => conn.execute("DELETE FROM app_kv WHERE key = ?1", [&key]),
    }
    .map(|_| ())
    .map_err(db_err)
}

/// A backup the user made by hand counts for the reminder.
pub fn mark_done(conn: &Connection, now_ms: i64) -> Result<(), CafError> {
    set_setting(conn, "last", Some(&now_ms.to_string()))
}

/// Turns on the weekly backup. The key, not the password, is kept inside the encrypted
/// database: it protects the copies that leave this computer.
pub fn schedule(conn: &Connection, folder: &Path, password: &str) -> Result<(), CafError> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(invalid("choose an existing folder"));
    }
    let sealer = Sealer::new(password)?;
    set_setting(conn, "folder", Some(&folder.to_string_lossy()))?;
    set_setting(conn, "salt", Some(&hex::encode(sealer.salt)))?;
    set_setting(conn, "key", Some(&hex::encode(sealer.key.as_slice())))?;
    // A new folder or password gets its first file at once.
    set_setting(conn, "auto_last", None)?;
    set_setting(conn, "error", None)
}

pub fn unschedule(conn: &Connection) -> Result<(), CafError> {
    for name in ["folder", "salt", "key", "auto_last", "error"] {
        set_setting(conn, name, None)?;
    }
    Ok(())
}

fn scheduled_sealer(conn: &Connection) -> Result<Option<Sealer>, CafError> {
    let bytes =
        |text: Option<String>| -> Option<[u8; 32]> { hex::decode(text?).ok()?.try_into().ok() };
    let salt = bytes(setting(conn, "salt")?);
    let key = bytes(setting(conn, "key")?);
    Ok(salt.zip(key).map(|(salt, key)| Sealer {
        salt,
        key: Zeroizing::new(key),
    }))
}

fn last(conn: &Connection) -> Result<Option<i64>, CafError> {
    Ok(setting(conn, "last")?.and_then(|v| v.parse().ok()))
}

/// Removes the oldest automatic files beyond [`KEEP`]. Any other file is left alone.
fn prune(folder: &Path) -> Result<(), CafError> {
    let is_auto = |name: &str| {
        name.strip_prefix(AUTO_PREFIX)
            .and_then(|n| n.strip_suffix(".cabook"))
            .is_some_and(|n| {
                n.len() == 15
                    && n.char_indices()
                        .all(|(i, c)| if i == 8 { c == '-' } else { c.is_ascii_digit() })
            })
    };
    let mut ours: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(io_err)?
        .filter_map(Result::ok)
        .filter(|e| is_auto(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    ours.sort();
    let extra = ours.len().saturating_sub(KEEP);
    for path in ours.into_iter().take(extra) {
        fs::remove_file(path).map_err(io_err)?;
    }
    Ok(())
}

/// The weekly backup, when one is set up and due. A failure is remembered and shown.
pub fn run_due(conn: &Connection, data_dir: &Path, now_ms: i64) -> Result<bool, CafError> {
    let Some(folder) = setting(conn, "folder")?.map(PathBuf::from) else {
        return Ok(false);
    };
    // Its own clock: a backup made by hand elsewhere does not fill the weekly folder.
    let previous: Option<i64> = setting(conn, "auto_last")?.and_then(|v| v.parse().ok());
    if previous.is_some_and(|t| (0..WEEK_MS).contains(&(now_ms - t))) {
        return Ok(false);
    }
    let Some(sealer) = scheduled_sealer(conn)? else {
        return Ok(false);
    };
    let dest = folder.join(format!("{AUTO_PREFIX}{}.cabook", stamp(now_ms)));
    match create(conn, data_dir, &sealer, false, &dest, now_ms).and_then(|()| prune(&folder)) {
        Ok(()) => {
            mark_done(conn, now_ms)?;
            set_setting(conn, "auto_last", Some(&now_ms.to_string()))?;
            set_setting(conn, "error", None)?;
            Ok(true)
        }
        Err(e) => {
            set_setting(conn, "error", Some(&e.to_string()))?;
            Err(e)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub folder: Option<String>,
    pub last: Option<i64>,
    pub error: Option<String>,
    /// There is something to lose and no backup for 30 days.
    pub remind: bool,
}

pub fn status(conn: &Connection, now_ms: i64) -> Result<Status, CafError> {
    let last = last(conn)?;
    let oldest: Option<i64> = conn
        .query_row(
            "SELECT MIN(created_at) FROM books WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(Status {
        folder: setting(conn, "folder")?,
        last,
        error: setting(conn, "error")?,
        remind: oldest.is_some_and(|made| now_ms - last.unwrap_or(made) > REMIND_MS),
    })
}
