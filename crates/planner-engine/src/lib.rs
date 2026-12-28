//! Periods, Hijri dates, decimal formulas and aggregates.
//! Pure crate: no Tauri, no database, no network, no binary floating point, and no clock
//! of its own (callers pass `now`).
#![deny(clippy::float_arithmetic)]

pub mod address;
pub mod aggregate;
pub mod availability;
pub mod formula;
pub mod hijri;
pub mod period;

pub use aggregate::{Book, Cell, Person, Record, Scope, Value};
pub use hijri::Hijri;
pub use period::{Kind, PeriodKey};
