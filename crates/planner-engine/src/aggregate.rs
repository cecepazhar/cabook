//! Aggregates and computed fields (format document, section 9).

use crate::formula::{self, parse_decimal};
use crate::hijri::Hijri;
use crate::period::{Kind, PeriodKey};
use edition_format::{
    Block, BlockType, Edition, Field, FieldType, Format, Item, Op, PersonScope, Source, Window,
    expr,
};
use rust_decimal::Decimal;
use std::cell::Cell as Counter;
use std::collections::{BTreeMap, BTreeSet};

/// Guards against computed fields that reference each other.
const MAX_DEPTH: u32 = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(Decimal),
    Text(String),
    List(Vec<String>),
}

impl Value {
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        match v {
            serde_json::Value::Number(n) => parse_decimal(&n.to_string()).map(Self::Number),
            serde_json::Value::String(s) if !s.is_empty() => Some(Self::Text(s.clone())),
            serde_json::Value::Array(a) if !a.is_empty() => Some(Self::List(
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect(),
            )),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<Decimal> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    fn equals(&self, eq: &str) -> bool {
        match self {
            Self::Number(n) => parse_decimal(eq) == Some(*n),
            Self::Text(t) => t == eq,
            Self::List(l) => l.iter().any(|x| x == eq),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cell {
    pub block: String,
    pub period: PeriodKey,
    pub person: String,
    pub item: String,
    pub field: String,
    pub value: Value,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub block: String,
    pub period: PeriodKey,
    pub person: String,
    pub values: BTreeMap<String, Value>,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct Person {
    pub id: String,
    pub role: String,
}

/// Where a source is evaluated from.
#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    pub period: PeriodKey,
    /// Selected person, or the person of the row in a `each` tile.
    pub person: &'a str,
    /// Item key of the current row, or the record id.
    pub row: Option<&'a str>,
}

/// One user's copy of an edition with the data needed for the evaluation.
pub struct Book<'a> {
    pub edition: &'a Edition,
    /// Items the user added to lists, by list key.
    pub extra_items: BTreeMap<String, Vec<Item>>,
    pub people: Vec<Person>,
    pub cells: Vec<Cell>,
    pub records: Vec<Record>,
    pub hijri: &'a Hijri,
    pub depth: Counter<u32>,
}

/// Whose row it is: the person it was written under, else the one chosen in its person column.
fn owner<'r>(record: &'r Record, column: Option<&str>) -> &'r str {
    if !record.person.is_empty() {
        return &record.person;
    }
    match column.and_then(|c| record.values.get(c)) {
        Some(Value::Text(person)) => person,
        _ => "",
    }
}

/// One value that a source found.
struct Found<'b> {
    period: PeriodKey,
    updated_at: i64,
    item: &'b str,
    value: Value,
}

pub fn window_kind(w: Window) -> Option<Kind> {
    Some(match w {
        Window::Month => Kind::Month,
        Window::Quarter => Kind::Quarter,
        Window::Year => Kind::Year,
        Window::Season => Kind::Season,
        Window::Book => Kind::Book,
        Window::Period => return None,
    })
}

impl<'a> Book<'a> {
    pub fn new(edition: &'a Edition, hijri: &'a Hijri) -> Self {
        Self {
            edition,
            extra_items: BTreeMap::new(),
            people: Vec::new(),
            cells: Vec::new(),
            records: Vec::new(),
            hijri,
            depth: Counter::new(0),
        }
    }

    pub fn block(&self, reference: &str) -> Option<(&'a Block, Kind)> {
        let edition: &'a Edition = self.edition;
        let (page, id) = reference.split_once('.')?;
        let page = edition.pages.get(page)?;
        let kind = match page.period {
            edition_format::Period::Book => Kind::Book,
            edition_format::Period::Season => Kind::Season,
            edition_format::Period::Year => Kind::Year,
            edition_format::Period::Quarter => Kind::Quarter,
            edition_format::Period::Month => Kind::Month,
            edition_format::Period::Week => Kind::Week,
            edition_format::Period::Day => Kind::Day,
        };
        page.blocks.iter().find(|b| b.id == id).map(|b| (b, kind))
    }

    pub fn field(&self, reference: &str, key: &str) -> Option<&'a Field> {
        let (block, _) = self.block(reference)?;
        let axes = [&block.rows, &block.cols]
            .into_iter()
            .flatten()
            .flat_map(|a| a.fields.iter().flatten());
        block
            .fields
            .iter()
            .flatten()
            .chain(block.columns.iter().flatten())
            .chain(block.inputs.iter().flatten())
            .chain(axes)
            .chain(block.cell.iter())
            .find(|f| f.key == key)
    }

    /// The item definition behind a grid row or column of a block.
    fn item(&self, block: &str, key: &str) -> Option<&Item> {
        let (b, _) = self.block(block)?;
        [&b.rows, &b.cols]
            .into_iter()
            .flatten()
            .filter_map(|a| a.list.as_deref())
            .flat_map(|list| {
                let pack = self
                    .edition
                    .lists
                    .lists
                    .get(list)
                    .map(|l| l.items.as_slice())
                    .unwrap_or_default();
                pack.iter()
                    .chain(self.extra_items.get(list).into_iter().flatten())
            })
            .find(|i| i.key == key)
    }

    /// Whether a stored check value counts as done.
    fn counts(&self, block: &str, item: &str, value: &Value) -> bool {
        match self.item(block, item).and_then(|i| i.states.as_ref()) {
            Some(states) => states.iter().any(|s| s.counts && value.equals(&s.key)),
            None => value.equals("done"),
        }
    }

    pub fn cell(
        &self,
        block: &str,
        period: PeriodKey,
        person: &str,
        item: &str,
        field: &str,
    ) -> Option<&Cell> {
        self.cells.iter().find(|c| {
            c.block == block
                && c.period == period
                && c.person == person
                && c.item == item
                && c.field == field
        })
    }

    /// What sums and filters see: a column whose `show_if` does not hold counts as empty. The
    /// stored value stays, so nothing the person typed is lost.
    fn counted(&self, record: &Record, field: &str) -> Option<Value> {
        if let Some(condition) = self
            .field(&record.block, field)
            .and_then(|f| f.show_if.as_ref())
            && !self
                .record_value(record, &condition.field)
                .is_some_and(|v| v.equals(&condition.eq))
        {
            return None;
        }
        self.record_value(record, field)
    }

    /// A column of a table row: stored, or computed from the same row.
    pub fn record_value(&self, record: &Record, field: &str) -> Option<Value> {
        let def = self.field(&record.block, field);
        match def.and_then(|f| f.computed.as_ref().map(|c| (f, c))) {
            Some((f, source)) => {
                let scope = Scope {
                    period: record.period,
                    person: &record.person,
                    row: Some(&record.id),
                };
                self.computed(f, source, &record.block, scope)
            }
            None => record.values.get(field).cloned().or_else(|| {
                def.and_then(|f| f.default.as_ref())
                    .and_then(Value::from_json)
            }),
        }
    }

    fn computed(&self, field: &Field, source: &Source, block: &str, scope: Scope) -> Option<Value> {
        let value = self.source(source, block, scope)?;
        Some(match value {
            Value::Number(n) if field.kind == FieldType::Money => {
                Value::Number(formula::finish(Some(n), Format::Money)?)
            }
            other => other,
        })
    }

    /// The value of `field` in the row the scope points at.
    fn row_value(&self, block: &str, field: &str, scope: Scope) -> Option<Value> {
        let row = scope.row?;
        let (b, _) = self.block(block)?;
        if b.kind == BlockType::Table {
            return self
                .records
                .iter()
                .find(|r| r.block == block && r.id == row)
                .and_then(|r| self.record_value(r, field));
        }
        let def = self.field(block, field)?;
        if let Some(source) = &def.computed {
            return self.computed(def, source, block, scope);
        }
        let person = if b.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        self.cell(block, scope.period, person, row, field)
            .map(|c| c.value.clone())
    }

    /// Evaluates a source. `home` is the block that owns the source. `None` means "no data".
    pub fn source(&self, s: &Source, home: &str, scope: Scope) -> Option<Value> {
        if self.depth.get() >= MAX_DEPTH {
            return None;
        }
        self.depth.set(self.depth.get() + 1);
        let out = self.evaluate(s, home, scope);
        self.depth.set(self.depth.get() - 1);
        out
    }

    fn evaluate(&self, s: &Source, home: &str, scope: Scope) -> Option<Value> {
        match s.op {
            Op::Row => return self.row_value(home, s.field.as_deref()?, scope),
            Op::Expr => {
                let (parsed, _) = expr::parse(s.expr.as_deref()?).ok()?;
                let mut vars = BTreeMap::new();
                for (name, v) in s.vars.as_ref()? {
                    // An empty input counts as 0; a failed calculation stays null.
                    match self.source(v, home, scope) {
                        Some(value) => {
                            vars.insert(name.clone(), value.number());
                        }
                        None if v.op == Op::Calc || v.op == Op::Expr => {
                            vars.insert(name.clone(), None);
                        }
                        None => {}
                    }
                }
                return formula::eval(&parsed, &vars).map(|d| Value::Number(d.normalize()));
            }
            Op::Calc => return self.calculator(s.block.as_deref()?, s.output.as_deref()?, scope),
            _ => {}
        }
        let target = s.block.as_deref()?;
        let (block, _) = self.block(target)?;
        if s.op == Op::CountRows {
            let count = self.matching_records(s, target, scope).count();
            return Some(Value::Number(Decimal::from(count)));
        }
        let field = s.field.as_deref().unwrap_or("v");
        let check = self
            .field(target, field)
            .is_some_and(|f| f.kind == FieldType::Check);
        let found: Vec<Found> = if block.kind == BlockType::Table {
            self.matching_records(s, target, scope)
                .filter_map(|r| {
                    let value = self.counted(r, field)?;
                    Some(Found {
                        period: r.period,
                        updated_at: r.updated_at,
                        item: "",
                        value,
                    })
                })
                .collect()
        } else if let Some((def, computed)) = self
            .field(target, field)
            .and_then(|f| f.computed.as_ref().map(|c| (f, c)))
        {
            // A computed grid column: one value per row that has data.
            let rows: BTreeSet<&str> = self
                .cells
                .iter()
                .filter(|c| c.block == target)
                .map(|c| c.item.as_str())
                .collect();
            rows.into_iter()
                .filter_map(|item| {
                    let scope = Scope {
                        row: Some(item),
                        ..scope
                    };
                    let value = self.computed(def, computed, target, scope)?;
                    Some(Found {
                        period: scope.period,
                        updated_at: 0,
                        item,
                        value,
                    })
                })
                .collect()
        } else {
            self.matching_cells(s, target, field, scope)
                .map(|c| Found {
                    period: c.period,
                    updated_at: c.updated_at,
                    item: &c.item,
                    value: c.value.clone(),
                })
                .collect()
        };
        let counted = || {
            found
                .iter()
                .filter(|f| !check || self.counts(target, f.item, &f.value))
        };
        let numbers = || found.iter().filter_map(|f| f.value.number());
        let number = |d: Decimal| Some(Value::Number(d.normalize()));
        match s.op {
            Op::Sum => number(numbers().try_fold(Decimal::ZERO, |a, b| a.checked_add(b))?),
            Op::Avg => {
                let n = numbers().count();
                let total = numbers().try_fold(Decimal::ZERO, |a, b| a.checked_add(b))?;
                number(total.checked_div(Decimal::from(n))?)
            }
            Op::Min => number(numbers().min()?),
            Op::Max => number(numbers().max()?),
            Op::Count => number(Decimal::from(counted().count())),
            Op::Points => number(Decimal::from(
                counted()
                    .map(|f| {
                        u64::from(
                            self.item(target, f.item)
                                .and_then(|i| i.points)
                                .unwrap_or(1),
                        )
                    })
                    .sum::<u64>(),
            )),
            Op::Streak => {
                let days: BTreeSet<_> = counted()
                    .filter_map(|f| f.period.span(self.hijri).map(|s| s.0))
                    .collect();
                let (mut best, mut run, mut last) = (0u64, 0u64, None);
                for day in days {
                    run = if last.and_then(|l: chrono::NaiveDate| l.succ_opt()) == Some(day) {
                        run + 1
                    } else {
                        1
                    };
                    best = best.max(run);
                    last = Some(day);
                }
                number(Decimal::from(best))
            }
            Op::Last => found
                .iter()
                .max_by_key(|f| (f.period.span(self.hijri).map(|s| s.0), f.updated_at))
                .map(|f| f.value.clone()),
            Op::CountRows | Op::Expr | Op::Row | Op::Calc => None,
        }
    }

    /// The window of a source, seen from the current period.
    fn window(&self, s: &Source, scope: Scope) -> Option<PeriodKey> {
        match s.window.and_then(window_kind) {
            Some(kind) => scope.period.widen(kind),
            None => Some(scope.period),
        }
    }

    fn person_matches(&self, s: &Source, person: &str, scope: Scope) -> bool {
        match s.person {
            Some(PersonScope::Each | PersonScope::Current) => person == scope.person,
            _ => true,
        }
    }

    fn wanted<'s>(&self, s: &'s Source, scope: Scope<'s>) -> Option<Option<&'s str>> {
        match s.item.as_deref() {
            None | Some("*") => Some(None),
            Some("$row") => scope.row.map(Some),
            Some(item) => Some(Some(item)),
        }
    }

    /// Compares every `where` condition with the value the row has for that field.
    fn conditions(
        &self,
        s: &Source,
        scope: Scope,
        value_of: impl Fn(&str) -> Option<Value>,
    ) -> bool {
        s.filter.iter().flatten().all(|c| {
            let eq = match c.eq.as_str() {
                Some("$row" | "$row.$id") => match scope.row {
                    Some(row) => row.to_string(),
                    None => return false,
                },
                Some(text) => text.to_string(),
                None => c.eq.to_string(),
            };
            value_of(&c.field).is_some_and(|v| v.equals(&eq))
        })
    }

    /// The column that names a person in a table block, such as "Name" in a list of days owed.
    fn person_column(&self, reference: &str) -> Option<&str> {
        let (page, id) = reference.split_once('.')?;
        let block = self
            .edition
            .pages
            .get(page)?
            .blocks
            .iter()
            .find(|b| b.id == id)?;
        let columns = block.columns.as_ref()?;
        columns
            .iter()
            .find(|c| c.kind == FieldType::Person)
            .map(|c| c.key.as_str())
    }

    fn matching_records<'s>(
        &'s self,
        s: &'s Source,
        target: &'s str,
        scope: Scope<'s>,
    ) -> impl Iterator<Item = &'s Record> {
        let window = self.window(s, scope);
        let column = self.person_column(target);
        self.records.iter().filter(move |r| {
            r.block == target
                && window.is_some_and(|w| w.contains(&r.period))
                && self.person_matches(s, owner(r, column), scope)
                && self.conditions(s, scope, |f| self.counted(r, f))
        })
    }

    fn matching_cells<'s>(
        &'s self,
        s: &'s Source,
        target: &'s str,
        field: &'s str,
        scope: Scope<'s>,
    ) -> impl Iterator<Item = &'s Cell> {
        let window = self.window(s, scope);
        let item = self.wanted(s, scope);
        self.cells.iter().filter(move |c| {
            c.block == target
                && c.field == field
                && window.is_some_and(|w| w.contains(&c.period))
                && self.person_matches(s, &c.person, scope)
                && item.is_some_and(|i| i.is_none_or(|i| i == c.item))
                && self.conditions(s, scope, |f| {
                    self.cell(target, c.period, &c.person, &c.item, f)
                        .map(|x| x.value.clone())
                })
        })
    }

    /// One output of a calculator block, from its inputs in the matching period.
    pub fn calculator(&self, reference: &str, output: &str, scope: Scope) -> Option<Value> {
        let (block, kind) = self.block(reference)?;
        let out = block.outputs.iter().flatten().find(|o| o.key == output)?;
        let period = scope.period.widen(kind).unwrap_or(scope.period);
        let person = if block.per_person == Some(true) {
            scope.person
        } else {
            ""
        };
        let scope = Scope {
            period,
            person: scope.person,
            row: None,
        };
        let mut vars = BTreeMap::new();
        for input in block.inputs.iter().flatten() {
            let value = if let Some(source) = &input.computed {
                self.computed(input, source, reference, scope)
            } else {
                self.cell(reference, period, person, "", &input.key)
                    .map(|c| c.value.clone())
                    .or_else(|| {
                        input
                            .default_from
                            .map(|_| Value::Number(Decimal::from(self.people.len())))
                    })
                    .or_else(|| input.default.as_ref().and_then(Value::from_json))
            };
            if let Some(n) = value.and_then(|v| v.number()) {
                vars.insert(input.key.clone(), Some(n));
            }
        }
        let (parsed, _) = expr::parse(&out.formula).ok()?;
        formula::finish(formula::eval(&parsed, &vars), out.format).map(Value::Number)
    }
}
