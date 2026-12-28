//! Hana, the assistant. It knows nothing about any product: a bridge tells it which people,
//! blocks, and pages exist (the [`Vocabulary`]), and it answers with an [`Intent`]. Nothing
//! is changed until the person confirms a proposal (see [`proposal`]).

pub mod ai;
pub mod parse;
pub mod proposal;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grain {
    Book,
    Season,
    Year,
    Quarter,
    Month,
    Week,
    Day,
}

/// Turns dates into the host's period keys.
pub trait Calendar {
    fn key(&self, date: NaiveDate, grain: Grain) -> Option<String>;
    /// First and last date of the season around today, when the host has seasons.
    fn season(&self) -> Option<(NaiveDate, NaiveDate)>;
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Named {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ColumnKind {
    Date,
    Text,
    Number,
    Money,
    Check,
    Choice { options: Vec<Named> },
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub key: String,
    #[serde(flatten)]
    pub kind: ColumnKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckItem {
    #[serde(flatten)]
    pub item: Named,
    /// Keys of the states a check of this item can have; empty means only `done`.
    pub states: Vec<String>,
    pub points: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    /// Ticks: one per item and day.
    Checks {
        items: Vec<CheckItem>,
    },
    /// Fields of one row: the row is a person or an item.
    Values {
        fields: Vec<Column>,
        items: Vec<Named>,
    },
    /// One text per day and slot.
    Slots {
        field: String,
        slots: Vec<Named>,
    },
    Table {
        columns: Vec<Column>,
    },
    /// One text per time of day.
    Schedule {
        field: String,
        times: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Block {
    #[serde(rename = "block")]
    pub reference: String,
    pub page: String,
    pub title: String,
    pub grain: Grain,
    /// Who the block is for; `None` when it is not per person.
    pub people: Option<Vec<String>>,
    #[serde(flatten)]
    pub shape: Shape,
}

/// Everything Hana may know about the book. Blocks the host marks as private are not here;
/// only the words that name their numbers, so Hana can say why it will not write them.
#[derive(Debug, Clone)]
pub struct Vocabulary {
    pub today: NaiveDate,
    pub people: Vec<Named>,
    pub blocks: Vec<Block>,
    pub pages: Vec<Named>,
    pub private_words: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub from: String,
    pub to: String,
}

/// What a sentence asks for. The same list bounds what an AI may answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "intent", rename_all = "snake_case")]
pub enum Intent {
    SetCheck {
        block: String,
        item: String,
        persons: Vec<String>,
        periods: Range,
        value: String,
        #[serde(default)]
        skipped_future: u32,
    },
    ClearCheck {
        block: String,
        item: String,
        persons: Vec<String>,
        periods: Range,
    },
    SetValue {
        block: String,
        field: String,
        item: String,
        persons: Vec<String>,
        periods: Range,
        value: Value,
    },
    AddRecord {
        block: String,
        period: String,
        values: Map<String, Value>,
    },
    Query {
        op: String,
        block: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<String>,
        #[serde(default, rename = "where", skip_serializing_if = "Map::is_empty")]
        filter: Map<String, Value>,
        #[serde(default)]
        persons: Vec<String>,
        window: String,
    },
    OpenPage {
        page: String,
    },
    Remember {
        content: String,
    },
    Ask {
        missing: Vec<String>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        partial: Map<String, Value>,
    },
    Refuse {
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<String>,
    },
    Unknown,
}

pub const MEMORY_MAX_CHARS: usize = 500;
pub const MEMORY_MAX_COUNT: usize = 200;

/// Whether a sentence may be kept as a memory: short, and no password, card, or ID number.
pub fn memory_allowed(content: &str) -> bool {
    let text = content.trim().to_lowercase();
    let mut digits = 0;
    let mut longest = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits += 1;
            longest = longest.max(digits);
        } else if !matches!(c, ' ' | '-' | '.') {
            digits = 0;
        }
    }
    let secret = ["password", "kata sandi", "sandi ", "pin ", "cvv", "otp"]
        .iter()
        .any(|w| text.contains(w));
    !text.is_empty() && text.chars().count() <= MEMORY_MAX_CHARS && longest < 12 && !secret
}
