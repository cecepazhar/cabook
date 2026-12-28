//! Hana in the app: a sentence becomes an answer or a proposal; only a confirmed proposal
//! writes, through the same checks as writing by hand. Memory lives in the encrypted database;
//! the optional AI key stays on this computer.

use super::data::{self, BookData, Reach};
use super::hana_bridge::{self, Dates, Spot, Writer};
use super::service::App;
use super::{db_err, invalid, store};
use crate::error::CafError;
use edition_format::Edition;
use hana_core::ai::{self, Message, Provider};
use hana_core::proposal::{self, Done, Failure, Plan};
use hana_core::{Intent, MEMORY_MAX_COUNT, Shape, Vocabulary, memory_allowed};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum HanaRequest {
    Ask {
        book: String,
        text: String,
    },
    /// Exactly what would be sent to the AI for this sentence.
    Preview {
        book: String,
        text: String,
    },
    /// The person saw the preview and agrees to send to this address.
    Consent,
    Confirm {
        id: String,
    },
    Undo {
        id: String,
    },
    Cancel {
        id: String,
    },
    Memories,
    Remember {
        content: String,
    },
    UpdateMemory {
        id: String,
        content: String,
    },
    Forget {
        id: String,
    },
    ForgetAll,
    ExportMemories {
        path: PathBuf,
    },
    Settings,
    SaveSettings {
        provider: String,
        url: String,
        model: String,
        /// `None` keeps the stored key.
        #[serde(default)]
        key: Option<String>,
    },
}

enum Waiting {
    Change {
        plan: Plan<Spot>,
        done: Option<Done<Spot>>,
    },
    Memory(String),
}

struct Pending {
    book: String,
    made_ms: i64,
    what: Waiting,
}

static PENDING: LazyLock<Mutex<HashMap<String, Pending>>> = LazyLock::new(Mutex::default);

fn pending() -> std::sync::MutexGuard<'static, HashMap<String, Pending>> {
    PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn keep(book: &str, made_ms: i64, what: Waiting) -> String {
    let id = uuid::Uuid::now_v7().to_string();
    let mut all = pending();
    // Old offers and undo steps are dropped after an hour.
    all.retain(|_, p| made_ms - p.made_ms < 3_600_000);
    all.insert(
        id.clone(),
        Pending {
            book: book.to_string(),
            made_ms,
            what,
        },
    );
    id
}

// ------------------------------------------------------------------ settings

#[derive(Debug, Clone, Default, Serialize)]
pub struct Settings {
    pub provider: String,
    pub url: String,
    pub model: String,
    #[serde(skip)]
    pub key: String,
    #[serde(skip)]
    pub consent: String,
}

fn setting(conn: &Connection, name: &str) -> Result<String, CafError> {
    conn.query_row(
        "SELECT value FROM app_kv WHERE key = ?1",
        [format!("cabook.ai.{name}")],
        |r| r.get(0),
    )
    .optional()
    .map_err(db_err)
    .map(Option::unwrap_or_default)
}

fn set_setting(conn: &Connection, name: &str, value: &str) -> Result<(), CafError> {
    conn.execute(
        "INSERT INTO app_kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![format!("cabook.ai.{name}"), value],
    )
    .map(|_| ())
    .map_err(db_err)
}

pub fn settings(conn: &Connection) -> Result<Settings, CafError> {
    let provider = setting(conn, "provider")?;
    Ok(Settings {
        provider: if provider.is_empty() {
            "off".into()
        } else {
            provider
        },
        url: setting(conn, "url")?,
        model: setting(conn, "model")?,
        key: setting(conn, "key")?,
        consent: setting(conn, "consent")?,
    })
}

fn is_local(url: &str) -> bool {
    ["http://localhost", "http://127.0.0.1", "http://[::1]"]
        .iter()
        .any(|p| {
            url.strip_prefix(p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
        })
}

fn check_settings(provider: &str, url: &str, has_key: bool) -> Result<(), CafError> {
    match provider {
        "off" => Ok(()),
        "local" if is_local(url) => Ok(()),
        "local" => Err(invalid(
            "a local provider must be an address on this computer",
        )),
        "openai" | "opencode" if !url.starts_with("https://") => {
            Err(invalid("the address must start with https://"))
        }
        "openai" | "opencode" if !has_key => Err(invalid("this provider needs a key")),
        "openai" | "opencode" => Ok(()),
        _ => Err(invalid("unknown provider")),
    }
}

/// Talks to an OpenAI-compatible `/chat/completions`.
pub struct Http {
    pub url: String,
    pub model: String,
    pub key: String,
}

impl Provider for Http {
    fn complete(&mut self, messages: &[Message]) -> Result<String, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(60)))
            .max_redirects(0)
            .build()
            .into();
        let mut request = agent.post(format!(
            "{}/chat/completions",
            self.url.trim_end_matches('/')
        ));
        if !self.key.is_empty() {
            request = request.header("Authorization", format!("Bearer {}", self.key));
        }
        let body = json!({"model": self.model, "messages": messages, "temperature": 0});
        let mut response = request.send_json(body).map_err(|e| e.to_string())?;
        let value: Value = response.body_mut().read_json().map_err(|e| e.to_string())?;
        value
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| "the answer has no text".to_string())
    }
}

// ------------------------------------------------------------------ memory

fn memories(conn: &Connection) -> Result<Vec<(String, String)>, CafError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, content FROM ai_memories WHERE deleted_at IS NULL ORDER BY created_at, id",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Only memories that share a word with the sentence travel with it.
fn relevant(all: &[(String, String)], sentence: &str) -> Vec<String> {
    let words = |t: &str| {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let wanted = words(sentence);
    all.iter()
        .filter(|(_, m)| words(m).iter().any(|w| wanted.contains(w)))
        .take(20)
        .map(|(_, m)| m.clone())
        .collect()
}

fn add_memory(conn: &Connection, app: &App, content: &str, source: &str) -> Result<(), CafError> {
    if !memory_allowed(content) {
        return Err(invalid(
            "Hana does not keep passwords, card or ID numbers, or long texts",
        ));
    }
    if memories(conn)?.len() >= MEMORY_MAX_COUNT {
        return Err(invalid("the memory is full; remove something first"));
    }
    let a = app.actor;
    conn.execute(
        "INSERT INTO ai_memories (id, scope, content, source, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
         VALUES (?1, 'app', ?2, ?3, ?4, ?4, ?5, ?6, 'private')",
        params![uuid::Uuid::now_v7().to_string(), content.trim(), source, a.now_ms, a.device_id, a.profile_id],
    )
    .map(|_| ())
    .map_err(db_err)
}

// ------------------------------------------------------------------ talking

struct Context {
    edition: std::sync::Arc<Edition>,
    data: BookData,
    hijri: planner_engine::Hijri,
    vocabulary: Vocabulary,
}

fn context(conn: &Connection, app: &App, book: &str) -> Result<Context, CafError> {
    let head = data::book(conn, book)?;
    let edition = app.catalog.get(&head.edition_key)?.clone();
    let blocks: Vec<String> = edition
        .pages
        .iter()
        .flat_map(|(key, page)| page.blocks.iter().map(move |b| format!("{key}.{}", b.id)))
        .collect();
    let data = data::load(conn, &edition, &head, &blocks, &Reach::default())?;
    let hijri = store::hijri(conn)?;
    let vocabulary = hana_bridge::vocabulary(&edition, &data, app.actor.local_now.date());
    Ok(Context {
        edition,
        data,
        hijri,
        vocabulary,
    })
}

impl Context {
    fn dates(&self) -> Dates<'_> {
        Dates {
            edition: &self.edition,
            hijri: &self.hijri,
            today: self.vocabulary.today,
        }
    }

    fn person(&self, id: &str) -> String {
        self.vocabulary
            .people
            .iter()
            .find(|p| p.key == id)
            .map_or_else(String::new, |p| p.label.clone())
    }

    fn names(&self, ids: &[String]) -> String {
        ids.iter()
            .map(|i| self.person(i))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn block(&self, reference: &str) -> Option<&hana_core::Block> {
        self.vocabulary
            .blocks
            .iter()
            .find(|b| b.reference == reference)
    }

    /// The label of an item, slot, or choice; the key itself when it has none.
    fn label(&self, block: &str, key: &str) -> String {
        let found = self.block(block).and_then(|b| match &b.shape {
            Shape::Checks { items } => items
                .iter()
                .find(|i| i.item.key == key)
                .map(|i| i.item.label.clone()),
            Shape::Values { items, .. } => {
                items.iter().find(|i| i.key == key).map(|i| i.label.clone())
            }
            Shape::Slots { slots, .. } => {
                slots.iter().find(|i| i.key == key).map(|i| i.label.clone())
            }
            Shape::Table { columns } => columns.iter().find_map(|c| match &c.kind {
                hana_core::ColumnKind::Choice { options } => options
                    .iter()
                    .find(|o| o.key == key)
                    .map(|o| o.label.clone()),
                _ => None,
            }),
            Shape::Schedule { .. } => None,
        });
        found.unwrap_or_else(|| key.to_string())
    }

    fn is_money(&self, block: &str, key: &str) -> bool {
        self.block(block).is_some_and(|b| {
            matches!(&b.shape, Shape::Table { columns }
                if columns.iter().any(|c| c.key == key && matches!(c.kind, hana_core::ColumnKind::Money)))
        })
    }

    fn page_title(&self, block: &str) -> String {
        let key = block.split('.').next().unwrap_or_default();
        self.vocabulary
            .pages
            .iter()
            .find(|p| p.key == key)
            .map_or_else(|| key.to_string(), |p| p.label.clone())
    }
}

/// The calendar year a period key belongs to; the book itself and weeks have none here.
fn year_of(key: &str) -> Option<i32> {
    let (kind, rest) = key.split_once(':')?;
    (kind != "W").then(|| rest.get(..4)?.parse().ok()).flatten()
}

/// "hari 3" or "2027-01-12" from a period key.
fn day_label(key: &str) -> String {
    match key.split_once(':') {
        Some(("H", rest)) => rest
            .rsplit('-')
            .next()
            .and_then(|d| d.parse::<u32>().ok())
            .map_or_else(|| key.to_string(), |d| format!("hari {d}")),
        Some((_, rest)) => rest.to_string(),
        None => "buku ini".to_string(),
    }
}

fn span_label(periods: &hana_core::Range) -> String {
    if periods.from == periods.to {
        day_label(&periods.from)
    } else {
        format!(
            "{} sampai {}",
            day_label(&periods.from),
            day_label(&periods.to)
        )
    }
}

/// 1500000 as 1.500.000.
fn grouped(number: &str) -> String {
    let (whole, part) = number.split_once('.').unwrap_or((number, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 && !whole.starts_with('-') {
            out.push('.');
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(',');
        out.push_str(part);
    }
    out
}

fn say(message: impl Into<String>) -> Value {
    json!({"kind": "say", "message": message.into()})
}

fn refusal(context: &Context, reason: &str, page: Option<&str>) -> String {
    match reason {
        "religious_ruling" => {
            "Saya tidak memberi fatwa. Silakan tanyakan kepada ustadz yang Anda percaya.".into()
        }
        "investment_advice" => {
            "Saya tidak memberi saran investasi. Saya hanya bisa mencatat dan menghitung.".into()
        }
        "medical_advice" => {
            let found = page.and_then(|k| context.vocabulary.pages.iter().find(|p| p.key == k));
            let place = found.map_or_else(String::new, |p| {
                format!(" Angkanya ada di halaman {}.", p.label)
            });
            format!("Saya tidak menilai kesehatan. Silakan konsultasikan dengan dokter.{place}")
        }
        "future_date" => "Tanggal itu belum tiba, jadi belum bisa dicentang.".into(),
        "sensitive_block" => {
            let title = page
                .and_then(|k| context.vocabulary.pages.iter().find(|p| p.key == k))
                .map_or("itu", |p| p.label.as_str());
            format!("Data di halaman {title} bersifat pribadi. Silakan isi sendiri di halaman itu.")
        }
        _ => "Itu di luar yang boleh saya lakukan.".into(),
    }
}

/// What the person is told, and what waits for a yes.
fn respond(
    conn: &Connection,
    app: &App,
    context: &Context,
    book: &str,
    intent: &Intent,
) -> Result<Value, CafError> {
    let examples = || "Saya belum paham. Contoh: \"ceklis puasa Ayah hari ini\", \"catat belanja dapur 150 ribu\", \"buka halaman zakat\".";
    let message = match intent {
        Intent::Unknown => return Ok(say(examples())),
        Intent::Refuse { reason, page } => {
            return Ok(say(refusal(context, reason, page.as_deref())));
        }
        Intent::Ask { missing, .. } => {
            return Ok(say(if missing.iter().any(|m| m == "person") {
                format!(
                    "Untuk siapa? Sebut namanya atau \"semua\": {}.",
                    context
                        .vocabulary
                        .people
                        .iter()
                        .map(|p| p.label.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                "Masuk pos apa? Ulangi kalimatnya dengan nama pos.".to_string()
            }));
        }
        Intent::OpenPage { page } => {
            let title = context.page_title(page);
            return Ok(
                json!({"kind": "open", "page": page, "book": book, "message": format!("Membuka {title}.")}),
            );
        }
        Intent::Remember { content } => {
            if !memory_allowed(content) {
                return Ok(say(
                    "Saya tidak menyimpan kata sandi, nomor kartu, atau nomor identitas.",
                ));
            }
            let id = keep(book, app.actor.now_ms, Waiting::Memory(content.clone()));
            return Ok(
                json!({"kind": "proposal", "id": id, "message": format!("Saya ingat: \"{content}\"?")}),
            );
        }
        Intent::Query {
            op,
            item,
            persons,
            block,
            ..
        } => {
            let today = context.vocabulary.today;
            let Some(found) = hana_bridge::answer(
                &context.edition,
                &context.hijri,
                &context.data,
                today,
                intent,
            ) else {
                return Ok(say("Belum ada yang bisa dihitung untuk itu."));
            };
            let who = if persons.is_empty() {
                String::new()
            } else {
                format!(" {}", context.names(persons))
            };
            let message = match op.as_str() {
                "count" => format!(
                    "{}{who}: {found} hari.",
                    context.label(block, item.as_deref().unwrap_or_default())
                ),
                "points" => format!("Bintang{who}: {found}."),
                _ => format!(
                    "Total {}: Rp {}.",
                    context.page_title(block),
                    grouped(&found)
                ),
            };
            // Counts over several people are one sum; say so.
            let note = if persons.len() > 1 {
                " (dijumlahkan)"
            } else {
                ""
            };
            return Ok(say(format!("{message}{note}")));
        }
        Intent::SetCheck {
            block,
            item,
            persons,
            periods,
            value,
            skipped_future,
        } => {
            let who = if persons.is_empty() {
                String::new()
            } else {
                format!(" untuk {}", context.names(persons))
            };
            let how = match value.as_str() {
                "half" => " (setengah hari)",
                "excused" => " (uzur)",
                _ => "",
            };
            let skipped = if *skipped_future > 0 {
                format!(" {skipped_future} hari yang belum tiba dilewati.")
            } else {
                String::new()
            };
            format!(
                "Centang {}{how}{who}, {}.{skipped}",
                context.label(block, item),
                span_label(periods)
            )
        }
        Intent::ClearCheck {
            block,
            item,
            persons,
            periods,
        } => format!(
            "Hapus centang {} {}, {}.",
            context.label(block, item),
            context.names(persons),
            span_label(periods)
        ),
        Intent::SetValue {
            block,
            field,
            item,
            persons,
            periods,
            value,
        } => {
            let target = if item.is_empty() {
                field.clone()
            } else {
                context.label(block, item)
            };
            let shown = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            let shown = if shown == "done" {
                "selesai".to_string()
            } else {
                shown
            };
            format!(
                "Isi {target} {} di {}, {}: {shown}.",
                context.names(persons),
                context.page_title(block),
                span_label(periods)
            )
        }
        Intent::AddRecord { block, values, .. } => {
            let parts: Vec<String> = values
                .iter()
                .map(|(key, v)| {
                    let shown = match v.as_str() {
                        Some(text) => context.label(block, text),
                        None if context.is_money(block, key) => {
                            format!("Rp {}", grouped(&v.to_string()))
                        }
                        None => v.to_string(),
                    };
                    format!("{key} {shown}")
                })
                .collect();
            format!(
                "Tambah ke {}: {}.",
                context.page_title(block),
                parts.join(", ")
            )
        }
    };
    let Some(offer) =
        hana_bridge::offer(conn, &context.dates(), book, &context.vocabulary, intent)?
    else {
        return Ok(say(examples()));
    };
    // Say so now, not after the yes.
    let calendar = &context.edition.manifest.calendar;
    let periods: Vec<&str> = match &offer.plan {
        Plan::Cells(changes) => changes.iter().map(|c| c.at.period.as_str()).collect(),
        Plan::Record(record) => vec![record.period.as_str()],
    };
    if periods
        .into_iter()
        .filter_map(year_of)
        .any(|y| y < calendar.from || y > calendar.to)
    {
        return Ok(say(format!(
            "Tanggal itu di luar buku ini, yang mencakup {} sampai {}.",
            calendar.from, calendar.to
        )));
    }
    if offer.cells == 0 {
        return Ok(say("Sudah seperti itu, tidak ada yang diubah."));
    }
    let mut message = format!("{message} {} isian.", offer.cells);
    if offer.overwrites > 0 {
        message.push_str(&format!(
            " {} isian lama berisi nilai lain dan akan diganti.",
            offer.overwrites
        ));
    }
    let id = keep(
        book,
        app.actor.now_ms,
        Waiting::Change {
            plan: offer.plan,
            done: None,
        },
    );
    Ok(json!({"kind": "proposal", "id": id, "message": message}))
}

fn payload(conn: &Connection, context: &Context, text: &str) -> Result<Vec<Message>, CafError> {
    let kept = relevant(&memories(conn)?, text);
    Ok(ai::messages(
        text,
        &context.vocabulary,
        &context.dates(),
        &kept,
    ))
}

/// The local rules first; the AI only when they do not understand and the person set one up.
pub fn ask(
    conn: &Connection,
    app: &App,
    book: &str,
    text: &str,
    provider: Option<&mut dyn Provider>,
) -> Result<Value, CafError> {
    if text.chars().count() > 1000 {
        return Err(invalid("that sentence is too long"));
    }
    let context = context(conn, app, book)?;
    let mut intent = hana_core::parse::parse(text, &context.vocabulary, &context.dates());
    let settings = settings(conn)?;
    if intent == Intent::Unknown && (provider.is_some() || settings.provider != "off") {
        let messages = payload(conn, &context, text)?;
        // Nothing leaves for another computer before the person has seen what is sent.
        if settings.provider != "off"
            && !is_local(&settings.url)
            && settings.consent != settings.url
        {
            return Ok(json!({"kind": "consent", "to": settings.url, "payload": messages}));
        }
        let mut http;
        let provider: &mut dyn Provider = match provider {
            Some(p) => p,
            None => {
                check_settings(&settings.provider, &settings.url, !settings.key.is_empty())?;
                http = Http {
                    url: settings.url,
                    model: settings.model,
                    key: settings.key,
                };
                &mut http
            }
        };
        intent = match ai::understand(provider, messages, &context.vocabulary, &context.dates()) {
            Ok(found) => found,
            Err(_) => {
                return Ok(say(
                    "Maaf, asisten AI tidak bisa dihubungi atau jawabannya tidak terbaca.",
                ));
            }
        };
    }
    respond(conn, app, &context, book, &intent)
}

fn confirm(conn: &mut Connection, app: &App, id: &str) -> Result<Value, CafError> {
    let Some(mut waiting) = pending().remove(id) else {
        return Ok(say("Usulan itu sudah tidak berlaku. Ulangi permintaannya."));
    };
    match &mut waiting.what {
        Waiting::Memory(content) => {
            add_memory(conn, app, content, "ai_confirmed")?;
            Ok(json!({"kind": "done", "message": "Sudah saya ingat."}))
        }
        Waiting::Change { plan, done } => {
            if done.is_some() {
                return Ok(say("Usulan itu sudah dijalankan."));
            }
            let head = data::book(conn, &waiting.book)?;
            let edition = app.catalog.get(&head.edition_key)?.clone();
            let hijri = store::hijri(conn)?;
            let mut writer = Writer {
                conn,
                edition: &edition,
                hijri: &hijri,
                actor: app.actor,
                license: app.licensing,
                book: &waiting.book,
            };
            match proposal::apply(&mut writer, plan, waiting.made_ms, app.actor.now_ms) {
                Ok(applied) => {
                    *done = Some(applied);
                    pending().insert(id.to_string(), waiting);
                    Ok(json!({"kind": "done", "id": id, "message": "Tersimpan."}))
                }
                Err(Failure::Expired) => {
                    Ok(say("Usulan itu sudah kedaluwarsa. Ulangi permintaannya."))
                }
                Err(Failure::Changed) => Ok(say(
                    "Datanya sudah berubah sejak usulan dibuat. Ulangi permintaannya.",
                )),
                Err(Failure::Host(error)) => Err(error),
            }
        }
    }
}

fn undo(conn: &mut Connection, app: &App, id: &str) -> Result<Value, CafError> {
    let Some(waiting) = pending().remove(id) else {
        return Ok(say("Tidak ada yang bisa dibatalkan."));
    };
    let Waiting::Change {
        done: Some(done), ..
    } = &waiting.what
    else {
        return Ok(say("Tidak ada yang bisa dibatalkan."));
    };
    let head = data::book(conn, &waiting.book)?;
    let edition = app.catalog.get(&head.edition_key)?.clone();
    let hijri = store::hijri(conn)?;
    let mut writer = Writer {
        conn,
        edition: &edition,
        hijri: &hijri,
        actor: app.actor,
        license: app.licensing,
        book: &waiting.book,
    };
    let kept = proposal::undo(&mut writer, done)?;
    Ok(say(if kept == 0 {
        "Dibatalkan. Nilai lama sudah kembali.".to_string()
    } else {
        format!("Dibatalkan, kecuali {kept} isian yang sudah Anda ubah lagi.")
    }))
}

pub fn handle(conn: &mut Connection, app: &App, request: &HanaRequest) -> Result<Value, CafError> {
    let ok = || json!({"ok": true});
    Ok(match request {
        HanaRequest::Ask { book, text } => ask(conn, app, book, text, None)?,
        HanaRequest::Preview { book, text } => {
            let context = context(conn, app, book)?;
            json!(payload(conn, &context, text)?)
        }
        HanaRequest::Consent => {
            let url = setting(conn, "url")?;
            set_setting(conn, "consent", &url)?;
            ok()
        }
        HanaRequest::Confirm { id } => confirm(conn, app, id)?,
        HanaRequest::Undo { id } => undo(conn, app, id)?,
        HanaRequest::Cancel { id } => {
            pending().remove(id);
            ok()
        }
        HanaRequest::Memories => json!(
            memories(conn)?
                .into_iter()
                .map(|(id, content)| json!({"id": id, "content": content}))
                .collect::<Vec<_>>()
        ),
        HanaRequest::Remember { content } => {
            add_memory(conn, app, content, "user")?;
            ok()
        }
        HanaRequest::UpdateMemory { id, content } => {
            if !memory_allowed(content) {
                return Err(invalid(
                    "Hana does not keep passwords, card or ID numbers, or long texts",
                ));
            }
            conn.execute(
                "UPDATE ai_memories SET content = ?1, updated_at = ?2, rev = rev + 1 WHERE id = ?3 AND deleted_at IS NULL",
                params![content.trim(), app.actor.now_ms, id],
            )
            .map_err(db_err)?;
            ok()
        }
        // Forgetting removes the text, not only the row from the list.
        HanaRequest::Forget { id } => {
            conn.execute("DELETE FROM ai_memories WHERE id = ?1", [id])
                .map_err(db_err)?;
            ok()
        }
        HanaRequest::ForgetAll => {
            conn.execute("DELETE FROM ai_memories", [])
                .map_err(db_err)?;
            ok()
        }
        HanaRequest::ExportMemories { path } => {
            let text: String = memories(conn)?
                .iter()
                .map(|(_, m)| format!("- {m}\n"))
                .collect();
            std::fs::write(path, format!("# Yang Hana ingat\n\n{text}"))
                .map_err(|e| CafError::Io(crate::error::IoError::Generic(e.to_string())))?;
            ok()
        }
        HanaRequest::Settings => {
            let s = settings(conn)?;
            let has_key = !s.key.is_empty();
            let mut value = json!(s);
            if let Some(map) = value.as_object_mut() {
                map.insert("hasKey".into(), json!(has_key));
            }
            value
        }
        HanaRequest::SaveSettings {
            provider,
            url,
            model,
            key,
        } => {
            let url = url.trim();
            let stored = setting(conn, "key")?;
            let new_key = key.as_deref().unwrap_or(&stored);
            check_settings(provider, url, !new_key.is_empty())?;
            // A key is never sent to an address it was not typed for.
            let new_key = if key.is_none() && url != setting(conn, "url")? {
                ""
            } else {
                new_key
            };
            check_settings(provider, url, !new_key.is_empty())?;
            set_setting(conn, "provider", provider)?;
            set_setting(conn, "url", url)?;
            set_setting(conn, "model", model.trim())?;
            set_setting(conn, "key", new_key)?;
            ok()
        }
    })
}
