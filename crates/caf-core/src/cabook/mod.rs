//! CABook product data layer. Repository functions take a connection and an actor, so they
//! can be tested on a real encrypted database without a session.

pub mod archive;
pub mod catalog;
pub mod data;
pub mod export;
pub mod hana;
pub mod hana_bridge;
pub mod library;
pub mod license;
pub mod lock;
pub mod service;
pub mod session;
pub mod store;
pub mod view;

use crate::error::{CafError, DbError, ValidationError};
use rusqlite::Connection;

pub const PRODUCT_MIGRATIONS: &[(i32, &str, &str)] = &[
    (
        1001,
        "1001_cabook_core",
        include_str!("../../../../data/1001_cabook_core.sql"),
    ),
    (
        1002,
        "1002_cabook_read_index",
        include_str!("../../../../data/1002_cabook_read_index.sql"),
    ),
];

pub fn migrate(conn: &mut Connection) -> Result<(), CafError> {
    crate::migrations::run_product_migrations(conn, PRODUCT_MIGRATIONS)
}

/// Who writes, from which device, and at what moment.
#[derive(Debug, Clone)]
pub struct Actor {
    pub profile_id: String,
    pub device_id: String,
    /// Unix milliseconds.
    pub now_ms: i64,
    /// Local wall-clock time, used for availability of checks.
    pub local_now: chrono::NaiveDateTime,
}

/// Every write command asks this gate. Reading, printing and exporting never do.
pub trait LicenseGate {
    fn may_write(&self, sku: &str) -> bool;
}

/// Fails closed. Used until a licence client says otherwise.
pub struct DenyAll;

impl LicenseGate for DenyAll {
    fn may_write(&self, _: &str) -> bool {
        false
    }
}

pub(crate) fn db_err(e: rusqlite::Error) -> CafError {
    CafError::Db(DbError::Generic(e.to_string()))
}

pub(crate) fn invalid(message: impl Into<String>) -> CafError {
    CafError::Validation(ValidationError::Generic(message.into()))
}
