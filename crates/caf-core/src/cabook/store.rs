//! Books, people, entries, records, user additions and Hijri corrections.
//! Every write stores the row and its change-log line in one transaction.

use super::{Actor, LicenseGate, db_err, invalid};
use crate::error::{AuthError, CafError};
use crate::sync;
use chrono::NaiveDate;
use edition_format::{Available, AxisFrom, Block, BlockType, Edition, Field, FieldType, Item};
use planner_engine::availability::is_available;
use planner_engine::formula::parse_decimal;
use planner_engine::{Hijri, Kind, PeriodKey};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value as Json;

pub struct Ctx<'a> {
    pub edition: &'a Edition,
    pub hijri: &'a Hijri,
    pub actor: &'a Actor,
    pub license: &'a dyn LicenseGate,
}

impl Ctx<'_> {
    fn licensed(&self) -> Result<(), CafError> {
        if self.license.may_write(&self.edition.manifest.sku) {
            Ok(())
        } else {
            Err(CafError::Auth(AuthError::Generic(
                "edition is read only without a licence".into(),
            )))
        }
    }

    /// The licence gate, then the book itself: it must exist and belong to this edition.
    fn writable(&self, conn: &Connection, book: &str) -> Result<(), CafError> {
        self.licensed()?;
        let key: Option<String> = conn
            .query_row(
                "SELECT edition_key FROM books WHERE id = ?1 AND deleted_at IS NULL",
                [book],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match key {
            Some(k) if k == self.edition.manifest.key => Ok(()),
            _ => Err(invalid("book not found")),
        }
    }
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// A user key: `u-` plus 26 Crockford base32 characters, the ULID layout.
fn user_key() -> String {
    const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let n = uuid::Uuid::now_v7().as_u128();
    let chars = (0..26).rev().map(|i| {
        let index = usize::try_from((n >> (i * 5)) & 31).unwrap_or(0);
        char::from(*ALPHABET.get(index).unwrap_or(&b'0'))
    });
    format!("u-{}", chars.collect::<String>())
}

fn in_tx<T>(
    conn: &mut Connection,
    f: impl FnOnce(&Transaction) -> Result<T, CafError>,
) -> Result<T, CafError> {
    let tx = conn.transaction().map_err(db_err)?;
    let out = f(&tx)?;
    tx.commit().map_err(db_err)?;
    Ok(out)
}

fn log_insert(tx: &Transaction, a: &Actor, table: &str, id: &str) -> Result<(), CafError> {
    sync::insert(tx, table, id, &a.profile_id, &a.device_id).map(|_| ())
}

fn soft_delete_row(
    tx: &Transaction,
    a: &Actor,
    table: &'static str,
    id: &str,
) -> Result<(), CafError> {
    let sql = format!(
        "UPDATE {table} SET deleted_at = ?1, updated_at = ?1, rev = rev + 1 WHERE id = ?2 RETURNING rev"
    );
    let rev: i64 = tx
        .query_row(&sql, params![a.now_ms, id], |r| r.get(0))
        .map_err(db_err)?;
    sync::soft_delete(tx, table, id, rev, &a.profile_id, &a.device_id).map(|_| ())
}

fn log_update(
    tx: &Transaction,
    a: &Actor,
    table: &str,
    id: &str,
    rev: i64,
) -> Result<(), CafError> {
    sync::update(tx, table, id, rev, &a.profile_id, &a.device_id).map(|_| ())
}

// ---------------------------------------------------------------- books and people

pub fn create_book(conn: &mut Connection, ctx: &Ctx, title: &str) -> Result<String, CafError> {
    ctx.licensed()?;
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(invalid("title must have 1 to 120 characters"));
    }
    let id = new_id();
    let (a, m) = (ctx.actor, &ctx.edition.manifest);
    in_tx(conn, |tx| {
        tx.execute(
            "INSERT INTO books (id, edition_key, edition_version, title, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, 'shared')",
            params![id, m.key, m.version, title, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "books", &id)
    })?;
    Ok(id)
}

pub fn rename_book(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    title: &str,
) -> Result<(), CafError> {
    ctx.writable(conn, book)?;
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(invalid("title must have 1 to 120 characters"));
    }
    let a = ctx.actor;
    in_tx(conn, |tx| {
        let rev: i64 = tx
            .query_row(
                "UPDATE books SET title = ?1, updated_at = ?2, rev = rev + 1 WHERE id = ?3 RETURNING rev",
                params![title, a.now_ms, book],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        log_update(tx, a, "books", book, rev)
    })
}

/// Soft delete: the rows of the book stay in the database and in backups.
pub fn delete_book(conn: &mut Connection, ctx: &Ctx, book: &str) -> Result<(), CafError> {
    ctx.writable(conn, book)?;
    in_tx(conn, |tx| soft_delete_row(tx, ctx.actor, "books", book))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PersonRow {
    pub id: String,
    pub name: String,
    pub role: String,
    pub hidden: bool,
}

pub fn people(conn: &Connection, book: &str) -> Result<Vec<PersonRow>, CafError> {
    let mut stmt = conn
        .prepare("SELECT id, name, role, hidden FROM people WHERE book_id = ?1 AND deleted_at IS NULL ORDER BY sort, created_at, id")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([book], |r| {
            Ok(PersonRow {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                hidden: r.get(3)?,
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

fn person_input<'n>(ctx: &Ctx, name: &'n str, role: &str) -> Result<&'n str, CafError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(invalid("name must have 1 to 80 characters"));
    }
    if !ctx
        .edition
        .manifest
        .people
        .roles
        .iter()
        .any(|r| r.key == role)
    {
        return Err(invalid("unknown role"));
    }
    Ok(name)
}

pub fn add_person(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    name: &str,
    role: &str,
) -> Result<String, CafError> {
    ctx.writable(conn, book)?;
    let name = person_input(ctx, name, role)?;
    let (id, a) = (new_id(), ctx.actor);
    in_tx(conn, |tx| {
        tx.execute(
            "INSERT INTO people (id, book_id, name, role, sort, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(sort), 0) + 1 FROM people WHERE book_id = ?2), ?5, ?5, ?6, ?7, 'shared')",
            params![id, book, name, role, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "people", &id)
    })?;
    Ok(id)
}

/// Renames, changes the role, hides or shows. Data of a hidden person is kept.
pub fn update_person(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    id: &str,
    name: &str,
    role: &str,
    hidden: bool,
) -> Result<(), CafError> {
    ctx.writable(conn, book)?;
    let name = person_input(ctx, name, role)?;
    let a = ctx.actor;
    in_tx(conn, |tx| {
        let rev: Option<i64> = tx
            .query_row(
                "UPDATE people SET name = ?1, role = ?2, hidden = ?3, updated_at = ?4, rev = rev + 1
                 WHERE id = ?5 AND book_id = ?6 AND deleted_at IS NULL RETURNING rev",
                params![name, role, hidden, a.now_ms, id, book],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        log_update(
            tx,
            a,
            "people",
            id,
            rev.ok_or_else(|| invalid("person not found"))?,
        )
    })
}

// ---------------------------------------------------------------- user additions

#[derive(Debug, Clone)]
pub struct CustomItem {
    pub list: String,
    pub key: String,
    pub label: Option<String>,
    pub points: Option<u32>,
    pub sort: Option<i64>,
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct CustomField {
    pub block: String,
    pub key: String,
    pub label: String,
    pub kind: FieldType,
    pub hidden: bool,
}

pub fn custom_items(conn: &Connection, book: &str) -> Result<Vec<CustomItem>, CafError> {
    let mut stmt = conn
        .prepare("SELECT list_key, item_key, label, points, sort, hidden FROM custom_items WHERE book_id = ?1 AND deleted_at IS NULL ORDER BY created_at, item_key")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([book], |r| {
            Ok(CustomItem {
                list: r.get(0)?,
                key: r.get(1)?,
                label: r.get(2)?,
                points: r.get(3)?,
                sort: r.get(4)?,
                hidden: r.get(5)?,
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

pub fn custom_fields(conn: &Connection, book: &str) -> Result<Vec<CustomField>, CafError> {
    let mut stmt = conn
        .prepare("SELECT block_ref, field_key, label, type, hidden FROM custom_fields WHERE book_id = ?1 AND deleted_at IS NULL ORDER BY sort, created_at")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([book], |r| {
            let kind: String = r.get(3)?;
            let kind = match kind.as_str() {
                "check" => FieldType::Check,
                "number" => FieldType::Number,
                _ => FieldType::Text,
            };
            Ok(CustomField {
                block: r.get(0)?,
                key: r.get(1)?,
                label: r.get(2)?,
                kind,
                hidden: r.get(4)?,
            })
        })
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

fn label_input(label: &str) -> Result<&str, CafError> {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 80 {
        return Err(invalid("label must have 1 to 80 characters"));
    }
    Ok(label)
}

pub fn add_item(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    list: &str,
    label: &str,
) -> Result<String, CafError> {
    ctx.writable(conn, book)?;
    let label = label_input(label)?;
    if !ctx
        .edition
        .lists
        .lists
        .get(list)
        .is_some_and(|l| l.extensible)
    {
        return Err(invalid("this list cannot be extended"));
    }
    let (id, key, a) = (new_id(), user_key(), ctx.actor);
    in_tx(conn, |tx| {
        tx.execute(
            "INSERT INTO custom_items (id, book_id, list_key, item_key, label, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, 'shared')",
            params![id, book, list, key, label, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "custom_items", &id)
    })?;
    Ok(key)
}

pub struct ItemChange<'a> {
    pub label: Option<&'a str>,
    pub sort: Option<i64>,
    pub hidden: bool,
}

/// Renames, reorders or hides an item, whether it came from the pack or from the user.
pub fn change_item(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    list: &str,
    key: &str,
    change: &ItemChange,
) -> Result<(), CafError> {
    let ItemChange {
        label,
        sort,
        hidden,
    } = *change;
    ctx.writable(conn, book)?;
    let label = label.map(label_input).transpose()?;
    let in_pack = ctx
        .edition
        .lists
        .lists
        .get(list)
        .is_some_and(|l| l.items.iter().any(|i| i.key == key));
    let a = ctx.actor;
    in_tx(conn, |tx| {
        let found: Option<(String, i64)> = tx
            .query_row(
                "UPDATE custom_items SET label = ?1, sort = ?2, hidden = ?3, updated_at = ?4, rev = rev + 1
                 WHERE book_id = ?5 AND list_key = ?6 AND item_key = ?7 AND deleted_at IS NULL RETURNING id, rev",
                params![label, sort, hidden, a.now_ms, book, list, key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((id, rev)) = found {
            return log_update(tx, a, "custom_items", &id, rev);
        }
        if !in_pack {
            return Err(invalid("item not found"));
        }
        let id = new_id();
        tx.execute(
            "INSERT INTO custom_items (id, book_id, list_key, item_key, label, sort, hidden, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10, 'shared')",
            params![id, book, list, key, label, sort, hidden, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "custom_items", &id)
    })
}

/// New field in a `fields` block, or new column in a table or a grid with a fields axis.
pub fn add_field(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    block: &str,
    label: &str,
    kind: FieldType,
) -> Result<String, CafError> {
    ctx.writable(conn, book)?;
    let label = label_input(label)?;
    let b = find_block(ctx.edition, block)?.0;
    let grid_fields = [&b.rows, &b.cols]
        .into_iter()
        .flatten()
        .any(|a| a.from == AxisFrom::Fields);
    if !(matches!(b.kind, BlockType::Fields | BlockType::Table) || grid_fields)
        || b.view_of.is_some()
    {
        return Err(invalid("this block cannot take new fields"));
    }
    let kind = match kind {
        FieldType::Check => "check",
        FieldType::Number => "number",
        FieldType::Text => "text",
        _ => return Err(invalid("a new field is a check, a number or a text")),
    };
    let (id, key, a) = (new_id(), user_key(), ctx.actor);
    in_tx(conn, |tx| {
        tx.execute(
            "INSERT INTO custom_fields (id, book_id, block_ref, field_key, label, type, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, 'shared')",
            params![id, book, block, key, label, kind, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "custom_fields", &id)
    })?;
    Ok(key)
}

// ---------------------------------------------------------------- addresses and values

pub fn find_block<'e>(
    edition: &'e Edition,
    reference: &str,
) -> Result<(&'e Block, Kind), CafError> {
    let (page, id) = reference
        .split_once('.')
        .ok_or_else(|| invalid("unknown block"))?;
    let page = edition
        .pages
        .get(page)
        .ok_or_else(|| invalid("unknown page"))?;
    let block = page
        .blocks
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| invalid("unknown block"))?;
    Ok((block, kind_of(page.period)))
}

pub fn kind_of(p: edition_format::Period) -> Kind {
    use edition_format::Period as P;
    match p {
        P::Book => Kind::Book,
        P::Season => Kind::Season,
        P::Year => Kind::Year,
        P::Quarter => Kind::Quarter,
        P::Month => Kind::Month,
        P::Week => Kind::Week,
        P::Day => Kind::Day,
    }
}

/// The period must have the right calendar and lie inside the ten years of the book.
fn check_period(ctx: &Ctx, period: PeriodKey, kind: Kind) -> Result<(), CafError> {
    if period.kind() != kind {
        return Err(invalid("period does not fit this block"));
    }
    if kind == Kind::Book {
        return Ok(());
    }
    let cal = &ctx.edition.manifest.calendar;
    let hijri = cal.system == edition_format::System::Hijri;
    let key_is_hijri = matches!(period, PeriodKey::Season(..) | PeriodKey::HijriDay(..));
    if hijri != key_is_hijri {
        return Err(invalid("period uses the wrong calendar"));
    }
    let year = match period {
        PeriodKey::Season(y, m) | PeriodKey::HijriDay(y, m, _) => {
            if cal.season_month.map(u32::from) != Some(m) {
                return Err(invalid("month is outside this book"));
            }
            y
        }
        PeriodKey::Year(y) | PeriodKey::Quarter(y, _) | PeriodKey::Month(y, _) => y,
        PeriodKey::Week(y, _) => {
            // A week that touches the range is shown.
            let (first, last) = period
                .span(ctx.hijri)
                .ok_or_else(|| invalid("unknown week"))?;
            let touches = chrono::Datelike::year(&last) >= cal.from
                && chrono::Datelike::year(&first) <= cal.to;
            return if touches {
                Ok(())
            } else {
                Err(invalid(format!("week {y} is outside this book")))
            };
        }
        PeriodKey::Day(d) => chrono::Datelike::year(&d),
        PeriodKey::Book => return Ok(()),
    };
    if !(cal.from..=cal.to).contains(&year) {
        return Err(invalid("period is outside this book"));
    }
    // Day 30 of a 29-day month is hidden. Its data is kept, new data is refused.
    if matches!(period, PeriodKey::HijriDay(..)) && period.span(ctx.hijri).is_none() {
        return Err(invalid("this day does not exist"));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Address {
    pub block: String,
    pub period: PeriodKey,
    pub person: String,
    pub item: String,
    pub field: String,
}

struct Target<'e> {
    field: Field,
    item: Option<&'e Item>,
}

fn role_of(conn: &Connection, book: &str, person: &str) -> Result<String, CafError> {
    conn.query_row(
        "SELECT role FROM people WHERE id = ?1 AND book_id = ?2 AND deleted_at IS NULL",
        [person, book],
        |r| r.get(0),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| invalid("person not found"))
}

fn allowed(roles: Option<&Vec<String>>, role: &str) -> bool {
    roles.is_none_or(|r| r.is_empty() || r.iter().any(|x| x == role))
}

fn custom_field(
    conn: &Connection,
    book: &str,
    block: &str,
    key: &str,
) -> Result<Option<Field>, CafError> {
    let found = custom_fields(conn, book)?
        .into_iter()
        .find(|f| f.block == block && f.key == key);
    Ok(found.and_then(|f| {
        serde_json::from_value(serde_json::json!({
            "key": f.key, "label": {"id": f.label}, "type": f.kind.as_str()
        }))
        .ok()
    }))
}

pub fn slots(b: &Block) -> Vec<String> {
    let minutes = |s: &str| -> Option<u32> {
        let (h, m) = s.split_once(':')?;
        Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)
    };
    let (Some(start), Some(end), Some(step)) = (
        b.start.as_deref().and_then(minutes),
        b.end.as_deref().and_then(minutes),
        b.step_minutes,
    ) else {
        return Vec::new();
    };
    (start..end)
        .step_by(usize::from(step.max(1)))
        .map(|t| format!("{:02}:{:02}", t / 60, t % 60))
        .collect()
}

/// Checks a cell address against the pack and the user's additions.
fn resolve<'e>(
    conn: &Connection,
    ctx: &Ctx<'e>,
    book: &str,
    at: &Address,
) -> Result<Target<'e>, CafError> {
    let edition: &'e Edition = ctx.edition;
    let (block, kind) = find_block(edition, &at.block)?;
    if block.view_of.is_some() {
        return Err(invalid("write to the original block"));
    }
    let axes: Vec<_> = [&block.rows, &block.cols].into_iter().flatten().collect();
    let days = axes.iter().any(|a| a.from == AxisFrom::Days);
    check_period(ctx, at.period, if days { Kind::Day } else { kind })?;

    let people_axis = axes.iter().find(|a| a.from == AxisFrom::People);
    let mut role = None;
    if people_axis.is_some() || block.per_person == Some(true) {
        let r = role_of(conn, book, &at.person)?;
        if !allowed(block.person_roles.as_ref(), &r)
            || !allowed(people_axis.and_then(|a| a.roles.as_ref()), &r)
        {
            return Err(invalid("this person does not use this block"));
        }
        role = Some(r);
    } else if !at.person.is_empty() {
        return Err(invalid("this block is not per person"));
    }

    let mut item = None;
    if let Some(list) = axes.iter().find_map(|a| a.list.as_deref()) {
        item = edition
            .lists
            .lists
            .get(list)
            .and_then(|l| l.items.iter().find(|i| i.key == at.item));
        let user = at.item.starts_with("u-")
            && custom_items(conn, book)?
                .iter()
                .any(|c| c.list == list && c.key == at.item);
        if item.is_none() && !user {
            return Err(invalid("unknown item"));
        }
    } else if block.kind == BlockType::Schedule {
        if !slots(block).contains(&at.item) {
            return Err(invalid("unknown time slot"));
        }
    } else if !at.item.is_empty() {
        return Err(invalid("this block has no items"));
    }

    let fields_axis = axes.iter().find(|a| a.from == AxisFrom::Fields);
    let pack: Option<&Field> = match block.kind {
        BlockType::Fields | BlockType::Schedule => {
            block.fields.iter().flatten().find(|f| f.key == at.field)
        }
        BlockType::Calculator => block.inputs.iter().flatten().find(|f| f.key == at.field),
        BlockType::Grid => match fields_axis {
            Some(a) => a.fields.iter().flatten().find(|f| f.key == at.field),
            None => block.cell.as_ref().filter(|f| f.key == at.field),
        },
        _ => return Err(invalid("this block has no cells")),
    };
    let field = match pack {
        Some(f) => f.clone(),
        None => custom_field(conn, book, &at.block, &at.field)?
            .ok_or_else(|| invalid("unknown field"))?,
    };
    if field.computed.is_some() {
        return Err(invalid("computed fields are never stored"));
    }
    if let Some(r) = &role
        && !allowed(field.roles.as_ref(), r)
    {
        return Err(invalid("this person does not use this field"));
    }
    Ok(Target { field, item })
}

/// What goes into `value_text` and `value_num`.
struct Stored {
    text: Option<String>,
    num: Option<String>,
}

fn number_value(field: &Field, v: &Json) -> Result<String, CafError> {
    let text = match v {
        Json::Number(n) => n.to_string(),
        Json::String(s) => s.trim().to_string(),
        _ => return Err(invalid("a number is expected")),
    };
    let d = parse_decimal(&text).ok_or_else(|| invalid("a number is expected"))?;
    if field.kind == FieldType::Money && !d.fract().is_zero() {
        return Err(invalid("money is whole rupiah"));
    }
    let limit =
        |n: &Option<serde_json::Number>| n.as_ref().and_then(|n| parse_decimal(&n.to_string()));
    if limit(&field.min).is_some_and(|m| d < m) || limit(&field.max).is_some_and(|m| d > m) {
        return Err(invalid("the number is out of range"));
    }
    if field.kind == FieldType::Percent
        && !(parse_decimal("0").is_some_and(|z| d >= z)
            && parse_decimal("1").is_some_and(|o| d <= o))
    {
        return Err(invalid("a percentage is between 0 and 1"));
    }
    Ok(d.normalize().to_string())
}

/// Type and limits of one value.
fn value_of(
    conn: &Connection,
    ctx: &Ctx,
    book: &str,
    field: &Field,
    item: Option<&Item>,
    v: &Json,
) -> Result<Stored, CafError> {
    let string = || {
        v.as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("a text is expected"))
    };
    let option = |key: &str| -> Result<bool, CafError> {
        if let Some(o) = &field.options {
            return Ok(o.iter().any(|o| o.key == key));
        }
        let Some(list) = field.options_from.as_deref() else {
            return Ok(false);
        };
        let pack = ctx
            .edition
            .lists
            .lists
            .get(list)
            .is_some_and(|l| l.items.iter().any(|i| i.key == key));
        Ok(pack
            || custom_items(conn, book)?
                .iter()
                .any(|c| c.list == list && c.key == key))
    };
    let text = |s: String| {
        Ok(Stored {
            text: Some(s),
            num: None,
        })
    };
    match field.kind {
        FieldType::Number | FieldType::Money | FieldType::Percent | FieldType::Rating => {
            Ok(Stored {
                text: None,
                num: Some(number_value(field, v)?),
            })
        }
        FieldType::Check => {
            let s = string()?;
            let known = match item.and_then(|i| i.states.as_ref()) {
                Some(states) => states.iter().any(|x| x.key == s),
                None => s == "done",
            };
            if !known {
                return Err(invalid("unknown check state"));
            }
            text(s.to_string())
        }
        FieldType::Text | FieldType::Longtext => {
            let s = string()?;
            let max = if field.kind == FieldType::Text {
                500
            } else {
                20_000
            };
            if s.chars().count() > max {
                return Err(invalid("the text is too long"));
            }
            text(s.to_string())
        }
        FieldType::Date => {
            let s = string()?;
            if s.len() != 10 || s.parse::<NaiveDate>().is_err() {
                return Err(invalid("a date is expected"));
            }
            text(s.to_string())
        }
        FieldType::Time => {
            let s = string()?;
            if s.len() != 5 || chrono::NaiveTime::parse_from_str(s, "%H:%M").is_err() {
                return Err(invalid("a time is expected"));
            }
            text(s.to_string())
        }
        FieldType::Choice => {
            let s = string()?;
            if !option(s)? {
                return Err(invalid("unknown choice"));
            }
            text(s.to_string())
        }
        FieldType::Multi => {
            let list = v
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or_else(|| invalid("a list is expected"))?;
            for x in list {
                if !option(x.as_str().unwrap_or_default())? {
                    return Err(invalid("unknown choice"));
                }
            }
            text(v.to_string())
        }
        FieldType::Person => {
            let s = string()?;
            role_of(conn, book, s)?;
            text(s.to_string())
        }
        FieldType::Ref => {
            let s = string()?;
            let found: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM records WHERE id = ?1 AND book_id = ?2 AND block_ref = ?3 AND deleted_at IS NULL)",
                    params![s, book, field.target],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            if !found {
                return Err(invalid("the referenced row does not exist"));
            }
            text(s.to_string())
        }
    }
}

/// An empty string, an empty list or `null` clears the cell.
fn is_empty(v: &Json) -> bool {
    v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty)
}

/// Writes one cell. Clearing is a soft delete; filling again after that works.
pub fn set_entry(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    at: &Address,
    value: &Json,
) -> Result<(), CafError> {
    ctx.writable(conn, book)?;
    let target = resolve(conn, ctx, book, at)?;
    let stored = if is_empty(value) {
        None
    } else {
        if target.field.kind == FieldType::Check {
            let rule = target
                .item
                .and_then(|i| i.available)
                .unwrap_or(Available::Day);
            if let Some((first, _)) = at
                .period
                .span(ctx.hijri)
                .filter(|_| at.period.kind() == Kind::Day)
                && !is_available(rule, first, ctx.actor.local_now)
            {
                return Err(invalid("this day has not arrived yet"));
            }
        }
        Some(value_of(
            conn,
            ctx,
            book,
            &target.field,
            target.item,
            value,
        )?)
    };
    let a = ctx.actor;
    let period = at.period.to_string();
    in_tx(conn, |tx| {
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM entries WHERE book_id = ?1 AND block_ref = ?2 AND period_key = ?3 AND person_id = ?4
                 AND item_key = ?5 AND field_key = ?6 AND deleted_at IS NULL",
                params![book, at.block, period, at.person, at.item, at.field],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match (existing, stored) {
            (Some(id), None) => soft_delete_row(tx, a, "entries", &id),
            (None, None) => Ok(()),
            (Some(id), Some(s)) => {
                let rev: i64 = tx
                    .query_row(
                        "UPDATE entries SET value_text = ?1, value_num = ?2, updated_at = ?3, rev = rev + 1 WHERE id = ?4 RETURNING rev",
                        params![s.text, s.num, a.now_ms, id],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;
                log_update(tx, a, "entries", &id, rev)
            }
            (None, Some(s)) => {
                let id = new_id();
                tx.execute(
                    "INSERT INTO entries (id, book_id, block_ref, period_key, person_id, item_key, field_key, value_text, value_num,
                     created_at, updated_at, origin_device_id, owner_profile_id, visibility)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11, ?12, 'shared')",
                    params![id, book, at.block, period, at.person, at.item, at.field, s.text, s.num, a.now_ms, a.device_id, a.profile_id],
                )
                .map_err(db_err)?;
                log_insert(tx, a, "entries", &id)
            }
        }
    })
}

pub struct RecordInput<'a> {
    /// `None` adds a row.
    pub id: Option<&'a str>,
    pub block: &'a str,
    pub period: PeriodKey,
    pub person: &'a str,
    pub values: &'a serde_json::Map<String, Json>,
}

/// Adds a table row or replaces the values of one.
pub fn save_record(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    row: &RecordInput,
) -> Result<String, CafError> {
    let RecordInput {
        id,
        block: block_ref,
        period,
        person,
        values,
    } = *row;
    ctx.writable(conn, book)?;
    let (block, kind) = find_block(ctx.edition, block_ref)?;
    if block.kind != BlockType::Table {
        return Err(invalid("this block is not a table"));
    }
    check_period(ctx, period, kind)?;
    if block.per_person == Some(true) {
        let role = role_of(conn, book, person)?;
        if !allowed(block.person_roles.as_ref(), &role) {
            return Err(invalid("this person does not use this block"));
        }
    } else if !person.is_empty() {
        return Err(invalid("this block is not per person"));
    }
    let mut clean = serde_json::Map::new();
    for (key, value) in values {
        let field = match block.columns.iter().flatten().find(|f| &f.key == key) {
            Some(f) => f.clone(),
            None => custom_field(conn, book, block_ref, key)?
                .ok_or_else(|| invalid("unknown column"))?,
        };
        if field.computed.is_some() {
            return Err(invalid("computed columns are never stored"));
        }
        if is_empty(value) {
            continue;
        }
        let stored = value_of(conn, ctx, book, &field, None, value)?;
        // Numbers are kept as decimal text so no binary float touches them.
        let kept = match (stored.num, field.kind) {
            (Some(n), _) => Json::String(n),
            (None, FieldType::Multi) => value.clone(),
            (None, _) => Json::String(stored.text.unwrap_or_default()),
        };
        clean.insert(key.clone(), kept);
    }
    for f in block.columns.iter().flatten() {
        if f.required == Some(true) && !clean.contains_key(&f.key) {
            return Err(invalid(format!("{} is required", f.label.id)));
        }
    }
    let data = Json::Object(clean).to_string();
    let a = ctx.actor;
    let period = period.to_string();
    in_tx(conn, |tx| match id {
        Some(id) => {
            let rev: Option<i64> = tx
                .query_row(
                    "UPDATE records SET data_json = ?1, updated_at = ?2, rev = rev + 1
                     WHERE id = ?3 AND book_id = ?4 AND block_ref = ?5 AND deleted_at IS NULL RETURNING rev",
                    params![data, a.now_ms, id, book, block_ref],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            log_update(
                tx,
                a,
                "records",
                id,
                rev.ok_or_else(|| invalid("row not found"))?,
            )?;
            Ok(id.to_string())
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO records (id, book_id, block_ref, period_key, person_id, sort, data_json, created_at, updated_at,
                 origin_device_id, owner_profile_id, visibility)
                 VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(sort), 0) + 1 FROM records WHERE book_id = ?2 AND block_ref = ?3),
                 ?6, ?7, ?7, ?8, ?9, 'shared')",
                params![id, book, block_ref, period, person, data, a.now_ms, a.device_id, a.profile_id],
            )
            .map_err(db_err)?;
            log_insert(tx, a, "records", &id)?;
            Ok(id)
        }
    })
}

pub fn delete_record(
    conn: &mut Connection,
    ctx: &Ctx,
    book: &str,
    id: &str,
) -> Result<(), CafError> {
    ctx.writable(conn, book)?;
    in_tx(conn, |tx| {
        let found: bool = tx
            .query_row("SELECT EXISTS(SELECT 1 FROM records WHERE id = ?1 AND book_id = ?2 AND deleted_at IS NULL)", [id, book], |r| r.get(0))
            .map_err(db_err)?;
        if !found {
            return Err(invalid("row not found"));
        }
        soft_delete_row(tx, ctx.actor, "records", id)
    })
}

// ---------------------------------------------------------------- Hijri

/// The bundled table with this user's corrections applied.
pub fn hijri(conn: &Connection) -> Result<Hijri, CafError> {
    let mut hijri = Hijri::bundled();
    let mut stmt = conn
        .prepare("SELECT hijri_year, hijri_month, start_date FROM hijri_overrides WHERE deleted_at IS NULL ORDER BY hijri_year, hijri_month")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db_err)?;
    for row in rows {
        let (y, m, date) = row.map_err(db_err)?;
        if let Ok(date) = date.parse() {
            // A stored correction was valid when it was written.
            let _ = hijri.set_start(y, m, date);
        }
    }
    Ok(hijri)
}

/// Confirms or moves a month start by one day. Entries keep their Hijri keys.
pub fn set_month_start(
    conn: &mut Connection,
    ctx: &Ctx,
    year: i32,
    month: u32,
    start: NaiveDate,
) -> Result<(), CafError> {
    ctx.licensed()?;
    hijri(conn)?
        .set_start(year, month, start)
        .map_err(|e| invalid(e.to_string()))?;
    let a = ctx.actor;
    let date = start.to_string();
    in_tx(conn, |tx| {
        let found: Option<(String, i64)> = tx
            .query_row(
                "UPDATE hijri_overrides SET start_date = ?1, updated_at = ?2, rev = rev + 1
                 WHERE hijri_year = ?3 AND hijri_month = ?4 AND deleted_at IS NULL RETURNING id, rev",
                params![date, a.now_ms, year, month],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((id, rev)) = found {
            return log_update(tx, a, "hijri_overrides", &id, rev);
        }
        let id = new_id();
        tx.execute(
            "INSERT INTO hijri_overrides (id, hijri_year, hijri_month, start_date, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, 'shared')",
            params![id, year, month, date, a.now_ms, a.device_id, a.profile_id],
        )
        .map_err(db_err)?;
        log_insert(tx, a, "hijri_overrides", &id)
    })
}
