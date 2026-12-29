//! The requests the application can make. Reads never ask the licence gate; every variant of
//! [`Write`] goes through it, and a test calls each of them without a licence.

use super::catalog::{self, Catalog, FREE_SKU};
use super::data::{self, BookData};
use super::license::{self, Licensing};
use super::store::{self, Address, Ctx};
use super::view::{self, PageRequest};
use super::{Actor, LicenseGate, db_err, invalid};
use crate::error::CafError;
use chrono::{NaiveDate, NaiveDateTime};
use edition_format::{Edition, FieldType, Period, System};
use license_v2::Status;
use planner_engine::{Hijri, Kind, PeriodKey};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Everything a request needs besides the database.
pub struct App<'a> {
    pub catalog: &'a Catalog,
    pub licensing: &'a dyn Licensed,
    pub actor: &'a Actor,
}

/// The gate plus the status the shelf shows.
pub trait Licensed: LicenseGate {
    fn status_of(&self, sku: &str) -> Status;
}

impl Licensed for Licensing {
    fn status_of(&self, sku: &str) -> Status {
        self.status(sku)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellAddress {
    pub block: String,
    pub period: String,
    #[serde(default)]
    pub person: String,
    #[serde(default)]
    pub item: String,
    pub field: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PageQuery {
    pub page: String,
    #[serde(default)]
    pub period: Option<String>,
    #[serde(default)]
    pub date: Option<NaiveDate>,
    #[serde(default)]
    pub person: Option<String>,
    #[serde(default)]
    pub show_hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Read {
    Shelf,
    Today,
    Page {
        book: String,
        query: PageQuery,
    },
    /// A preview built from the sample data of the edition. Nothing can be written there.
    Demo {
        edition: String,
        query: PageQuery,
    },
    Months {
        year: i32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Write {
    CreateBook {
        edition: String,
        title: String,
    },
    RenameBook {
        book: String,
        title: String,
    },
    DeleteBook {
        book: String,
    },
    AddPerson {
        book: String,
        name: String,
        role: String,
    },
    UpdatePerson {
        book: String,
        id: String,
        name: String,
        role: String,
        hidden: bool,
    },
    SetEntry {
        book: String,
        at: CellAddress,
        value: Value,
    },
    SaveRecord {
        book: String,
        block: String,
        period: String,
        #[serde(default)]
        person: String,
        #[serde(default)]
        id: Option<String>,
        values: serde_json::Map<String, Value>,
    },
    DeleteRecord {
        book: String,
        id: String,
    },
    AddItem {
        book: String,
        list: String,
        label: String,
    },
    ChangeItem {
        book: String,
        list: String,
        key: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        sort: Option<i64>,
        hidden: bool,
    },
    AddField {
        book: String,
        block: String,
        label: String,
        kind: FieldType,
    },
    SetMonthStart {
        edition: String,
        year: i32,
        month: u32,
        start: NaiveDate,
    },
}

fn period(text: &str) -> Result<PeriodKey, CafError> {
    PeriodKey::parse(text).ok_or_else(|| invalid("unknown period"))
}

pub fn write(conn: &mut Connection, app: &App, request: &Write) -> Result<Value, CafError> {
    let hijri = store::hijri(conn)?;
    let edition_of = |conn: &Connection, book: &str| -> Result<std::sync::Arc<Edition>, CafError> {
        let head = data::book(conn, book)?;
        app.catalog.get(&head.edition_key).cloned()
    };
    let edition = match request {
        Write::CreateBook { edition, .. } | Write::SetMonthStart { edition, .. } => {
            app.catalog.get(edition)?.clone()
        }
        Write::RenameBook { book, .. }
        | Write::DeleteBook { book }
        | Write::AddPerson { book, .. }
        | Write::UpdatePerson { book, .. }
        | Write::SetEntry { book, .. }
        | Write::SaveRecord { book, .. }
        | Write::DeleteRecord { book, .. }
        | Write::AddItem { book, .. }
        | Write::ChangeItem { book, .. }
        | Write::AddField { book, .. } => edition_of(conn, book)?,
    };
    let ctx = Ctx {
        edition: &edition,
        hijri: &hijri,
        actor: app.actor,
        license: app.licensing,
    };
    let done = json!({"ok": true});
    Ok(match request {
        Write::CreateBook { title, .. } => json!({"id": store::create_book(conn, &ctx, title)?}),
        Write::RenameBook { book, title } => {
            store::rename_book(conn, &ctx, book, title)?;
            done
        }
        Write::DeleteBook { book } => {
            store::delete_book(conn, &ctx, book)?;
            done
        }
        Write::AddPerson { book, name, role } => {
            json!({"id": store::add_person(conn, &ctx, book, name, role)?})
        }
        Write::UpdatePerson {
            book,
            id,
            name,
            role,
            hidden,
        } => {
            store::update_person(conn, &ctx, book, id, name, role, *hidden)?;
            done
        }
        Write::SetEntry { book, at, value } => {
            let at = Address {
                block: at.block.clone(),
                period: period(&at.period)?,
                person: at.person.clone(),
                item: at.item.clone(),
                field: at.field.clone(),
            };
            store::set_entry(conn, &ctx, book, &at, value)?;
            done
        }
        Write::SaveRecord {
            book,
            block,
            period: p,
            person,
            id,
            values,
        } => {
            let row = store::RecordInput {
                id: id.as_deref(),
                block,
                period: period(p)?,
                person,
                values,
            };
            json!({"id": store::save_record(conn, &ctx, book, &row)?})
        }
        Write::DeleteRecord { book, id } => {
            store::delete_record(conn, &ctx, book, id)?;
            done
        }
        Write::AddItem { book, list, label } => {
            json!({"key": store::add_item(conn, &ctx, book, list, label)?})
        }
        Write::ChangeItem {
            book,
            list,
            key,
            label,
            sort,
            hidden,
        } => {
            let change = store::ItemChange {
                label: label.as_deref(),
                sort: *sort,
                hidden: *hidden,
            };
            store::change_item(conn, &ctx, book, list, key, &change)?;
            done
        }
        Write::AddField {
            book,
            block,
            label,
            kind,
        } => json!({"key": store::add_field(conn, &ctx, book, block, label, *kind)?}),
        Write::SetMonthStart {
            year, month, start, ..
        } => {
            store::set_month_start(conn, &ctx, *year, *month, *start)?;
            done
        }
    })
}

fn status_word(status: Status) -> &'static str {
    match status {
        Status::Licensed => "licensed",
        Status::Expired => "expired",
        Status::NeedsOnline => "needs_online",
        Status::NotLicensed => "not_licensed",
    }
}

fn outline(edition: &Edition, status: Status, books: Vec<Value>) -> Value {
    let m = &edition.manifest;
    let sections: Vec<Value> = m
        .sections
        .iter()
        .map(|s| {
            let pages: Vec<Value> = s
                .pages
                .iter()
                .filter_map(|key| edition.pages.get(key))
                .map(|p| json!({"key": p.key, "title": p.title, "period": p.period.as_str(), "print": p.print}))
                .collect();
            json!({"key": s.key, "title": s.title, "pages": pages})
        })
        .collect();
    json!({
        "key": m.key,
        "version": m.version,
        "sku": m.sku,
        "title": m.title,
        "subtitle": m.subtitle,
        "accent": m.accent,
        "hijri": m.calendar.system == System::Hijri,
        "roles": m.people.roles,
        "status": status_word(status),
        "free": m.sku == FREE_SKU,
        "sections": sections,
        "books": books,
    })
}

fn shelf(conn: &Connection, app: &App) -> Result<Value, CafError> {
    let books = data::books(conn)?;
    let editions: Vec<Value> = app
        .catalog
        .iter()
        .map(|e| {
            let mine = books
                .iter()
                .filter(|b| b.edition_key == e.manifest.key)
                .map(|b| json!({"id": b.id, "title": b.title}))
                .collect();
            outline(e, app.licensing.status_of(&e.manifest.sku), mine)
        })
        .collect();
    let missing: Vec<Value> = books
        .iter()
        .filter(|b| app.catalog.get(&b.edition_key).is_err())
        .map(|b| json!({"id": b.id, "title": b.title, "edition": b.edition_key}))
        .collect();
    Ok(json!({"editions": editions, "missing": missing, "refused": app.catalog.refused}))
}

fn put(view: &mut Value, key: &str, value: impl Into<Value>) {
    if let Some(map) = view.as_object_mut() {
        map.insert(key.to_string(), value.into());
    }
}

fn list<'v>(value: &'v Value, key: &str) -> impl Iterator<Item = &'v Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// Check cells of a page view: how many are filled, out of how many can be.
fn progress(view: &Value) -> (usize, usize) {
    let (mut done, mut total) = (0, 0);
    let grids =
        list(view, "blocks").filter(|b| b.get("type").and_then(Value::as_str) == Some("grid"));
    for grid in grids {
        for cell in list(grid, "cells").flat_map(|r| r.as_array().into_iter().flatten()) {
            let check = cell.pointer("/field/type").and_then(Value::as_str) == Some("check");
            if check && cell.get("off").and_then(Value::as_bool) == Some(false) {
                total += 1;
                done += usize::from(!cell.get("value").is_none_or(Value::is_null));
            }
        }
    }
    (done, total)
}

fn page_view(
    conn: &Connection,
    edition: &Edition,
    hijri: &Hijri,
    head: &data::BookHead,
    now: NaiveDateTime,
    query: &PageQuery,
) -> Result<Value, CafError> {
    let blocks = view::blocks_of(edition, &query.page);
    let request = page_request(query);
    let reach = view::reach(edition, hijri, now.date(), &request, &blocks);
    let data = data::load(conn, edition, head, &blocks, &reach)?;
    render(edition, hijri, &data, now, query)
}

fn render(
    edition: &Edition,
    hijri: &Hijri,
    data: &BookData,
    now: NaiveDateTime,
    query: &PageQuery,
) -> Result<Value, CafError> {
    view::page(edition, hijri, data, now, &page_request(query))
}

fn page_request(query: &PageQuery) -> PageRequest<'_> {
    PageRequest {
        page: &query.page,
        period: query.period.as_deref(),
        date: query.date,
        person: query.person.as_deref(),
        show_hidden: query.show_hidden,
    }
}

/// One card per book: its daily page for today, or how long until it starts.
fn today(conn: &Connection, app: &App) -> Result<Value, CafError> {
    let hijri = store::hijri(conn)?;
    let now = app.actor.local_now;
    let date = now.date();
    let mut cards = Vec::new();
    for head in data::books(conn)? {
        let Ok(edition) = app.catalog.get(&head.edition_key) else {
            continue;
        };
        // Shown once per book, on its first card, while its season is not running.
        let mut off_season = Some(&edition.manifest.today_off_season);
        for page in edition.manifest.sections.iter().flat_map(|s| &s.pages) {
            if edition
                .pages
                .get(page)
                .is_none_or(|p| p.period != Period::Day)
            {
                continue;
            }
            let Some(key) = view::period_for(edition, &hijri, Kind::Day, date) else {
                continue;
            };
            let Some((day, _)) = key.span(&hijri) else {
                continue;
            };
            let title = edition.pages.get(page).map(|p| p.title.clone());
            let mut card = json!({
                "book": head.id, "bookTitle": head.title, "edition": head.edition_key,
                "page": page, "title": title, "accent": edition.manifest.accent,
                "period": key.to_string(), "date": day.to_string(),
                "daysUntil": (day - date).num_days(),
                "status": status_word(app.licensing.status_of(&edition.manifest.sku)),
            });
            if day > date {
                let mut blocks = Vec::new();
                for reference in off_season.take().into_iter().flatten() {
                    let Some((page, id)) = reference.split_once('.') else {
                        continue;
                    };
                    let query = PageQuery {
                        page: page.to_string(),
                        ..PageQuery::default()
                    };
                    let view = page_view(conn, edition, &hijri, &head, now, &query)?;
                    let block = view
                        .get("blocks")
                        .and_then(Value::as_array)
                        .and_then(|all| {
                            all.iter()
                                .find(|b| b.get("id").and_then(Value::as_str) == Some(id))
                        });
                    blocks.extend(block.cloned());
                }
                if !blocks.is_empty() {
                    put(&mut card, "offSeason", blocks);
                }
            }
            if day == date {
                let query = PageQuery {
                    page: page.clone(),
                    ..PageQuery::default()
                };
                let view = page_view(conn, edition, &hijri, &head, now, &query)?;
                let (done, total) = progress(&view);
                put(&mut card, "done", done);
                put(&mut card, "total", total);
                if let Some(yesterday) = view.get("previous").and_then(Value::as_str) {
                    let query = PageQuery {
                        page: page.clone(),
                        period: Some(yesterday.to_string()),
                        ..PageQuery::default()
                    };
                    let view = page_view(conn, edition, &hijri, &head, now, &query)?;
                    let (done, total) = progress(&view);
                    if done == 0 && total > 0 {
                        put(&mut card, "yesterday", yesterday);
                    }
                }
            }
            cards.push(card);
        }
    }
    Ok(json!({"date": date.to_string(), "cards": cards}))
}

fn months(conn: &Connection, year: i32) -> Result<Value, CafError> {
    let hijri = store::hijri(conn)?;
    let confirmed: Vec<u32> = conn
        .prepare("SELECT hijri_month FROM hijri_overrides WHERE hijri_year = ?1 AND confirmed = 1 AND deleted_at IS NULL")
        .and_then(|mut s| s.query_map(params![year], |r| r.get(0))?.collect())
        .map_err(db_err)?;
    let months: Vec<Value> = (1..=12)
        .filter_map(|m| {
            let month = hijri.month(year, m)?;
            Some(json!({
                "month": m,
                "start": month.start.to_string(),
                "estimated": month.estimated.to_string(),
                "length": hijri.length(year, m),
                "borderline": month.borderline,
                "confirmed": confirmed.contains(&m),
            }))
        })
        .collect();
    Ok(json!({"year": year, "months": months}))
}

pub fn read(conn: &Connection, app: &App, request: &Read) -> Result<Value, CafError> {
    match request {
        Read::Shelf => shelf(conn, app),
        Read::Today => today(conn, app),
        Read::Page { book, query } => {
            let head = data::book(conn, book)?;
            let edition = app.catalog.get(&head.edition_key)?;
            let hijri = store::hijri(conn)?;
            let mut view = page_view(conn, edition, &hijri, &head, app.actor.local_now, query)?;
            put(
                &mut view,
                "writable",
                app.licensing.may_write(&edition.manifest.sku),
            );
            put(&mut view, "demo", false);
            put(&mut view, "bookTitle", head.title.clone());
            Ok(view)
        }
        Read::Demo { edition, query } => demo(app.catalog, edition, query),
        Read::Months { year } => months(conn, *year),
    }
}

/// A preview needs no database: the data and the clock come from the edition.
pub fn demo(catalog: &Catalog, edition: &str, query: &PageQuery) -> Result<Value, CafError> {
    let edition = catalog.get(edition)?;
    let hijri = Hijri::bundled();
    let today: NaiveDate = edition
        .sample
        .today
        .parse()
        .map_err(|_| invalid("the sample has no date"))?;
    let now = today
        .and_hms_opt(20, 0, 0)
        .ok_or_else(|| invalid("bad sample date"))?;
    let data = data::sample(edition);
    let mut view = render(edition, &hijri, &data, now, query)?;
    put(&mut view, "writable", false);
    put(&mut view, "demo", true);
    put(&mut view, "bookTitle", data.title);
    Ok(view)
}

/// Loads the licence state for one request.
pub fn licensing(conn: &Connection, now: i64) -> Result<Licensing, CafError> {
    Licensing::load(conn, license::built_in_keys(), license::this_device()?, now)
}

/// The catalog for one request.
pub fn editions(conn: &Connection, now_ms: i64) -> Result<Catalog, CafError> {
    catalog::load(conn, &crate::paths::data_dir()?, now_ms)
}
