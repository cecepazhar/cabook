//! What Hana may know about a book, built from the edition data, and how an intent becomes a
//! change. Blocks marked `ai: none` are not handed over; of them only the names of their number
//! columns are kept, so Hana can say why it will not write them.

use super::data::BookData;
use super::store::{self, Address, Ctx};
use super::{Actor, db_err, invalid};
use crate::error::CafError;
use chrono::{Datelike, NaiveDate};
use edition_format::{
    Ai, AxisFrom, Block as EditionBlock, BlockType, Edition, Field, FieldType, System,
};
use hana_core::proposal::{Book, Change, NewRecord, Plan};
use hana_core::{
    Block, Calendar, CheckItem, Column, ColumnKind, Grain, Intent, Named, Shape, Vocabulary,
};
use planner_engine::{Hijri, PeriodKey};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};

fn grain(p: edition_format::Period) -> Grain {
    use edition_format::Period as P;
    match p {
        P::Book => Grain::Book,
        P::Season => Grain::Season,
        P::Year => Grain::Year,
        P::Quarter => Grain::Quarter,
        P::Month => Grain::Month,
        P::Week => Grain::Week,
        P::Day => Grain::Day,
    }
}

pub struct Dates<'a> {
    pub edition: &'a Edition,
    pub hijri: &'a Hijri,
    pub today: NaiveDate,
}

impl Dates<'_> {
    fn season_month(&self) -> Option<u32> {
        let calendar = &self.edition.manifest.calendar;
        (calendar.system == System::Hijri)
            .then(|| calendar.season_month.map(u32::from))
            .flatten()
    }
}

impl Calendar for Dates<'_> {
    fn key(&self, date: NaiveDate, grain: Grain) -> Option<String> {
        let hijri = self.edition.manifest.calendar.system == System::Hijri;
        let key = match grain {
            Grain::Book => PeriodKey::Book,
            Grain::Day if hijri => {
                let (y, m, d) = self.hijri.from_gregorian(date)?;
                PeriodKey::HijriDay(y, m, d)
            }
            Grain::Day => PeriodKey::Day(date),
            Grain::Season => {
                PeriodKey::Season(self.hijri.from_gregorian(date)?.0, self.season_month()?)
            }
            Grain::Year => PeriodKey::Year(date.year()),
            Grain::Quarter => PeriodKey::Quarter(date.year(), date.month0() / 3 + 1),
            Grain::Month => PeriodKey::Month(date.year(), date.month()),
            Grain::Week => {
                let week = date.iso_week();
                PeriodKey::Week(week.year(), week.week())
            }
        };
        Some(key.to_string())
    }

    fn season(&self) -> Option<(NaiveDate, NaiveDate)> {
        let month = self.season_month()?;
        let year = self.hijri.from_gregorian(self.today)?.0;
        PeriodKey::Season(year, month).span(self.hijri)
    }
}

/// The items of a list with the person's own names and additions, hidden ones left out.
fn items(edition: &Edition, data: &BookData, list: &str) -> Vec<CheckItem> {
    let pack = edition
        .lists
        .lists
        .get(list)
        .map(|l| l.items.as_slice())
        .unwrap_or_default();
    let own = |key: &str| data.items.iter().find(|c| c.list == list && c.key == key);
    let states = |i: &edition_format::Item| {
        i.states
            .iter()
            .flatten()
            .map(|s| s.key.clone())
            .collect::<Vec<_>>()
    };
    let mut out: Vec<CheckItem> = pack
        .iter()
        .filter(|i| !own(&i.key).is_some_and(|c| c.hidden))
        .map(|i| CheckItem {
            item: Named {
                key: i.key.clone(),
                label: own(&i.key)
                    .and_then(|c| c.label.clone())
                    .unwrap_or_else(|| i.label.id.clone()),
            },
            states: states(i),
            points: own(&i.key).and_then(|c| c.points).or(i.points).unwrap_or(0),
        })
        .collect();
    out.extend(
        data.items
            .iter()
            .filter(|c| c.list == list && c.key.starts_with("u-") && !c.hidden)
            .map(|c| CheckItem {
                item: Named {
                    key: c.key.clone(),
                    label: c.label.clone().unwrap_or_default(),
                },
                states: Vec::new(),
                points: c.points.unwrap_or(0),
            }),
    );
    out
}

fn named(items: Vec<CheckItem>) -> Vec<Named> {
    items.into_iter().map(|i| i.item).collect()
}

fn people_of(data: &BookData, roles: Option<&Vec<String>>) -> Vec<Named> {
    data.people
        .iter()
        .filter(|p| !p.hidden && roles.is_none_or(|r| r.is_empty() || r.contains(&p.role)))
        .map(|p| Named {
            key: p.id.clone(),
            label: p.name.clone(),
        })
        .collect()
}

fn column(edition: &Edition, data: &BookData, field: &Field) -> Option<Column> {
    if field.computed.is_some() {
        return None;
    }
    let kind = match field.kind {
        FieldType::Date => ColumnKind::Date,
        FieldType::Text | FieldType::Longtext => ColumnKind::Text,
        FieldType::Number | FieldType::Percent | FieldType::Rating => ColumnKind::Number,
        FieldType::Money => ColumnKind::Money,
        FieldType::Check => ColumnKind::Check,
        FieldType::Person => ColumnKind::Choice {
            options: people_of(data, None),
        },
        FieldType::Choice => ColumnKind::Choice {
            options: match &field.options_from {
                Some(list) => named(items(edition, data, list)),
                None => field
                    .options
                    .iter()
                    .flatten()
                    .map(|o| Named {
                        key: o.key.clone(),
                        label: o.label.id.clone(),
                    })
                    .collect(),
            },
        },
        // The rows of another table, named by their first text.
        FieldType::Ref => {
            let block = field.target.as_deref()?;
            let name = store::find_block(edition, block)
                .ok()?
                .0
                .columns
                .iter()
                .flatten()
                .find(|c| c.kind == FieldType::Text)?
                .key
                .clone();
            ColumnKind::Choice {
                options: data
                    .records
                    .iter()
                    .filter(|r| r.block == block)
                    .filter_map(|r| {
                        let label = match r.values.get(&name)? {
                            planner_engine::aggregate::Value::Text(t) => t.clone(),
                            _ => return None,
                        };
                        Some(Named {
                            key: r.id.clone(),
                            label,
                        })
                    })
                    .collect(),
            }
        }
        FieldType::Time | FieldType::Multi => return None,
    };
    Some(Column {
        key: field.key.clone(),
        kind,
    })
}

fn shape(
    edition: &Edition,
    data: &BookData,
    block: &EditionBlock,
) -> Option<(Shape, Option<Vec<String>>, bool)> {
    let person_ids = |roles: Option<&Vec<String>>| {
        people_of(data, roles)
            .into_iter()
            .map(|p| p.key)
            .collect::<Vec<_>>()
    };
    let per_person =
        (block.per_person == Some(true)).then(|| person_ids(block.person_roles.as_ref()));
    let columns = |fields: &[Field]| {
        fields
            .iter()
            .filter_map(|f| column(edition, data, f))
            .collect::<Vec<_>>()
    };
    match block.kind {
        BlockType::Table => Some((
            Shape::Table {
                columns: columns(block.columns.as_deref()?),
            },
            per_person,
            false,
        )),
        BlockType::Schedule => Some((
            Shape::Schedule {
                field: block.fields.iter().flatten().next()?.key.clone(),
                times: store::slots(block),
            },
            per_person,
            true,
        )),
        BlockType::Grid if block.view_of.is_none() => {
            let (rows, cols) = (block.rows.as_ref()?, block.cols.as_ref()?);
            let people = [rows, cols]
                .into_iter()
                .find(|a| a.from == AxisFrom::People)
                .map(|a| person_ids(a.roles.as_ref().or(block.person_roles.as_ref())))
                .or(per_person);
            let day_axis = [rows, cols].into_iter().any(|a| a.from == AxisFrom::Days);
            let check = block
                .cell
                .as_ref()
                .is_none_or(|c| c.kind == FieldType::Check);
            let list_of =
                |a: &edition_format::Axis| a.list.as_deref().map(|l| items(edition, data, l));
            match (rows.from, cols.from) {
                (AxisFrom::List, AxisFrom::People | AxisFrom::Days | AxisFrom::Single) if check => {
                    Some((
                        Shape::Checks {
                            items: list_of(rows)?,
                        },
                        people,
                        day_axis,
                    ))
                }
                (AxisFrom::People, AxisFrom::List) if check => Some((
                    Shape::Checks {
                        items: list_of(cols)?,
                    },
                    people,
                    day_axis,
                )),
                (AxisFrom::Days, AxisFrom::List) => Some((
                    Shape::Slots {
                        field: block
                            .cell
                            .as_ref()
                            .map_or_else(|| "v".to_string(), |c| c.key.clone()),
                        slots: named(list_of(cols)?),
                    },
                    None,
                    true,
                )),
                (AxisFrom::List, AxisFrom::Fields) => Some((
                    Shape::Values {
                        fields: columns(cols.fields.as_deref()?),
                        items: named(list_of(rows)?),
                    },
                    people,
                    false,
                )),
                (AxisFrom::People, AxisFrom::Fields) => Some((
                    Shape::Values {
                        fields: columns(cols.fields.as_deref()?),
                        items: Vec::new(),
                    },
                    people,
                    false,
                )),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The whole vocabulary of a book, pages in the order of the edition.
pub fn vocabulary(edition: &Edition, data: &BookData, today: NaiveDate) -> Vocabulary {
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    let mut private_words = Vec::new();
    for key in edition.manifest.sections.iter().flat_map(|s| &s.pages) {
        let Some(page) = edition.pages.get(key) else {
            continue;
        };
        pages.push(Named {
            key: key.clone(),
            label: page.title.id.clone(),
        });
        for block in &page.blocks {
            if block.ai == Some(Ai::None) {
                for f in block
                    .columns
                    .iter()
                    .flatten()
                    .chain(block.fields.iter().flatten())
                {
                    if f.kind == FieldType::Number {
                        private_words.push((f.label.id.to_lowercase(), key.clone()));
                        private_words.push((f.key.clone(), key.clone()));
                    }
                }
                continue;
            }
            if block.ai != Some(Ai::Write) {
                continue;
            }
            let Some((shape, people, day_axis)) = shape(edition, data, block) else {
                continue;
            };
            blocks.push(Block {
                reference: format!("{key}.{}", block.id),
                page: key.clone(),
                title: block
                    .title
                    .as_ref()
                    .map(|t| t.id.clone())
                    .unwrap_or_default(),
                grain: if day_axis {
                    Grain::Day
                } else {
                    grain(page.period)
                },
                people,
                shape,
            });
        }
    }
    Vocabulary {
        today,
        people: people_of(data, None),
        blocks,
        pages,
        private_words,
    }
}

fn text_of(value: &planner_engine::aggregate::Value) -> Option<String> {
    use planner_engine::aggregate::Value as V;
    match value {
        V::Text(t) => Some(t.clone()),
        V::Number(n) => Some(n.normalize().to_string()),
        _ => None,
    }
}

/// Answers a query from the book. Money and counts stay whole decimals.
pub fn answer(
    edition: &Edition,
    hijri: &Hijri,
    data: &BookData,
    today: NaiveDate,
    intent: &Intent,
) -> Option<String> {
    let Intent::Query {
        op,
        block,
        item,
        field,
        filter,
        persons,
        window,
    } = intent
    else {
        return None;
    };
    let dates = Dates {
        edition,
        hijri,
        today,
    };
    let span = match window.as_str() {
        "season" => dates.season()?,
        "month" => PeriodKey::Month(today.year(), today.month()).span(hijri)?,
        "year" => PeriodKey::Year(today.year()).span(hijri)?,
        _ => {
            let week = today.iso_week();
            PeriodKey::Week(week.year(), week.week()).span(hijri)?
        }
    };
    let within = |period: &PeriodKey| {
        period
            .span(hijri)
            .is_some_and(|(from, to)| from >= span.0 && to <= span.1)
    };
    let ticks = || {
        data.cells.iter().filter(|c| {
            &c.block == block
                && within(&c.period)
                && (persons.is_empty() || persons.contains(&c.person))
        })
    };
    let all_items = |block: &str| -> Vec<CheckItem> {
        store::find_block(edition, block)
            .ok()
            .and_then(|(b, _)| {
                [&b.rows, &b.cols]
                    .into_iter()
                    .flatten()
                    .find_map(|a| a.list.as_deref())
                    .map(|l| items(edition, data, l))
            })
            .unwrap_or_default()
    };
    // A state such as "half a day" is recorded but does not count.
    let counts = |item: &str, value: &str| {
        let declared = edition
            .lists
            .lists
            .values()
            .flat_map(|l| &l.items)
            .find(|i| i.key == item)
            .and_then(|i| i.states.as_ref());
        match declared {
            Some(states) => states.iter().any(|s| s.key == value && s.counts),
            None => value == "done",
        }
    };
    match op.as_str() {
        "count" => {
            let item = item.as_deref()?;
            let total = ticks()
                .filter(|c| c.item == item && text_of(&c.value).is_some_and(|v| counts(item, &v)))
                .count();
            Some(total.to_string())
        }
        "points" => {
            let points = all_items(block);
            let total: u64 = ticks()
                .filter(|c| text_of(&c.value).is_some_and(|v| counts(&c.item, &v)))
                .map(|c| {
                    points
                        .iter()
                        .find(|i| i.item.key == c.item)
                        .map_or(0, |i| u64::from(i.points))
                })
                .sum();
            Some(total.to_string())
        }
        "sum" => {
            // A line total computed from quantity and price is the money that counts.
            let line = store::find_block(edition, block).ok().and_then(|(b, _)| {
                b.columns
                    .iter()
                    .flatten()
                    .find(|f| f.kind == FieldType::Money && f.computed.is_some())
                    .map(|f| f.key.clone())
            });
            let field = line.as_deref().or(field.as_deref())?;
            let mut engine = planner_engine::aggregate::Book::new(edition, hijri);
            engine.records.clone_from(&data.records);
            let total = data
                .records
                .iter()
                .filter(|r| &r.block == block)
                .filter(|r| {
                    filter
                        .iter()
                        .all(|(k, v)| r.values.get(k).and_then(text_of).as_deref() == v.as_str())
                })
                .filter(|r| {
                    let dated = r
                        .values
                        .get("tanggal")
                        .and_then(text_of)
                        .and_then(|d| d.parse::<NaiveDate>().ok());
                    dated.map_or_else(|| within(&r.period), |d| d >= span.0 && d <= span.1)
                })
                .filter_map(|r| engine.record_value(r, field).and_then(|v| v.number()))
                .try_fold(
                    rust_decimal::Decimal::ZERO,
                    rust_decimal::Decimal::checked_add,
                )?;
            Some(total.normalize().to_string())
        }
        _ => None,
    }
}

/// What a confirmed intent would change.
pub struct Offer {
    pub plan: Plan<Spot>,
    /// Cells that already hold something else.
    pub overwrites: usize,
    pub cells: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub block: String,
    pub period: String,
    pub person: String,
    pub item: String,
    pub field: String,
}

pub fn current(conn: &Connection, book: &str, at: &Spot) -> Result<Option<Value>, CafError> {
    let found: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT value_text, value_num FROM entries WHERE book_id = ?1 AND block_ref = ?2 AND period_key = ?3
             AND person_id = ?4 AND item_key = ?5 AND field_key = ?6 AND deleted_at IS NULL",
            params![book, at.block, at.period, at.person, at.item, at.field],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    Ok(found
        .and_then(|(text, num)| num.or(text))
        .map(Value::String))
}

/// The day keys from `from` to `to`, both included.
fn days(dates: &Dates, from: &str, to: &str) -> Vec<String> {
    let span = |key: &str| PeriodKey::parse(key).and_then(|k| k.span(dates.hijri));
    let (Some((first, _)), Some((_, last))) = (span(from), span(to)) else {
        return Vec::new();
    };
    if from == to {
        return vec![from.to_string()];
    }
    first
        .iter_days()
        .take_while(|d| *d <= last)
        .take(62)
        .filter_map(|d| dates.key(d, Grain::Day))
        .collect()
}

/// Numbers are compared and stored as decimal text.
fn as_text(value: &Value) -> Value {
    match value {
        Value::Number(n) => Value::String(n.to_string()),
        other => other.clone(),
    }
}

pub fn offer(
    conn: &Connection,
    dates: &Dates,
    book: &str,
    vocabulary: &Vocabulary,
    intent: &Intent,
) -> Result<Option<Offer>, CafError> {
    let block_of = |reference: &str| {
        vocabulary
            .blocks
            .iter()
            .find(|b| b.reference == reference)
            .ok_or_else(|| invalid("unknown block"))
    };
    let mut spots: Vec<(Spot, Option<Value>)> = Vec::new();
    match intent {
        Intent::SetCheck {
            block,
            item,
            persons,
            periods,
            value,
            ..
        } => {
            for person in if persons.is_empty() {
                vec![String::new()]
            } else {
                persons.clone()
            } {
                for period in days(dates, &periods.from, &periods.to) {
                    spots.push((
                        Spot {
                            block: block.clone(),
                            period,
                            person: person.clone(),
                            item: item.clone(),
                            field: "v".into(),
                        },
                        Some(json!(value)),
                    ));
                }
            }
        }
        Intent::ClearCheck {
            block,
            item,
            persons,
            periods,
        } => {
            for person in if persons.is_empty() {
                vec![String::new()]
            } else {
                persons.clone()
            } {
                for period in days(dates, &periods.from, &periods.to) {
                    spots.push((
                        Spot {
                            block: block.clone(),
                            period,
                            person: person.clone(),
                            item: item.clone(),
                            field: "v".into(),
                        },
                        None,
                    ));
                }
            }
        }
        Intent::SetValue {
            block,
            field,
            item,
            persons,
            periods,
            value,
        } => {
            block_of(block)?;
            for person in if persons.is_empty() {
                vec![String::new()]
            } else {
                persons.clone()
            } {
                spots.push((
                    Spot {
                        block: block.clone(),
                        period: periods.from.clone(),
                        person,
                        item: item.clone(),
                        field: field.clone(),
                    },
                    Some(as_text(value)),
                ));
            }
        }
        Intent::AddRecord {
            block,
            period,
            values,
        } => {
            let target = block_of(block)?;
            let mut person = String::new();
            if target.people.is_some() {
                person = values
                    .values()
                    .filter_map(Value::as_str)
                    .find(|v| vocabulary.people.iter().any(|p| p.key == *v))
                    .or(match target.people.as_deref() {
                        Some([only]) => Some(only.as_str()),
                        _ => None,
                    })
                    .ok_or_else(|| invalid("say for whom"))?
                    .to_string();
            }
            let values: Map<String, Value> = values
                .iter()
                .map(|(k, v)| (k.clone(), as_text(v)))
                .collect();
            return Ok(Some(Offer {
                plan: Plan::Record(NewRecord {
                    block: block.clone(),
                    period: period.clone(),
                    person,
                    values,
                }),
                overwrites: 0,
                cells: 1,
            }));
        }
        _ => return Ok(None),
    }
    let mut changes = Vec::new();
    let mut overwrites = 0;
    for (at, after) in spots {
        let before = current(conn, book, &at)?;
        if before == after {
            continue;
        }
        if before.is_some() && after.is_some() {
            overwrites += 1;
        }
        changes.push(Change { at, before, after });
    }
    Ok(Some(Offer {
        cells: changes.len(),
        overwrites,
        plan: Plan::Cells(changes),
    }))
}

/// Writes go through the same store functions, so the same licence and checks apply.
pub struct Writer<'a> {
    pub conn: &'a mut Connection,
    pub edition: &'a Edition,
    pub hijri: &'a Hijri,
    pub actor: &'a Actor,
    pub license: &'a dyn super::LicenseGate,
    pub book: &'a str,
}

impl Writer<'_> {
    fn parts(&mut self) -> (&mut Connection, Ctx<'_>) {
        (
            self.conn,
            Ctx {
                edition: self.edition,
                hijri: self.hijri,
                actor: self.actor,
                license: self.license,
            },
        )
    }
}

impl Book for Writer<'_> {
    type Address = Spot;
    type Error = CafError;

    fn read(&self, at: &Spot) -> Result<Option<Value>, CafError> {
        current(self.conn, self.book, at)
    }

    fn write(&mut self, at: &Spot, value: Option<&Value>) -> Result<(), CafError> {
        let address = Address {
            block: at.block.clone(),
            period: PeriodKey::parse(&at.period).ok_or_else(|| invalid("unknown period"))?,
            person: at.person.clone(),
            item: at.item.clone(),
            field: at.field.clone(),
        };
        let book = self.book;
        let (conn, ctx) = self.parts();
        store::set_entry(conn, &ctx, book, &address, value.unwrap_or(&Value::Null))
    }

    fn add(&mut self, record: &NewRecord) -> Result<String, CafError> {
        let period = PeriodKey::parse(&record.period).ok_or_else(|| invalid("unknown period"))?;
        let book = self.book;
        let (conn, ctx) = self.parts();
        store::save_record(
            conn,
            &ctx,
            book,
            &store::RecordInput {
                id: None,
                block: &record.block,
                period,
                person: &record.person,
                values: &record.values,
            },
        )
    }

    fn row(&self, id: &str) -> Result<Option<Map<String, Value>>, CafError> {
        let data: Option<String> = self
            .conn
            .query_row(
                "SELECT data_json FROM records WHERE id = ?1 AND book_id = ?2 AND deleted_at IS NULL",
                [id, self.book],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(data.and_then(|d| serde_json::from_str(&d).ok()))
    }

    fn delete(&mut self, id: &str) -> Result<(), CafError> {
        let book = self.book;
        let (conn, ctx) = self.parts();
        store::delete_record(conn, &ctx, book, id)
    }
}

/// The intent of a sentence about the sample data of an edition, with the answer of a query.
/// Needs no database, so it serves the offline tests.
pub fn understand_sample(edition: &Edition, today: NaiveDate, text: &str) -> Value {
    let hijri = Hijri::bundled();
    let data = super::data::sample(edition);
    let dates = Dates {
        edition,
        hijri: &hijri,
        today,
    };
    let intent = hana_core::parse::parse(text, &vocabulary(edition, &data, today), &dates);
    let mut out = serde_json::to_value(&intent).unwrap_or_default();
    if let Some(found) = answer(edition, &hijri, &data, today, &intent)
        && let Some(map) = out.as_object_mut()
    {
        map.insert("answer".into(), json!(found));
    }
    out
}
