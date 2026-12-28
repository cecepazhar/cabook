//! The entry points the application shell calls. Each opens the vault database, so they only
//! work while it is unlocked.

use super::license::{self, Answer, Client};
use super::service::{self, App, Read, Write};
use super::{Actor, db_err, export, migrate};
use crate::error::{CafError, IoError};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

/// Opens the shop page. No other address can be opened through this function.
pub fn open_shop() -> Result<(), CafError> {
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
        .arg(SHOP_URL)
        .spawn()
        .map(|_| ())
        .map_err(|e| CafError::Io(IoError::Generic(e.to_string())))
}
