//! Month table with per-user one-day corrections. Data keeps its Hijri key; only the
//! Gregorian date moves.

use chrono::{Days, NaiveDate};
use serde::Deserialize;
use std::collections::BTreeMap;

const TABLE: &str = include_str!("../../../data/hijri-months.json");

#[derive(Debug, Clone, Deserialize)]
struct Row {
    y: i32,
    m: u32,
    start: NaiveDateText,
    length: u64,
    #[serde(default)]
    borderline: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct NaiveDateText(String);

#[derive(Debug, Clone, Deserialize)]
struct Table {
    months: Vec<Row>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum HijriError {
    #[error("month {0}-{1:02} is not in the table")]
    Unknown(i32, u32),
    #[error("a month start may move by at most one day")]
    TooFar,
    #[error("a month must have 29 or 30 days")]
    BadLength,
}

#[derive(Debug, Clone)]
pub struct Month {
    pub estimated: NaiveDate,
    pub start: NaiveDate,
    pub borderline: bool,
}

#[derive(Debug, Clone)]
pub struct Hijri {
    months: BTreeMap<(i32, u32), Month>,
    /// First day after the last month of the table.
    end: NaiveDate,
}

impl Hijri {
    /// The bundled estimate. It is not an official ruling.
    pub fn bundled() -> Self {
        let table: Table = serde_json::from_str(TABLE).expect("bundled hijri table is valid");
        let mut months = BTreeMap::new();
        let mut end = NaiveDate::MIN;
        for r in table.months {
            let start: NaiveDate = r.start.0.parse().expect("bundled date is valid");
            end = end.max(start + Days::new(r.length));
            months.insert(
                (r.y, r.m),
                Month {
                    estimated: start,
                    start,
                    borderline: r.borderline,
                },
            );
        }
        Self { months, end }
    }

    pub fn month(&self, y: i32, m: u32) -> Option<&Month> {
        self.months.get(&(y, m))
    }

    fn following(&self, y: i32, m: u32) -> NaiveDate {
        let next = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        self.months.get(&next).map_or(self.end, |n| n.start)
    }

    pub fn length(&self, y: i32, m: u32) -> Option<u32> {
        let month = self.month(y, m)?;
        u32::try_from((self.following(y, m) - month.start).num_days()).ok()
    }

    /// Moves the start of one month. Rejected when it would leave this month or the
    /// previous one with anything but 29 or 30 days.
    pub fn set_start(&mut self, y: i32, m: u32, start: NaiveDate) -> Result<(), HijriError> {
        let month = self.month(y, m).ok_or(HijriError::Unknown(y, m))?;
        if (start - month.estimated).num_days().abs() > 1 {
            return Err(HijriError::TooFar);
        }
        let old = month.start;
        let previous = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
        self.months.get_mut(&(y, m)).expect("checked above").start = start;
        let ok = |len: Option<u32>| len.is_none_or(|l| l == 29 || l == 30);
        if !ok(self.length(y, m)) || !ok(self.length(previous.0, previous.1)) {
            self.months.get_mut(&(y, m)).expect("checked above").start = old;
            return Err(HijriError::BadLength);
        }
        Ok(())
    }

    /// Gregorian date of a Hijri day. `None` when the day does not exist.
    pub fn to_gregorian(&self, y: i32, m: u32, d: u32) -> Option<NaiveDate> {
        if d < 1 || d > self.length(y, m)? {
            return None;
        }
        self.month(y, m)?
            .start
            .checked_add_days(Days::new(u64::from(d - 1)))
    }

    pub fn from_gregorian(&self, date: NaiveDate) -> Option<(i32, u32, u32)> {
        if date >= self.end {
            return None;
        }
        let ((y, m), month) = self
            .months
            .iter()
            .rev()
            .find(|(_, month)| month.start <= date)?;
        let d = u32::try_from((date - month.start).num_days()).ok()? + 1;
        Some((*y, *m, d))
    }
}
