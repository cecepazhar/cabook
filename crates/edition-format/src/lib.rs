//! CABook edition format `cabook.edition/1`: types, validation, signed packs.
//! Pure crate: no Tauri, no database, no network.

pub mod expr;
pub mod model;
pub mod pack;
pub mod validate;

pub use model::*;
pub use validate::{Edition, Issue, RawEdition, parse_and_validate};
