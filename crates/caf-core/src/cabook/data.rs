//! Everything a page view needs from one book, loaded either from the database or from the
//! sample data of an edition. The sample path never sees a connection, so a preview cannot
//! write anything.

use super::store::{self, CustomField, CustomItem, PersonRow};
use super::{db_err, invalid};
use crate::error::CafError;
use chrono::NaiveDate;
use edition_format::{Edition, FieldType};
use planner_engine::PeriodKey;
use planner_engine::aggregate::{Cell, Record, Value};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub struct BookData {
    pub id: String,
    pub title: String,
    pub people: Vec<PersonRow>,
    pub items: Vec<CustomItem>,
    pub fields: Vec<CustomField>,
    pub cells: Vec<Cell>,
    pub records: Vec<Record>,
}

/// Stored text back to a value. Multi choices are stored as a JSON array.
fn cell_value(
    edition: &Edition,
    block: &str,
    field: &str,
    text: Option<String>,
    num: Option<String>,
) -> Option<Value> {
    if let Some(n) = num {
        return planner_engine::formula::parse_decimal(&n).map(Value::Number);
    }
    let text = text?;
    let multi = store::find_block(edition, block)
        .ok()
        .is_some_and(|(b, _)| {
            b.fields
                .iter()
                .flatten()
                .chain(b.inputs.iter().flatten())
                .chain(
                    [&b.rows, &b.cols]
                        .into_iter()
                        .flatten()
                        .flat_map(|a| a.fields.iter().flatten()),
                )
                .any(|f| f.key == field && f.kind == FieldType::Multi)
        });
    if multi && let Ok(list) = serde_json::from_str::<Vec<String>>(&text) {
        return Some(Value::List(list));
    }
    Some(Value::Text(text))
}

/// Row values of a table. Numbers are stored as decimal text.
fn record_values(edition: &Edition, block: &str, json: &str) -> BTreeMap<String, Value> {
    let columns = store::find_block(edition, block)
        .ok()
        .and_then(|(b, _)| b.columns.clone())
        .unwrap_or_default();
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(json).unwrap_or_default();
    map.into_iter()
        .filter_map(|(key, v)| {
            let numeric = columns.iter().any(|f| {
                f.key == key
                    && matches!(
                        f.kind,
                        FieldType::Number
                            | FieldType::Money
                            | FieldType::Percent
                            | FieldType::Rating
                    )
            });
            let value = match v.as_str() {
                Some(s) if numeric => planner_engine::formula::parse_decimal(s).map(Value::Number),
                _ => Value::from_json(&v),
            };
            value.map(|value| (key, value))
        })
        .collect()
}

pub struct BookHead {
    pub id: String,
    pub edition_key: String,
    pub edition_version: String,
    pub title: String,
}

pub fn books(conn: &Connection) -> Result<Vec<BookHead>, CafError> {
    let mut stmt = conn
        .prepare("SELECT id, edition_key, edition_version, title FROM books WHERE deleted_at IS NULL ORDER BY created_at, id")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(BookHead {
                id: r.get(0)?,
                edition_key: r.get(1)?,
                edition_version: r.get(2)?,
                title: r.get(3)?,
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

pub fn book(conn: &Connection, id: &str) -> Result<BookHead, CafError> {
    conn.query_row(
        "SELECT id, edition_key, edition_version, title FROM books WHERE id = ?1 AND deleted_at IS NULL",
        [id],
        |r| Ok(BookHead { id: r.get(0)?, edition_key: r.get(1)?, edition_version: r.get(2)?, title: r.get(3)? }),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| invalid("book not found"))
}

/// Loads the book with the data of the given blocks only.
/// How much history a load needs. The default is everything.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    /// Day rows outside these dates are skipped.
    pub days: Option<(NaiveDate, NaiveDate)>,
    /// Blocks that need every day anyway.
    pub whole: BTreeSet<String>,
}

pub fn load(
    conn: &Connection,
    edition: &Edition,
    head: &BookHead,
    blocks: &[String],
    reach: &Reach,
) -> Result<BookData, CafError> {
    let mut data = BookData {
        id: head.id.clone(),
        title: head.title.clone(),
        people: store::people(conn, &head.id)?,
        items: store::custom_items(conn, &head.id)?,
        fields: store::custom_fields(conn, &head.id)?,
        ..BookData::default()
    };
    // Three index ranges: keys before the day keys, the wanted days, and keys after them.
    macro_rules! part {
        ($range:literal) => {
            concat!(
                "SELECT period_key, person_id, item_key, field_key, value_text, value_num, updated_at
                 FROM entries WHERE book_id = ?1 AND block_ref = ?2 AND deleted_at IS NULL AND ",
                $range
            )
        };
    }
    let mut cells = conn
        .prepare_cached(concat!(
            part!("period_key < 'D:'"),
            " UNION ALL ",
            part!("period_key BETWEEN ?3 AND ?4"),
            " UNION ALL ",
            part!("period_key >= 'D;'")
        ))
        .map_err(db_err)?;
    let mut records = conn
        .prepare_cached(
            "SELECT id, period_key, person_id, data_json, updated_at FROM records
             WHERE book_id = ?1 AND block_ref = ?2 AND deleted_at IS NULL
               AND (?3 IS NULL OR period_key NOT GLOB 'D:*' OR period_key BETWEEN ?3 AND ?4)
             ORDER BY sort, created_at, id",
        )
        .map_err(db_err)?;
    for block in blocks {
        let days = reach.days.filter(|_| !reach.whole.contains(block));
        // With no bounds the middle range holds every day key.
        let (from, to) = days.map_or_else(
            || ("D:".to_owned(), "D:~".to_owned()),
            |(from, to)| (format!("D:{from}"), format!("D:{to}")),
        );
        let mut rows = cells
            .query(params![head.id, block, from, to])
            .map_err(db_err)?;
        while let Some(r) = rows.next().map_err(db_err)? {
            let period: String = r.get(0).map_err(db_err)?;
            let field: String = r.get(3).map_err(db_err)?;
            let value = cell_value(
                edition,
                block,
                &field,
                r.get(4).map_err(db_err)?,
                r.get(5).map_err(db_err)?,
            );
            if let (Some(period), Some(value)) = (PeriodKey::parse(&period), value) {
                data.cells.push(Cell {
                    block: block.clone(),
                    period,
                    person: r.get(1).map_err(db_err)?,
                    item: r.get(2).map_err(db_err)?,
                    field,
                    value,
                    updated_at: r.get(6).map_err(db_err)?,
                });
            }
        }
        let mut rows = records
            .query(params![head.id, block, from, to])
            .map_err(db_err)?;
        while let Some(r) = rows.next().map_err(db_err)? {
            let period: String = r.get(1).map_err(db_err)?;
            let json: String = r.get(3).map_err(db_err)?;
            if let Some(period) = PeriodKey::parse(&period) {
                data.records.push(Record {
                    id: r.get(0).map_err(db_err)?,
                    block: block.clone(),
                    period,
                    person: r.get(2).map_err(db_err)?,
                    values: record_values(edition, block, &json),
                    updated_at: r.get(4).map_err(db_err)?,
                });
            }
        }
    }
    Ok(data)
}

/// The demo book of an edition. Person ids are the sample keys.
pub fn sample(edition: &Edition) -> BookData {
    let sample = &edition.sample;
    let people = sample
        .people
        .iter()
        .map(|p| PersonRow {
            id: p.key.clone(),
            name: p.name.clone(),
            role: p.role.clone(),
            hidden: false,
        })
        .collect();
    let cells = sample
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            Some(Cell {
                block: e.block.clone(),
                period: PeriodKey::parse(&e.period)?,
                person: e.person.clone(),
                item: e.item.clone(),
                field: e.field.clone(),
                value: Value::from_json(&e.value)?,
                updated_at: i64::try_from(i).unwrap_or(0),
            })
        })
        .collect();
    let records = sample
        .records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let json = serde_json::Value::Object(r.values.clone()).to_string();
            Some(Record {
                id: r.id.clone().unwrap_or_else(|| format!("sample-{i}")),
                block: r.block.clone(),
                period: PeriodKey::parse(&r.period)?,
                person: r.person.clone().unwrap_or_default(),
                values: record_values(edition, &r.block, &json),
                updated_at: i64::try_from(i).unwrap_or(0),
            })
        })
        .collect();
    BookData {
        id: String::new(),
        title: edition.manifest.title.id.clone(),
        people,
        cells,
        records,
        ..BookData::default()
    }
}
