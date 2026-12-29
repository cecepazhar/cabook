//! The view of one page: values, records and computed results in one value. The screen and
//! the printed page only draw what is here; they never build an address or add anything up.

use super::data::{BookData, Reach};
use super::invalid;
use super::store::{self, PersonRow};
use crate::error::CafError;
use chrono::{Datelike, NaiveDate, NaiveDateTime};
use edition_format::{
    Available, Axis, AxisFrom, Block, BlockType, Bucket, Edition, Field, FieldType, Item, Page,
    PersonScope, Source, Status, System, Text, Window,
};
use planner_engine::address::{Address, AxisValue, Context, address};
use planner_engine::aggregate::{Book, Person, Record, Scope, Value, window_kind};
use planner_engine::availability::is_available;
use planner_engine::period;
use planner_engine::{Hijri, Kind, PeriodKey};
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

pub struct PageRequest<'a> {
    pub page: &'a str,
    /// Canonical period key. Wins over `date`.
    pub period: Option<&'a str>,
    /// Jump to the period that holds this date.
    pub date: Option<NaiveDate>,
    pub person: Option<&'a str>,
    pub show_hidden: bool,
}

/// Blocks whose data a page needs: its own blocks and everything they compute from.
pub fn blocks_of(edition: &Edition, page: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut todo: Vec<String> = edition
        .pages
        .get(page)
        .map(|p| {
            p.blocks
                .iter()
                .map(|b| format!("{page}.{}", b.id))
                .collect()
        })
        .unwrap_or_default();
    while let Some(reference) = todo.pop() {
        if !seen.insert(reference.clone()) {
            continue;
        }
        if let Ok((block, _)) = store::find_block(edition, &reference)
            && let Ok(json) = serde_json::to_value(block)
        {
            referenced(&json, &mut todo);
        }
    }
    seen.into_iter().collect()
}

/// Block references anywhere inside a block definition.
fn referenced(v: &Json, out: &mut Vec<String>) {
    match v {
        Json::Object(map) => {
            for (key, value) in map {
                match value {
                    Json::String(s)
                        if (key == "block" || key == "view_of" || key == "ref")
                            && s.contains('.') =>
                    {
                        out.push(s.clone());
                    }
                    _ => referenced(value, out),
                }
            }
        }
        Json::Array(list) => list.iter().for_each(|x| referenced(x, out)),
        _ => {}
    }
}

/// Ordered periods of one kind in the book's ten years.
pub fn periods(edition: &Edition, hijri: &Hijri, kind: Kind) -> Vec<PeriodKey> {
    let cal = &edition.manifest.calendar;
    let season = (cal.system == System::Hijri)
        .then(|| cal.season_month.map(u32::from))
        .flatten();
    period::list(hijri, kind, cal.from, cal.to, season)
}

/// The period to show for a date: the one that holds it, else the next one, else the last.
pub fn period_for(
    edition: &Edition,
    hijri: &Hijri,
    kind: Kind,
    date: NaiveDate,
) -> Option<PeriodKey> {
    let all = periods(edition, hijri, kind);
    all.iter()
        .find(|p| p.span(hijri).is_none_or(|(_, last)| last >= date))
        .or_else(|| all.last())
        .copied()
}

fn json_value(v: &Value) -> Json {
    match v {
        Value::Number(n) => Json::String(n.normalize().to_string()),
        Value::Text(t) => Json::String(t.clone()),
        Value::List(l) => json!(l),
    }
}

fn period_json(hijri: &Hijri, key: PeriodKey) -> Json {
    let span = key.span(hijri);
    let (hy, hm, hd) = match key {
        PeriodKey::Season(y, m) => (Some(y), Some(m), None),
        PeriodKey::HijriDay(y, m, d) => (Some(y), Some(m), Some(d)),
        PeriodKey::Day(d) => hijri
            .from_gregorian(d)
            .map_or((None, None, None), |(y, m, d)| (Some(y), Some(m), Some(d))),
        _ => (None, None, None),
    };
    json!({
        "key": key.to_string(),
        "kind": format!("{:?}", key.kind()).to_lowercase(),
        "from": span.map(|s| s.0.to_string()),
        "to": span.map(|s| s.1.to_string()),
        "hijri": hy.map(|y| json!({"year": y, "month": hm, "day": hd})),
    })
}

fn allowed(roles: Option<&Vec<String>>, role: &str) -> bool {
    roles.is_none_or(|r| r.is_empty() || r.iter().any(|x| x == role))
}

struct Label {
    key: String,
    text: Text,
    hidden: bool,
    custom: bool,
    item: Option<Item>,
}

struct View<'a> {
    edition: &'a Edition,
    data: &'a BookData,
    hijri: &'a Hijri,
    book: Book<'a>,
    now: NaiveDateTime,
    show_hidden: bool,
}

impl<'a> View<'a> {
    fn people(
        &self,
        roles: Option<&Vec<String>>,
        more: Option<&Vec<String>>,
    ) -> Vec<&'a PersonRow> {
        let data: &'a BookData = self.data;
        data.people
            .iter()
            .filter(|p| !p.hidden && allowed(roles, &p.role) && allowed(more, &p.role))
            .collect()
    }

    /// Items of a list with the user's renames, order, hides and additions.
    fn items(&self, list: &str) -> Vec<Label> {
        let pack = self
            .edition
            .lists
            .lists
            .get(list)
            .map(|l| l.items.as_slice())
            .unwrap_or_default();
        let custom: BTreeMap<&str, &store::CustomItem> = self
            .data
            .items
            .iter()
            .filter(|c| c.list == list)
            .map(|c| (c.key.as_str(), c))
            .collect();
        let mut out: Vec<(i64, usize, Label)> = Vec::new();
        for (i, item) in pack.iter().enumerate() {
            let over = custom.get(item.key.as_str());
            let text = over
                .and_then(|c| c.label.clone())
                .map_or_else(|| item.label.clone(), |id| Text { id, en: None });
            out.push((
                over.and_then(|c| c.sort)
                    .unwrap_or(i64::try_from(i).unwrap_or(0) * 10),
                i,
                Label {
                    key: item.key.clone(),
                    text,
                    hidden: over.is_some_and(|c| c.hidden),
                    custom: false,
                    item: Some(item.clone()),
                },
            ));
        }
        for (i, c) in self
            .data
            .items
            .iter()
            .filter(|c| c.list == list && c.key.starts_with("u-"))
            .enumerate()
        {
            let text = Text {
                id: c.label.clone().unwrap_or_default(),
                en: None,
            };
            let n = pack.len() + i;
            out.push((
                c.sort.unwrap_or(i64::try_from(n).unwrap_or(0) * 10),
                n,
                Label {
                    key: c.key.clone(),
                    text,
                    hidden: c.hidden,
                    custom: true,
                    item: None,
                },
            ));
        }
        // A later version of a pack may no longer list a key the user has filled. It stays
        // readable as a hidden item.
        let orphans: BTreeSet<(&str, &str)> = self
            .data
            .cells
            .iter()
            .filter(|c| !c.item.is_empty() && !out.iter().any(|(_, _, l)| l.key == c.item))
            .map(|c| (c.item.as_str(), c.block.as_str()))
            .collect();
        let mut seen = BTreeSet::new();
        for (key, block) in orphans {
            let uses = store::find_block(self.edition, block).is_ok_and(|(b, _)| {
                [&b.rows, &b.cols]
                    .into_iter()
                    .flatten()
                    .any(|a| a.list.as_deref() == Some(list))
            });
            if uses && seen.insert(key) {
                let n = out.len();
                let text = Text {
                    id: key.to_owned(),
                    en: None,
                };
                out.push((
                    i64::MAX,
                    n,
                    Label {
                        key: key.to_owned(),
                        text,
                        hidden: true,
                        custom: false,
                        item: None,
                    },
                ));
            }
        }
        out.sort_by_key(|(sort, i, _)| (*sort, *i));
        out.into_iter()
            .map(|(_, _, l)| l)
            .filter(|l| self.show_hidden || !l.hidden)
            .collect()
    }

    /// Pack fields plus the user's own for this block.
    fn fields(&self, reference: &str, pack: &[Field]) -> Vec<(Field, bool)> {
        let mut out: Vec<(Field, bool)> = pack.iter().map(|f| (f.clone(), false)).collect();
        for f in self.data.fields.iter().filter(|f| f.block == reference) {
            if f.hidden && !self.show_hidden {
                continue;
            }
            let json = json!({"key": f.key, "label": {"id": f.label}, "type": f.kind.as_str()});
            if let Ok(field) = serde_json::from_value(json) {
                out.push((field, true));
            }
        }
        out
    }

    fn field_json(&self, field: &Field, custom: bool) -> Json {
        let mut v = serde_json::to_value(field).unwrap_or_default();
        if let Some(map) = v.as_object_mut() {
            map.remove("computed");
            map.insert("computed".into(), Json::Bool(field.computed.is_some()));
            map.insert("custom".into(), Json::Bool(custom));
            if let Some(list) = field.options_from.as_deref() {
                let options: Vec<Json> = self
                    .items(list)
                    .into_iter()
                    .map(|l| json!({"key": l.key, "label": l.text}))
                    .collect();
                map.insert("options".into(), Json::Array(options));
            }
            if let Some(target) = field.target.as_deref() {
                let label = field.ref_label.as_deref().unwrap_or_default();
                let options: Vec<Json> = self
                    .data
                    .records
                    .iter()
                    .filter(|r| r.block == target)
                    .map(|r| {
                        let text = r
                            .values
                            .get(label)
                            .map(json_value)
                            .unwrap_or_else(|| Json::String(r.id.clone()));
                        json!({"key": r.id, "label": {"id": text}})
                    })
                    .collect();
                map.insert("options".into(), Json::Array(options));
            }
            if field.kind == FieldType::Person {
                let options: Vec<Json> = self
                    .people(None, None)
                    .into_iter()
                    .map(|p| json!({"key": p.id, "label": {"id": p.name}}))
                    .collect();
                map.insert("options".into(), Json::Array(options));
            }
        }
        v
    }

    fn stored(&self, at: &Address) -> Option<&Value> {
        self.book
            .cell(&at.block, at.period, &at.person, &at.item, &at.field)
            .map(|c| &c.value)
    }

    /// One editable or computed cell. `off` means it cannot be set now.
    fn cell(
        &self,
        at: &Address,
        field: &Field,
        custom: bool,
        item: Option<&Item>,
        scope: Scope,
    ) -> Json {
        let computed = field.computed.as_ref().and_then(|source| {
            self.book.source(
                source,
                &at.block,
                Scope {
                    row: Some(&at.item),
                    period: at.period,
                    ..scope
                },
            )
        });
        let value = if field.computed.is_some() {
            computed.as_ref().map(|v| match (v, field.kind) {
                (Value::Number(n), FieldType::Money) => Value::Number(n.round_dp_with_strategy(
                    0,
                    rust_decimal::RoundingStrategy::MidpointAwayFromZero,
                )),
                _ => v.clone(),
            })
        } else {
            self.stored(at).cloned()
        };
        let rule = item.and_then(|i| i.available).unwrap_or(Available::Day);
        let early = field.kind == FieldType::Check
            && at.period.kind() == Kind::Day
            && at
                .period
                .span(self.hijri)
                .is_some_and(|(day, _)| !is_available(rule, day, self.now));
        let mut out = json!({
            "at": {"block": at.block, "period": at.period.to_string(), "person": at.person, "item": at.item, "field": at.field},
            "field": self.field_json(field, custom),
            "value": value.as_ref().map(json_value),
            "off": early || field.computed.is_some(),
        });
        if field.kind == FieldType::Check
            && let Some(states) = item.and_then(|i| i.states.as_ref())
            && let Some(map) = out.as_object_mut()
        {
            map.insert(
                "states".into(),
                serde_json::to_value(states).unwrap_or_default(),
            );
        }
        out
    }

    fn axis(
        &self,
        block: &Block,
        reference: &str,
        axis: &Axis,
        period: PeriodKey,
    ) -> Vec<(AxisValue, Json, Option<Item>, Option<Field>)> {
        match axis.from {
            AxisFrom::List => self
                .items(axis.list.as_deref().unwrap_or_default())
                .into_iter()
                .map(|l| {
                    let head = json!({"key": l.key, "label": l.text, "hidden": l.hidden, "custom": l.custom});
                    (AxisValue::Item(l.key), head, l.item, None)
                })
                .collect(),
            AxisFrom::People => self
                .people(block.person_roles.as_ref(), axis.roles.as_ref())
                .into_iter()
                .map(|p| {
                    (AxisValue::Person(p.id.clone()), json!({"key": p.id, "label": {"id": p.name}}), None, None)
                })
                .collect(),
            AxisFrom::Days => days(self.hijri, period, axis.range)
                .into_iter()
                .map(|(n, key)| {
                    let date = key.span(self.hijri).map(|s| s.0.to_string());
                    let head = json!({"key": key.to_string(), "label": {"id": n.to_string()}, "day": n, "date": date});
                    (AxisValue::Day(key), head, None, None)
                })
                .collect(),
            AxisFrom::Fields => self
                .fields(reference, axis.fields.as_deref().unwrap_or_default())
                .into_iter()
                .map(|(f, custom)| {
                    let head = json!({"key": f.key, "label": f.label, "custom": custom, "field": self.field_json(&f, custom)});
                    (AxisValue::Field(f.key.clone()), head, None, Some(f))
                })
                .collect(),
            AxisFrom::Single => vec![(AxisValue::Single, json!({"key": "v", "label": {"id": ""}}), None, None)],
        }
    }

    fn grid(&self, page_key: &str, block: &'a Block, scope: Scope) -> Result<Json, CafError> {
        let own = format!("{page_key}.{}", block.id);
        let (source, reference) = match block.view_of.as_deref() {
            Some(target) => (
                store::find_block(self.edition, target)?.0,
                target.to_string(),
            ),
            None => (block, own),
        };
        let rows_axis = block
            .rows
            .as_ref()
            .or(source.rows.as_ref())
            .ok_or_else(|| invalid("grid without rows"))?;
        let cols_axis = block
            .cols
            .as_ref()
            .or(source.cols.as_ref())
            .ok_or_else(|| invalid("grid without columns"))?;
        let rows = self.axis(source, &reference, rows_axis, scope.period);
        let cols = self.axis(source, &reference, cols_axis, scope.period);
        let fixed = block.item.clone().unwrap_or_default();
        let fixed_item = self.book_item(source, &fixed);
        let context = Context {
            block: &reference,
            period: scope.period,
            person: if source.per_person == Some(true) {
                scope.person
            } else {
                ""
            },
            item: &fixed,
            field: source.cell.as_ref().map_or("", |f| f.key.as_str()),
        };
        let mut cells = Vec::new();
        for (row, _, row_item, row_field) in &rows {
            let mut line = Vec::new();
            for (col, _, col_item, col_field) in &cols {
                let at = address(&context, row, col);
                let item = row_item
                    .as_ref()
                    .or(col_item.as_ref())
                    .or(fixed_item.as_ref());
                let field = col_field
                    .as_ref()
                    .or(row_field.as_ref())
                    .or(source.cell.as_ref());
                let Some(field) = field else { continue };
                let who = self.data.people.iter().find(|p| p.id == at.person);
                if who.is_some_and(|p| !allowed(field.roles.as_ref(), &p.role)) {
                    line.push(Json::Null);
                    continue;
                }
                let custom = self
                    .data
                    .fields
                    .iter()
                    .any(|f| f.block == reference && f.key == field.key);
                line.push(self.cell(&at, field, custom, item, scope));
            }
            cells.push(Json::Array(line));
        }
        let list = [rows_axis, cols_axis]
            .into_iter()
            .find_map(|a| a.list.as_deref());
        let extensible = list.filter(|l| {
            self.edition
                .lists
                .lists
                .get(*l)
                .is_some_and(|l| l.extensible)
        });
        let fields_axis = [rows_axis, cols_axis]
            .into_iter()
            .any(|a| a.from == AxisFrom::Fields);
        Ok(json!({
            "source": reference,
            "rows": rows.into_iter().map(|r| r.1).collect::<Vec<_>>(),
            "cols": cols.into_iter().map(|c| c.1).collect::<Vec<_>>(),
            "cells": cells,
            "list": extensible.filter(|_| block.view_of.is_none()),
            "addField": fields_axis && block.view_of.is_none(),
        }))
    }

    fn book_item(&self, block: &Block, key: &str) -> Option<Item> {
        if key.is_empty() {
            return None;
        }
        [&block.rows, &block.cols]
            .into_iter()
            .flatten()
            .filter_map(|a| a.list.as_deref())
            .flat_map(|l| self.items(l))
            .find(|l| l.key == key)
            .and_then(|l| l.item)
    }

    fn fields_block(&self, reference: &str, block: &Block, scope: Scope) -> Json {
        let person = if block.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        let list: Vec<Json> = self
            .fields(reference, block.fields.as_deref().unwrap_or_default())
            .into_iter()
            .map(|(f, custom)| {
                let at = Address {
                    block: reference.to_string(),
                    period: scope.period,
                    person: person.to_string(),
                    item: String::new(),
                    field: f.key.clone(),
                };
                self.cell(&at, &f, custom, None, scope)
            })
            .collect();
        json!({"cells": list, "addField": true})
    }

    fn schedule(&self, reference: &str, block: &Block, scope: Scope) -> Json {
        let person = if block.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        let fields = self.fields(reference, block.fields.as_deref().unwrap_or_default());
        let rows: Vec<Json> = store::slots(block)
            .into_iter()
            .map(|slot| {
                let cells: Vec<Json> = fields
                    .iter()
                    .map(|(f, custom)| {
                        let at = Address {
                            block: reference.to_string(),
                            period: scope.period,
                            person: person.to_string(),
                            item: slot.clone(),
                            field: f.key.clone(),
                        };
                        self.cell(&at, f, *custom, None, scope)
                    })
                    .collect();
                json!({"slot": slot, "cells": cells})
            })
            .collect();
        let heads: Vec<Json> = fields.iter().map(|(f, c)| self.field_json(f, *c)).collect();
        json!({"fields": heads, "slots": rows})
    }

    fn table(&self, reference: &str, block: &Block, scope: Scope) -> Json {
        let columns = self.fields(reference, block.columns.as_deref().unwrap_or_default());
        let person = if block.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        let records: Vec<&Record> = self
            .book
            .records
            .iter()
            .filter(|r| {
                r.block == reference && r.person == person && scope.period.contains(&r.period)
            })
            .collect();
        let rows: Vec<Json> = records
            .iter()
            .map(|r| {
                let mut values = Map::new();
                for (f, _) in &columns {
                    if let Some(v) = self.book.record_value(r, &f.key) {
                        values.insert(f.key.clone(), json_value(&v));
                    }
                }
                json!({"id": r.id, "values": values})
            })
            .collect();
        let totals: Vec<Json> = block
            .totals
            .iter()
            .flatten()
            .map(|t| {
                let numbers: Vec<rust_decimal::Decimal> = records
                    .iter()
                    .filter_map(|r| self.book.record_value(r, &t.column).and_then(|v| v.number()))
                    .collect();
                let sum = numbers.iter().try_fold(rust_decimal::Decimal::ZERO, |a, b| a.checked_add(*b));
                let value = match t.op {
                    edition_format::TotalOp::Sum => sum,
                    edition_format::TotalOp::Count => Some(rust_decimal::Decimal::from(records.len())),
                    edition_format::TotalOp::Avg => sum.and_then(|s| s.checked_div(rust_decimal::Decimal::from(numbers.len()))),
                };
                json!({"column": t.column, "op": format!("{:?}", t.op).to_lowercase(), "value": value.map(|v| v.round_dp(2).normalize().to_string())})
            })
            .collect();
        let heads: Vec<Json> = columns
            .iter()
            .map(|(f, c)| self.field_json(f, *c))
            .collect();
        json!({"columns": heads, "rows": rows, "totals": totals, "addField": true, "person": person, "period": scope.period.to_string()})
    }

    /// People a `each` source reports on: those the source block allows.
    fn each_people(&self, source: &Source) -> Vec<&'a PersonRow> {
        let roles = source
            .block
            .as_deref()
            .and_then(|b| store::find_block(self.edition, b).ok())
            .and_then(|(b, _)| {
                b.person_roles.clone().or_else(|| {
                    [&b.rows, &b.cols]
                        .into_iter()
                        .flatten()
                        .find(|a| a.from == AxisFrom::People)
                        .and_then(|a| a.roles.clone())
                })
            });
        self.people(roles.as_ref(), None)
    }

    /// One result, or one per person for `each` sources.
    fn results(&self, source: &Source, home: &str, scope: Scope) -> Vec<Json> {
        let each = source.person == Some(PersonScope::Each)
            || source
                .vars
                .iter()
                .flatten()
                .any(|(_, v)| v.person == Some(PersonScope::Each));
        if !each {
            return vec![
                json!({"person": Json::Null, "value": self.book.source(source, home, scope).as_ref().map(json_value)}),
            ];
        }
        let probe = source
            .vars
            .iter()
            .flatten()
            .map(|(_, v)| v)
            .find(|v| v.person == Some(PersonScope::Each))
            .unwrap_or(source);
        self.each_people(probe)
            .into_iter()
            .map(|p| {
                let value = self.book.source(
                    source,
                    home,
                    Scope {
                        person: &p.id,
                        ..scope
                    },
                );
                json!({"person": p.name, "value": value.as_ref().map(json_value)})
            })
            .collect()
    }

    fn calendar(&self, block: &Block, scope: Scope) -> Json {
        let span = scope.period.span(self.hijri);
        let mut days = Vec::new();
        if let Some((from, to)) = span {
            let mut d = from;
            while d <= to {
                let mut marks = Vec::new();
                for mark in block.marks.iter().flatten() {
                    for r in self.book.records.iter().filter(|r| r.block == mark.block) {
                        let Some(Value::Text(date)) = r.values.get(&mark.date_field) else {
                            continue;
                        };
                        let Ok(date) = date.parse::<NaiveDate>() else {
                            continue;
                        };
                        let yearly = mark
                            .repeat_field
                            .as_deref()
                            .and_then(|f| r.values.get(f))
                            .is_some_and(repeats_yearly);
                        if date == d
                            || (yearly
                                && d >= date
                                && (date.month(), date.day()) == (d.month(), d.day()))
                        {
                            let title = r.values.get(&mark.title_field).map(json_value);
                            marks.push(json!({"label": mark.label, "title": title}));
                        }
                    }
                }
                let hijri = (block.show_hijri == Some(true))
                    .then(|| self.hijri.from_gregorian(d))
                    .flatten()
                    .map(|(y, m, day)| json!({"year": y, "month": m, "day": day}));
                days.push(json!({"date": d.to_string(), "weekday": d.weekday().num_days_from_monday(), "hijri": hijri, "marks": marks}));
                let Some(next) = d.succ_opt() else { break };
                d = next;
            }
        }
        json!({"days": days})
    }

    fn chart(&mut self, block: &'a Block, reference: &str, page_kind: Kind, scope: Scope) -> Json {
        let bucket = block.x.unwrap_or(Bucket::Month);
        let kind = match bucket {
            Bucket::Day | Bucket::RecordDate => Kind::Day,
            Bucket::Week => Kind::Week,
            Bucket::Month => Kind::Month,
            Bucket::Quarter => Kind::Quarter,
            Bucket::Year => Kind::Year,
            Bucket::Season => Kind::Season,
        };
        let mut buckets: Vec<PeriodKey> = periods(self.edition, self.hijri, kind)
            .into_iter()
            .filter(|p| page_kind == Kind::Book || scope.period.contains(p))
            .collect();
        // Rows that carry their own date are put in the bucket of that date.
        let original = self.book.records.clone();
        if let Some(field) = block.date_field.as_deref() {
            for r in &mut self.book.records {
                if let Some(Value::Text(t)) = r.values.get(field)
                    && let Ok(date) = t.parse::<NaiveDate>()
                {
                    r.period = PeriodKey::Day(date);
                }
            }
        }
        // A chart by record date has a point only where something was recorded,
        // never one for every day of the book.
        if bucket == Bucket::RecordDate {
            let recorded: std::collections::HashSet<PeriodKey> =
                self.book.records.iter().map(|r| r.period).collect();
            buckets.retain(|b| recorded.contains(b));
        }
        let mut series: Vec<(Json, Option<String>, Vec<Option<Json>>)> = Vec::new();
        for s in block.series.iter().flatten() {
            let people: Vec<Option<&PersonRow>> = if s.source.person == Some(PersonScope::Each) {
                self.each_people(&s.source).into_iter().map(Some).collect()
            } else {
                vec![None]
            };
            for person in people {
                let mut source = s.source.clone();
                // The bucket replaces the window.
                source.window = None;
                for v in source.vars.iter_mut().flat_map(|m| m.values_mut()) {
                    v.window = None;
                }
                let values: Vec<Option<Json>> = buckets
                    .iter()
                    .map(|&b| {
                        let at = Scope {
                            period: b,
                            person: person.map_or(scope.person, |p| p.id.as_str()),
                            row: None,
                        };
                        self.book
                            .source(&source, reference, at)
                            .as_ref()
                            .map(json_value)
                    })
                    .collect();
                series.push((json!(s.label), person.map(|p| p.name.clone()), values));
            }
        }
        self.book.records = original;
        // Other blocks may date their rows with the same field: drop empty dates.
        let used: Vec<usize> = (0..buckets.len())
            .filter(|&i| {
                bucket != Bucket::RecordDate
                    || series
                        .iter()
                        .any(|(_, _, ys)| ys.get(i).is_some_and(Option::is_some))
            })
            .collect();
        let series: Vec<Json> = series
            .into_iter()
            .map(|(label, person, ys)| {
                let points: Vec<Json> = used
                    .iter()
                    .filter_map(|&i| {
                        let x = period_json(self.hijri, *buckets.get(i)?);
                        Some(json!({"x": x, "y": ys.get(i)?}))
                    })
                    .collect();
                json!({"label": label, "person": person, "points": points})
            })
            .collect();
        json!({"kind": block.chart_kind, "x": block.x, "series": series})
    }

    fn reading(&self, block: &Block, period: PeriodKey) -> Option<Json> {
        let set = self.edition.content.get(block.content.as_deref()?)?;
        let day = match period {
            PeriodKey::HijriDay(_, _, d) => Some(d),
            PeriodKey::Day(d) => Some(d.day()),
            _ => None,
        };
        let items: Vec<&edition_format::ContentItem> = set
            .items
            .iter()
            .filter(|i| {
                !set.review_required
                    || (i.status == Status::Approved
                        && i.reviewed_by
                            .as_deref()
                            .is_some_and(|r| !r.trim().is_empty())
                        && i.reviewed_at.is_some())
            })
            .filter(|i| {
                block.select != Some(edition_format::Select::ByDay) || i.day.map(u32::from) == day
            })
            .collect();
        (!items.is_empty()).then(|| json!({"items": items}))
    }

    fn calculator(&self, reference: &str, block: &Block, scope: Scope) -> Json {
        let person = if block.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        let inputs: Vec<Json> = block
            .inputs
            .iter()
            .flatten()
            .map(|f| {
                let at = Address {
                    block: reference.to_string(),
                    period: scope.period,
                    person: person.to_string(),
                    item: String::new(),
                    field: f.key.clone(),
                };
                let mut cell = self.cell(&at, f, false, None, scope);
                let empty = cell.get("value").is_none_or(Json::is_null);
                if let Some(map) = cell.as_object_mut().filter(|_| empty) {
                    let placeholder = f
                        .default_from
                        .map(|_| {
                            Json::String(
                                self.data
                                    .people
                                    .iter()
                                    .filter(|p| !p.hidden)
                                    .count()
                                    .to_string(),
                            )
                        })
                        .or_else(|| {
                            f.default
                                .as_ref()
                                .map(|d| Json::String(d.to_string().trim_matches('"').to_string()))
                        })
                        .unwrap_or(Json::Null);
                    map.insert("placeholder".into(), placeholder);
                }
                cell
            })
            .collect();
        let outputs: Vec<Json> = block
            .outputs
            .iter()
            .flatten()
            .map(|o| {
                let value = self.book.calculator(reference, &o.key, scope);
                json!({"key": o.key, "label": o.label, "format": o.format, "unit": o.unit, "value": value.as_ref().map(json_value)})
            })
            .collect();
        json!({"inputs": inputs, "outputs": outputs, "note": block.note})
    }

    fn block(
        &mut self,
        page_key: &str,
        block: &'a Block,
        page_kind: Kind,
        scope: Scope,
    ) -> Result<Option<Json>, CafError> {
        let reference = format!("{page_key}.{}", block.id);
        let body = match block.kind {
            BlockType::People => json!({
                "people": self.data.people,
                "roles": self.edition.manifest.people.roles,
            }),
            BlockType::Text => json!({"body": block.body}),
            BlockType::Fields => self.fields_block(&reference, block, scope),
            BlockType::Grid => self.grid(page_key, block, scope)?,
            BlockType::Table => self.table(&reference, block, scope),
            BlockType::Schedule => self.schedule(&reference, block, scope),
            BlockType::Calendar => self.calendar(block, scope),
            BlockType::Chart => self.chart(block, &reference, page_kind, scope),
            BlockType::Summary => {
                let tiles: Vec<Json> = block
                    .tiles
                    .iter()
                    .flatten()
                    .map(|t| json!({"label": t.label, "format": t.format, "results": self.results(&t.source, &reference, scope)}))
                    .collect();
                json!({"tiles": tiles})
            }
            BlockType::Goal => {
                let target = block
                    .target
                    .as_ref()
                    .and_then(|s| self.book.source(s, &reference, scope));
                let progress = block
                    .progress
                    .as_ref()
                    .and_then(|s| self.book.source(s, &reference, scope));
                json!({
                    "target": target.as_ref().map(json_value),
                    "progress": progress.as_ref().map(json_value),
                    "unit": block.unit,
                    "format": block.format,
                })
            }
            BlockType::Calculator => self.calculator(&reference, block, scope),
            BlockType::Reading => match self.reading(block, scope.period) {
                Some(v) => v,
                None => return Ok(None),
            },
        };
        let mut out = json!({
            "id": block.id,
            "ref": reference,
            "type": block.kind.as_str(),
            "title": block.title,
            "help": block.help,
            "perPerson": block.per_person == Some(true),
        });
        if let (Some(out), Json::Object(body)) = (out.as_object_mut(), body) {
            out.extend(body);
        }
        Ok(Some(out))
    }
}

fn repeats_yearly(v: &Value) -> bool {
    matches!(v, Value::Text(t) if t != "tidak" && t != "sekali")
}

/// The day keys inside a period, numbered from 1.
fn days(hijri: &Hijri, period: PeriodKey, range: Option<[u8; 2]>) -> Vec<(u32, PeriodKey)> {
    let all: Vec<(u32, PeriodKey)> = match period {
        PeriodKey::Season(y, m) => (1..=hijri.length(y, m).unwrap_or(0))
            .map(|d| (d, PeriodKey::HijriDay(y, m, d)))
            .collect(),
        _ => {
            let Some((from, to)) = period.span(hijri) else {
                return Vec::new();
            };
            from.iter_days()
                .take_while(|d| *d <= to)
                .enumerate()
                .map(|(i, d)| (u32::try_from(i + 1).unwrap_or(0), PeriodKey::Day(d)))
                .collect()
        }
    };
    match range {
        Some([a, b]) => all
            .into_iter()
            .filter(|(n, _)| (u32::from(a)..=u32::from(b)).contains(n))
            .collect(),
        None => all,
    }
}

/// The period a request asks for: the given key, else the one holding the date.
fn requested_period(
    edition: &Edition,
    hijri: &Hijri,
    today: NaiveDate,
    request: &PageRequest,
) -> Result<PeriodKey, CafError> {
    let page = edition
        .pages
        .get(request.page)
        .ok_or_else(|| invalid("unknown page"))?;
    let kind = store::kind_of(page.period);
    match request.period {
        Some(text) => {
            let key = PeriodKey::parse(text).ok_or_else(|| invalid("unknown period"))?;
            if key.kind() != kind {
                return Err(invalid("period does not fit this page"));
            }
            Ok(key)
        }
        None => period_for(edition, hijri, kind, request.date.unwrap_or(today))
            .ok_or_else(|| invalid("this page has no period")),
    }
}

/// Which day rows a page can use. Every aggregate looks at the page's period widened to its
/// window, so older and later days are not loaded. A `book` window needs the whole history of its
/// block, and of everything that block in turn reads.
pub fn reach(
    edition: &Edition,
    hijri: &Hijri,
    today: NaiveDate,
    request: &PageRequest,
    blocks: &[String],
) -> Reach {
    let Ok(key) = requested_period(edition, hijri, today, request) else {
        return Reach::default();
    };
    let Some(mut span) = key.span(hijri) else {
        return Reach::default();
    };
    let mut whole: Vec<String> = Vec::new();
    for reference in blocks {
        let Ok((block, _)) = store::find_block(edition, reference) else {
            continue;
        };
        let Ok(json) = serde_json::to_value(block) else {
            continue;
        };
        let mut todo = vec![&json];
        while let Some(node) = todo.pop() {
            match node {
                Json::Object(map) => {
                    match map.get("window").and_then(Json::as_str) {
                        Some("book") => whole.push(
                            map.get("block")
                                .and_then(Json::as_str)
                                .map_or_else(|| reference.clone(), str::to_owned),
                        ),
                        Some(name) => {
                            let wider = serde_json::from_value(json!(name))
                                .ok()
                                .and_then(|w: Window| window_kind(w))
                                .and_then(|k| key.widen(k))
                                .and_then(|p| p.span(hijri));
                            if let Some((from, to)) = wider {
                                span = (span.0.min(from), span.1.max(to));
                            }
                        }
                        None => {}
                    }
                    todo.extend(map.values());
                }
                Json::Array(list) => todo.extend(list),
                _ => {}
            }
        }
    }
    let mut full = BTreeSet::new();
    while let Some(reference) = whole.pop() {
        if !full.insert(reference.clone()) {
            continue;
        }
        if let Ok((block, _)) = store::find_block(edition, &reference)
            && let Ok(json) = serde_json::to_value(block)
        {
            referenced(&json, &mut whole);
        }
    }
    // A week that starts in the neighbouring month is shown whole.
    let week = chrono::Days::new(7);
    Reach {
        days: span
            .0
            .checked_sub_days(week)
            .zip(span.1.checked_add_days(week)),
        whole: full,
    }
}

/// Builds the view of one page.
pub fn page(
    edition: &Edition,
    hijri: &Hijri,
    data: &BookData,
    now: NaiveDateTime,
    request: &PageRequest,
) -> Result<Json, CafError> {
    let page: &Page = edition
        .pages
        .get(request.page)
        .ok_or_else(|| invalid("unknown page"))?;
    let kind = store::kind_of(page.period);
    let today = now.date();
    let key = requested_period(edition, hijri, today, request)?;
    let all = periods(edition, hijri, kind);
    let index = all
        .iter()
        .position(|p| *p == key)
        .ok_or_else(|| invalid("period is outside this book"))?;

    let mut book = Book::new(edition, hijri);
    book.people = data
        .people
        .iter()
        .filter(|p| !p.hidden)
        .map(|p| Person {
            id: p.id.clone(),
            role: p.role.clone(),
        })
        .collect();
    for c in data.items.iter().filter(|c| c.key.starts_with("u-")) {
        let json = json!({"key": c.key, "label": {"id": c.label.clone().unwrap_or_default()}});
        if let Ok(item) = serde_json::from_value::<Item>(json) {
            book.extra_items
                .entry(c.list.clone())
                .or_default()
                .push(item);
        }
    }
    book.cells = data.cells.clone();
    book.records = data.records.clone();

    // People that any per-person block of the page can show.
    let per_person: Vec<&Block> = page
        .blocks
        .iter()
        .filter(|b| b.per_person == Some(true))
        .collect();
    let selectable: Vec<&PersonRow> = data
        .people
        .iter()
        .filter(|p| {
            !p.hidden
                && per_person
                    .iter()
                    .any(|b| allowed(b.person_roles.as_ref(), &p.role))
        })
        .collect();
    let person = request
        .person
        .and_then(|id| selectable.iter().find(|p| p.id == id))
        .or_else(|| selectable.first())
        .map(|p| p.id.clone())
        .unwrap_or_default();

    let mut view = View {
        edition,
        data,
        hijri,
        book,
        now,
        show_hidden: request.show_hidden,
    };
    let scope = Scope {
        period: key,
        person: &person,
        row: None,
    };
    let mut blocks = Vec::new();
    for block in &page.blocks {
        if let Some(out) = view.block(request.page, block, kind, scope)? {
            blocks.push(out);
        }
    }
    let previous = index.checked_sub(1).and_then(|i| all.get(i));
    Ok(json!({
        "page": page.key,
        "title": page.title,
        "kind": format!("{kind:?}").to_lowercase(),
        "period": period_json(hijri, key),
        "index": index,
        "count": all.len(),
        "previous": previous.map(ToString::to_string),
        "next": all.get(index + 1).map(ToString::to_string),
        "today": period_for(edition, hijri, kind, today).map(|p| p.to_string()),
        "people": selectable,
        "person": person,
        "print": page.print,
        "blocks": blocks,
    }))
}
