//! The entry points the application shell calls. Each opens the vault database, so they only
//! work while it is unlocked.

use super::license::{self, Answer, Client};
use super::service::{self, App, Read, Write};
use super::{Actor, archive, db_err, export, library, lock, migrate};
use crate::error::{CafError, IoError};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const SHOP_URL: &str = "https://cabook.fathforce.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LicenseRequest {
    Activate {
        key: String,
        #[serde(default)]
        transfer: bool,
    },
    /// Checks every stored token with the server now.
    Refresh,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LibraryRequest {
    List,
    Import {
        path: PathBuf,
    },
    Remove {
        id: String,
    },
    State {
        id: String,
        page: u32,
        pages: u32,
        view: Value,
    },
    Notes {
        id: String,
    },
    AddNote {
        id: String,
        note: library::NewNote,
    },
    UpdateNote {
        note: String,
        body: String,
        #[serde(default)]
        color: Option<String>,
    },
    DeleteNote {
        note: String,
    },
    ExportNotes {
        id: String,
        path: PathBuf,
    },
}

pub fn hana(request: &super::hana::HanaRequest) -> Result<Value, CafError> {
    with_app(|conn, app| super::hana::handle(conn, app, request))
}

/// Debug builds only: tests set the clock. A release build always uses the real one.
fn local_now() -> chrono::NaiveDateTime {
    #[cfg(debug_assertions)]
    if let Ok(text) = std::env::var("CABOOK_NOW")
        && let Ok(now) = chrono::NaiveDateTime::parse_from_str(&text, "%Y-%m-%dT%H:%M:%S")
    {
        return now;
    }
    chrono::Local::now().naive_local()
}

fn actor() -> Result<Actor, CafError> {
    Ok(Actor {
        profile_id: crate::session::current_profile_id()?,
        device_id: crate::paths::device_id()?,
        now_ms: chrono::Utc::now().timestamp_millis(),
        local_now: local_now(),
    })
}

fn open() -> Result<Connection, CafError> {
    let mut conn = crate::db::open()?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(db_err)?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn with_app<T>(
    f: impl FnOnce(&mut Connection, &App) -> Result<T, CafError>,
) -> Result<T, CafError> {
    let actor = actor()?;
    let mut conn = open()?;
    let catalog = service::editions(&conn, actor.now_ms)?;
    let licensing = service::licensing(&conn, chrono::Utc::now().timestamp())?;
    let app = App {
        catalog: &catalog,
        licensing: &licensing,
        actor: &actor,
    };
    f(&mut conn, &app)
}

pub fn read(request: &Read) -> Result<Value, CafError> {
    with_app(|conn, app| service::read(conn, app, request))
}

pub fn write(request: &Write) -> Result<Value, CafError> {
    with_app(|conn, app| service::write(conn, app, request))
}

/// Writes one table of a book page to the file the user picked.
pub fn export(request: &export::Request) -> Result<(), CafError> {
    let page = read(&Read::Page {
        book: request.book.clone(),
        query: request.query.clone(),
    })?;
    let bytes = export::table(&page, &request.block, request.format, &request.lang)?;
    let path = std::path::Path::new(&request.path);
    if !path.is_absolute() {
        return Err(CafError::generic("choose where to save".to_owned()));
    }
    std::fs::write(path, bytes).map_err(|e| CafError::generic(e.to_string()))
}

pub fn license(request: &LicenseRequest) -> Result<Value, CafError> {
    let conn = open()?;
    let keys = license::built_in_keys();
    let device = license::this_device()?;
    let server = license::server_url();
    let client = Client {
        server: &server,
        keys: &keys,
        device: &device,
        now: chrono::Utc::now().timestamp(),
    };
    match request {
        LicenseRequest::Activate { key, transfer } => {
            let answer: Answer = client.activate(&conn, key, *transfer)?;
            serde_json::to_value(answer).map_err(|e| CafError::Io(IoError::Generic(e.to_string())))
        }
        LicenseRequest::Refresh => {
            client.refresh(&conn, true)?;
            Ok(json!({"result": "refreshed"}))
        }
    }
}

/// The daily job: a silent check of tokens older than a week.
pub fn license_refresh_job() -> Result<(), CafError> {
    let conn = open()?;
    let keys = license::built_in_keys();
    let device = license::this_device()?;
    let server = license::server_url();
    Client {
        server: &server,
        keys: &keys,
        device: &device,
        now: chrono::Utc::now().timestamp(),
    }
    .refresh(&conn, false)
}

/// Path of the file for `Create` and `Restore`, chosen by the user in a system dialog.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum BackupRequest {
    Status,
    Create {
        path: PathBuf,
        password: String,
        include_library: bool,
    },
    Restore {
        path: PathBuf,
        password: String,
    },
    Schedule {
        folder: PathBuf,
        password: String,
    },
    Unschedule,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn absolute(path: &Path) -> Result<(), CafError> {
    if path.is_absolute() {
        Ok(())
    } else {
        Err(CafError::generic("choose a file".to_owned()))
    }
}

/// Backup and restore never ask for a licence.
pub fn backup(request: &BackupRequest) -> Result<Value, CafError> {
    let data_dir = crate::paths::data_dir()?;
    let mut conn = open()?;
    match request {
        BackupRequest::Status => {}
        BackupRequest::Create {
            path,
            password,
            include_library,
        } => {
            absolute(path)?;
            let sealer = archive::Sealer::new(password)?;
            archive::create(&conn, &data_dir, &sealer, *include_library, path, now_ms())?;
            archive::mark_done(&conn, now_ms())?;
        }
        BackupRequest::Restore { path, password } => {
            absolute(path)?;
            let safety = archive::restore(&mut conn, &data_dir, path, password, now_ms())?;
            return Ok(serde_json::json!({ "safety": safety }));
        }
        BackupRequest::Schedule { folder, password } => {
            archive::schedule(&conn, folder, password)?;
            // The first file is written now, so a folder that cannot take it shows at once.
            archive::run_due(&conn, &data_dir, now_ms())?;
        }
        BackupRequest::Unschedule => archive::unschedule(&conn)?,
    }
    serde_json::to_value(archive::status(&conn, now_ms())?)
        .map_err(|e| CafError::generic(e.to_string()))
}

/// Writes the weekly backup when it is due.
pub fn backup_job() -> Result<(), CafError> {
    let data_dir = crate::paths::data_dir()?;
    let conn = open()?;
    archive::run_due(&conn, &data_dir, now_ms()).map(|_| ())
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LockRequest {
    Status,
    Prepare { password: String },
    Confirm { words: String },
    Disable { password: String },
}

pub fn app_lock(request: &LockRequest) -> Result<Value, CafError> {
    let data_dir = crate::paths::data_dir()?;
    match request {
        LockRequest::Status => {}
        LockRequest::Prepare { password } => {
            let words = lock::prepare(&data_dir, password)?;
            return Ok(serde_json::json!({ "words": words }));
        }
        LockRequest::Confirm { words } => lock::confirm(&data_dir, words)?,
        LockRequest::Disable { password } => lock::disable(&data_dir, password)?,
    }
    Ok(serde_json::json!({ "enabled": lock::enabled(&data_dir) }))
}

/// From the lock screen: set a new password with the recovery code, then open the database.
pub fn recover(words: &str, password: &str) -> Result<(), CafError> {
    let data_dir = crate::paths::data_dir()?;
    lock::recover(&data_dir, words, password)?;
    crate::vault::unlock_with_password(password).map(|_| ())
}

/// Opens the shop page. No other address can be opened through this function.
pub fn open_shop() -> Result<(), CafError> {
    open_address(SHOP_URL)
}

/// The only addresses the app may hand to the system (integrasi CACalm: no parameters).
pub fn open_cacalm(action: &str) -> Result<(), CafError> {
    open_address(match action {
        "open" => "cacalm://open",
        "play" => "cacalm://play",
        "pause" => "cacalm://pause",
        "store" => "https://apps.microsoft.com/detail/9N3NCPBHLJS9",
        _ => return Err(crate::cabook::invalid("unknown CACalm action")),
    })
}

fn open_address(address: &str) -> Result<(), CafError> {
    let mut command = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    };
    command
        .arg(address)
        .spawn()
        .map(|_| ())
        .map_err(|e| CafError::Io(IoError::Generic(e.to_string())))
}

/// The PDF reader's library. No licence is asked: reading is free.
pub fn library(request: &LibraryRequest) -> Result<Value, CafError> {
    let a = actor()?;
    let mut conn = open()?;
    let data_dir = crate::paths::data_dir()?;
    Ok(match request {
        LibraryRequest::List => json!(library::list(&conn)?),
        LibraryRequest::Import { path } => {
            json!({"id": library::import(&mut conn, &a, &data_dir, path)?})
        }
        LibraryRequest::Remove { id } => {
            library::remove(&mut conn, &a, id)?;
            Value::Null
        }
        LibraryRequest::State {
            id,
            page,
            pages,
            view,
        } => {
            library::set_state(&conn, &a, id, *page, *pages, view)?;
            Value::Null
        }
        LibraryRequest::Notes { id } => json!(library::notes(&conn, id)?),
        LibraryRequest::AddNote { id, note } => {
            json!({"id": library::add_note(&mut conn, &a, id, note)?})
        }
        LibraryRequest::UpdateNote { note, body, color } => {
            library::update_note(&mut conn, &a, note, body, color.as_deref())?;
            Value::Null
        }
        LibraryRequest::DeleteNote { note } => {
            library::delete_note(&mut conn, &a, note)?;
            Value::Null
        }
        LibraryRequest::ExportNotes { id, path } => {
            let markdown = library::notes_markdown(&conn, id)?;
            std::fs::write(path, markdown)
                .map_err(|e| CafError::Io(IoError::Generic(e.to_string())))?;
            Value::Null
        }
    })
}

/// A slice of one library PDF for the reader.
pub fn pdf_chunk(id: &str, offset: u64, length: u64) -> Result<Vec<u8>, CafError> {
    let conn = open()?;
    library::chunk(&conn, &crate::paths::data_dir()?, id, offset, length)
}
