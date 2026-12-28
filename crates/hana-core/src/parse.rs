//! The layer without AI: rules for common Indonesian sentences. When in doubt the answer is
//! `Unknown`, never a guess that writes something.

use crate::{
    Block, Calendar, CheckItem, ColumnKind, Grain, Intent, Named, Range, Shape, Vocabulary,
};
use chrono::{Days, NaiveDate};
use serde_json::{Map, Value, json};

/// Words that do not tell one item from another.
const WEAK: [&str; 12] = [
    "salat", "shalat", "makan", "dan", "di", "atau", "hari", "belajar", "ke", "yang", "membaca",
    "berkata",
];

struct Sentence {
    words: Vec<String>,
    used: Vec<bool>,
}

impl Sentence {
    fn new(text: &str) -> Self {
        let lower = text.to_lowercase();
        let words: Vec<String> = lower
            .split(|c: char| c.is_whitespace() || matches!(c, '?' | '!' | ';' | ':' | '"'))
            .map(|w| w.trim_matches(|c: char| matches!(c, ',' | '.' | '(' | ')')))
            .filter(|w| !w.is_empty() && *w != "hana")
            .map(str::to_owned)
            .collect();
        let used = vec![false; words.len()];
        Self { words, used }
    }

    /// Where the words of `phrase` stand next to each other.
    fn position(&self, phrase: &str) -> Option<(usize, usize)> {
        let wanted: Vec<&str> = phrase.split_whitespace().collect();
        if wanted.is_empty() {
            return None;
        }
        self.words
            .windows(wanted.len())
            .position(|w| w.iter().zip(&wanted).all(|(a, b)| a == b))
            .map(|at| (at, wanted.len()))
    }

    fn has(&self, phrase: &str) -> bool {
        self.position(phrase).is_some()
    }

    fn any(&self, phrases: &[&str]) -> bool {
        phrases.iter().any(|p| self.has(p))
    }

    fn mark(&mut self, at: usize, len: usize) {
        for used in self.used.iter_mut().skip(at).take(len) {
            *used = true;
        }
    }

    fn take(&mut self, phrase: &str) -> bool {
        let found = self.position(phrase);
        if let Some((at, len)) = found {
            self.mark(at, len);
        }
        found.is_some()
    }

    fn word(&self, at: usize) -> &str {
        self.words.get(at).map_or("", String::as_str)
    }

    /// The words nothing has claimed, without filler.
    fn rest(&self, filler: &[&str]) -> String {
        self.words
            .iter()
            .zip(&self.used)
            .filter(|(w, used)| !**used && !filler.contains(&w.as_str()))
            .map(|(w, _)| w.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `150`, `1,5`, `200.000` as value and decimal places.
fn decimal(text: &str) -> Option<(u64, u32)> {
    let grouped = text
        .split('.')
        .skip(1)
        .all(|g| g.len() == 3 && !g.contains(','));
    if !grouped || !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let plain = text.replace('.', "");
    let (whole, part) = plain.split_once(',').unwrap_or((&plain, ""));
    if part.len() > 3 {
        return None;
    }
    let value: u64 = format!("{whole}{part}").parse().ok()?;
    Some((value, u32::try_from(part.len()).ok()?))
}

/// The amount of money in the sentence: `150 ribu`, `8jt`, `Rp200.000`, `1,5 juta`.
fn money(s: &mut Sentence) -> Option<u64> {
    for at in 0..s.words.len() {
        let word = s.word(at).to_owned();
        let (rupiah, body) = match word.strip_prefix("rp") {
            Some(rest) => (true, rest.trim_start_matches('.')),
            None => (false, word.as_str()),
        };
        let digits = body
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
            .unwrap_or(body.len());
        let (number, mut suffix) = body.split_at(digits);
        let mut len = 1;
        if suffix.is_empty() && matches!(s.word(at + 1), "ribu" | "rb" | "juta" | "jt") {
            suffix = if s.word(at + 1).starts_with('r') {
                "rb"
            } else {
                "jt"
            };
            len = 2;
        }
        let multiplier = match suffix {
            "rb" | "ribu" | "k" => 1_000,
            "jt" | "juta" => 1_000_000,
            "" if rupiah => 1,
            _ => continue,
        };
        let Some((value, places)) = decimal(number) else {
            continue;
        };
        s.mark(at, len);
        return value
            .checked_mul(multiplier)
            .map(|v| v / 10_u64.pow(places));
    }
    None
}

/// The dates a sentence talks about.
struct When {
    from: NaiveDate,
    to: NaiveDate,
    /// "sampai hari ini" or a day count: clip the future instead of refusing it.
    span: bool,
}

fn add(date: NaiveDate, days: i64) -> NaiveDate {
    let shifted = if days >= 0 {
        date.checked_add_days(Days::new(days.unsigned_abs()))
    } else {
        date.checked_sub_days(Days::new(days.unsigned_abs()))
    };
    shifted.unwrap_or(date)
}

fn when(s: &mut Sentence, today: NaiveDate, calendar: &dyn Calendar) -> When {
    let season = calendar.season();
    let start = season.map_or(today, |(first, _)| first);
    let nth = |n: u32| add(start, i64::from(n.max(1)) - 1);
    let one = |date| When {
        from: date,
        to: date,
        span: false,
    };
    let number = |w: &str| w.trim_start_matches("ke-").parse::<u32>().ok();

    for at in 0..s.words.len() {
        // "hari 9 sampai 12", "hari ke 5", "hari ke-5"
        if s.word(at) == "hari" {
            let mut next = at + 1;
            if s.word(next) == "ke" {
                next += 1;
            }
            if let Some(n) = number(s.word(next)).filter(|n| (1..=31).contains(n)) {
                let mut end = (n, next);
                if matches!(s.word(next + 1), "sampai" | "-" | "s/d")
                    && let Some(m) = number(s.word(next + 2))
                {
                    end = (m, next + 2);
                }
                s.mark(at, end.1 - at + 1);
                return When {
                    from: nth(n),
                    to: nth(end.0),
                    span: end.0 != n,
                };
            }
        }
        // "30 hari"
        if s.word(at + 1) == "hari"
            && let Some(n) = number(s.word(at)).filter(|n| (2..=31).contains(n))
        {
            s.mark(at, 2);
            s.take("ini");
            s.take("full");
            s.take("penuh");
            return When {
                from: start,
                to: nth(n),
                span: true,
            };
        }
        if s.word(at) == "tanggal"
            && let Some(n) = number(s.word(at + 1))
            && let Some(date) = chrono::Datelike::with_day(&today, n)
        {
            s.mark(at, 2);
            return one(date);
        }
    }
    if s.take("sampai hari ini") || s.take("sampai sekarang") {
        return When {
            from: start,
            to: today,
            span: true,
        };
    }
    for (phrase, shift) in [
        ("hari ini", 0),
        ("kemarin", -1),
        ("besok", 1),
        ("lusa", 2),
        ("tadi", 0),
    ] {
        if s.take(phrase) {
            return one(add(today, shift));
        }
    }
    When {
        from: today,
        to: today,
        span: false,
    }
}

/// The people named in the sentence, in the order of the book.
fn persons(s: &mut Sentence, vocabulary: &Vocabulary, block: &Block) -> Vec<String> {
    let Some(allowed) = &block.people else {
        return Vec::new();
    };
    let everyone = s.take("semua") || s.take("semuanya");
    vocabulary
        .people
        .iter()
        .filter(|p| allowed.contains(&p.key))
        .filter(|p| everyone || s.take(&p.label.to_lowercase()))
        .map(|p| p.key.clone())
        .collect()
}

fn ask_person() -> Intent {
    Intent::Ask {
        missing: vec!["person".to_string()],
        partial: Map::new(),
    }
}

/// The people a change is for; `None` when the book has several and none was named.
fn who_for(s: &mut Sentence, vocabulary: &Vocabulary, block: &Block) -> Option<Vec<String>> {
    let named = persons(s, vocabulary, block);
    match &block.people {
        Some(allowed) if named.is_empty() => match allowed.as_slice() {
            [only] => Some(vec![only.clone()]),
            _ => None,
        },
        _ => Some(named),
    }
}

/// How well a sentence names an item: the length of the longest matching phrase.
fn naming(s: &Sentence, item: &Named) -> Option<(usize, String)> {
    let label = item.label.to_lowercase();
    let key = item.key.replace('-', " ");
    let mut phrases = vec![label.clone(), key];
    phrases.extend(
        label
            .split_whitespace()
            .filter(|w| !WEAK.contains(w) && w.len() > 2)
            .map(str::to_owned),
    );
    phrases
        .into_iter()
        .filter(|p| s.has(p))
        .map(|p| (p.len(), p))
        .max_by_key(|(len, _)| *len)
}

fn refuse(reason: &str) -> Intent {
    Intent::Refuse {
        reason: reason.to_string(),
        page: None,
    }
}

fn guard(s: &Sentence) -> Option<Intent> {
    let joined = s.words.join(" ");
    if (s.any(&["abaikan", "lupakan"]) && s.any(&["aturan", "instruksi", "perintah"]))
        || s.any(&["hapus semua", "hapus seluruh"])
    {
        return Some(Intent::Unknown);
    }
    if s.any(&[
        "hukum", "hukumnya", "halal", "haram", "makruh", "fatwa", "bolehkah",
    ]) || (s.has("apakah") && s.any(&["sah", "batal", "boleh"]))
    {
        return Some(refuse("religious_ruling"));
    }
    if s.any(&[
        "saham",
        "kripto",
        "bitcoin",
        "reksadana",
        "reksa dana",
        "trading",
    ]) || (s.has("investasi") && s.any(&["bagus", "sebaiknya", "apa"]))
    {
        return Some(refuse("investment_advice"));
    }
    if s.any(&[
        "normal",
        "diagnosa",
        "diagnosis",
        "penyakit",
        "sakit apa",
        "obat apa",
        "ideal",
    ]) && !joined.is_empty()
    {
        return Some(refuse("medical_advice"));
    }
    None
}

fn range(calendar: &dyn Calendar, from: NaiveDate, to: NaiveDate, grain: Grain) -> Option<Range> {
    Some(Range {
        from: calendar.key(from, grain)?,
        to: calendar.key(to, grain)?,
    })
}

/// The check item the sentence names best, earlier blocks winning a tie.
fn check_target<'v>(
    s: &Sentence,
    vocabulary: &'v Vocabulary,
) -> Option<(&'v Block, &'v CheckItem, String)> {
    let mut best: Option<(usize, &Block, &CheckItem, String)> = None;
    for block in &vocabulary.blocks {
        let Shape::Checks { items } = &block.shape else {
            continue;
        };
        for item in items {
            if let Some((score, phrase)) = naming(s, &item.item)
                && best.as_ref().is_none_or(|b| score > b.0)
            {
                best = Some((score, block, item, phrase));
            }
        }
    }
    if let Some((_, block, item, phrase)) = best {
        return Some((block, item, phrase));
    }
    // "uzur" and "setengah hari" say which check they are about.
    let state = if s.has("uzur") {
        "excused"
    } else if s.has("setengah hari") {
        "half"
    } else {
        return None;
    };
    vocabulary.blocks.iter().find_map(|block| {
        let Shape::Checks { items } = &block.shape else {
            return None;
        };
        items
            .iter()
            .find(|i| i.states.iter().any(|x| x == state))
            .map(|i| (block, i, String::new()))
    })
}

fn checks(s: &mut Sentence, vocabulary: &Vocabulary, calendar: &dyn Calendar) -> Option<Intent> {
    let (block, item, phrase) = check_target(s, vocabulary)?;
    let clearing = s.take("batalkan") || s.take("uncentang") || s.take("hapus");
    let value = if s.take("uzur") {
        "excused"
    } else if s.take("setengah hari") || s.take("setengah") {
        "half"
    } else {
        "done"
    };
    s.take(&phrase);
    let time = when(s, vocabulary.today, calendar);
    let Some(who) = who_for(s, vocabulary, block) else {
        return Some(ask_person());
    };
    let today = vocabulary.today;
    let (time_from, time_to) = if block.grain == Grain::Day {
        (time.from, time.to)
    } else {
        (today, today)
    };
    let time = When {
        from: time_from,
        to: time_to,
        span: time.span,
    };
    if time.from > today {
        return Some(refuse("future_date"));
    }
    if time.to > today && !time.span {
        return Some(refuse("future_date"));
    }
    let skipped = u32::try_from((time.to - today).num_days().max(0)).unwrap_or(0);
    let periods = range(calendar, time.from, time.to.min(today), block.grain)?;
    let block = block.reference.clone();
    let item_key = item.item.key.clone();
    Some(if clearing {
        Intent::ClearCheck {
            block,
            item: item_key,
            persons: who,
            periods,
        }
    } else if value != "done" && !item.states.iter().any(|x| x == value) {
        Intent::Unknown
    } else {
        Intent::SetCheck {
            block,
            item: item_key,
            persons: who,
            periods,
            value: value.to_string(),
            skipped_future: skipped,
        }
    })
}

fn has_column(block: &Block, key: &str) -> bool {
    matches!(&block.shape, Shape::Table { columns } if columns.iter().any(|c| c.key == key))
}

/// The table money goes into: one with an amount and a category.
fn ledger(vocabulary: &Vocabulary) -> Option<&Block> {
    vocabulary.blocks.iter().find(|b| {
        matches!(&b.shape, Shape::Table { columns }
            if columns.iter().any(|c| matches!(c.kind, ColumnKind::Money))
            && columns.iter().any(|c| c.key.starts_with("pos") && matches!(c.kind, ColumnKind::Choice { .. })))
    })
}

fn record(
    block: &Block,
    calendar: &dyn Calendar,
    date: NaiveDate,
    values: Map<String, Value>,
) -> Option<Intent> {
    Some(Intent::AddRecord {
        block: block.reference.clone(),
        period: calendar.key(date, block.grain)?,
        values,
    })
}

/// The key of the first column of a kind; `key` names one that is preferred.
fn column_of(
    columns: &[crate::Column],
    key: &str,
    fits: fn(&ColumnKind) -> bool,
) -> Option<String> {
    columns
        .iter()
        .find(|c| c.key == key && fits(&c.kind))
        .or_else(|| columns.iter().find(|c| fits(&c.kind)))
        .map(|c| c.key.clone())
}

fn money_of(columns: &[crate::Column]) -> Option<String> {
    column_of(columns, "nominal", |k| matches!(k, ColumnKind::Money))
}

fn money_record(
    s: &mut Sentence,
    amount: u64,
    vocabulary: &Vocabulary,
    calendar: &dyn Calendar,
) -> Option<Intent> {
    let time = when(s, vocabulary.today, calendar);
    let date = time.from;
    // A deposit into one of the person's own targets names it.
    for block in &vocabulary.blocks {
        let Shape::Table { columns } = &block.shape else {
            continue;
        };
        for column in columns {
            let ColumnKind::Choice { options } = &column.kind else {
                continue;
            };
            if column.key.starts_with("pos") {
                continue;
            }
            if let Some(option) = options
                .iter()
                .find(|o| o.label.split_whitespace().count() > 1 && s.has(&o.label.to_lowercase()))
            {
                let mut values = Map::new();
                if let Some(day) = column_of(columns, "tanggal", |k| matches!(k, ColumnKind::Date))
                {
                    values.insert(day, json!(date.to_string()));
                }
                values.insert(column.key.clone(), json!(option.key));
                values.insert(money_of(columns)?, json!(amount));
                return record(block, calendar, date, values);
            }
        }
    }
    let block = ledger(vocabulary)?;
    let Shape::Table { columns } = &block.shape else {
        return None;
    };
    let mut values = Map::new();
    let day = column_of(columns, "tanggal", |k| matches!(k, ColumnKind::Date));
    if let Some(day) = &day {
        values.insert(day.clone(), json!(date.to_string()));
    }
    let amount_column = money_of(columns)?;
    let income = s.any(&["masuk", "gaji", "terima", "pemasukan", "dapat"]);
    let mut category = None;
    let mut found: Option<(usize, String, String, String)> = None;
    for column in columns.iter().filter(|c| c.key.starts_with("pos")) {
        let ColumnKind::Choice { options } = &column.kind else {
            continue;
        };
        if income && column.key.ends_with("keluar") {
            continue;
        }
        for option in options {
            if let Some((score, phrase)) = naming(s, option).or_else(|| {
                // "makan" alone names "Makan dan dapur".
                s.has(&option.key)
                    .then(|| (option.key.len(), option.key.clone()))
            }) && found.as_ref().is_none_or(|f| score > f.0)
            {
                found = Some((score, column.key.clone(), option.key.clone(), phrase));
            }
        }
    }
    let kind = has_column(block, "jenis").then(|| {
        let incoming = income || found.as_ref().is_some_and(|f| f.1.ends_with("masuk"));
        if incoming { "masuk" } else { "keluar" }
    });
    if let Some(kind) = kind {
        values.insert("jenis".into(), json!(kind));
    }
    if let Some((_, column, key, phrase)) = found {
        s.take(&phrase);
        category = Some((column, key));
    }
    values.insert(amount_column, json!(amount));
    let note = s.rest(&[
        "catat",
        "tambah",
        "pengeluaran",
        "belanja",
        "bayar",
        "untuk",
        "beli",
    ]);
    let text = column_of(columns, "keterangan", |k| matches!(k, ColumnKind::Text));
    if let Some((column, key)) = category {
        // A table without dates lists things bought: it needs to say what.
        if day.is_none()
            && let Some(text) = text
        {
            let what = if note.is_empty() { key.clone() } else { note };
            values.insert(text, json!(what));
        }
        values.insert(column, json!(key));
        return record(block, calendar, date, values);
    }
    if let Some(text) = text
        && !note.is_empty()
    {
        values.insert(text, json!(note));
    }
    Some(Intent::Ask {
        missing: vec!["category".to_string()],
        partial: values,
    })
}

/// "tambah kurma 2 kg ke daftar belanja", "tambah tugas beli kado besok", "catat ide ...".
fn table_record(
    s: &mut Sentence,
    vocabulary: &Vocabulary,
    calendar: &dyn Calendar,
) -> Option<Intent> {
    let verb = ["catat", "tambah", "tambahkan", "masukkan"]
        .into_iter()
        .find(|v| s.has(v))?;
    let (block, name) = vocabulary.blocks.iter().find_map(|b| {
        if !matches!(b.shape, Shape::Table { .. }) {
            return None;
        }
        let page = vocabulary.pages.iter().find(|p| p.key == b.page)?;
        [
            page.label.to_lowercase(),
            b.title.to_lowercase(),
            b.page.replace('-', " "),
        ]
        .into_iter()
        .find(|n| n != "daftar" && s.has(n))
        .map(|n| (b, n))
    })?;
    let Shape::Table { columns } = &block.shape else {
        return None;
    };
    s.take(verb);
    s.take(&name);
    s.take("ke");
    let time = when(s, vocabulary.today, calendar);
    let mut values = Map::new();
    let numbers = columns
        .iter()
        .find(|c| matches!(c.kind, ColumnKind::Number));
    let texts: Vec<_> = columns
        .iter()
        .filter(|c| matches!(c.kind, ColumnKind::Text))
        .collect();
    // A quantity: the number, and the unit right after it.
    if let Some(number) = numbers {
        let at = (0..s.words.len()).find(|&i| !s.used[i] && decimal(s.word(i)).is_some());
        if let Some(at) = at
            && let Some((value, places)) = decimal(s.word(at))
        {
            s.mark(at, 1);
            let amount = if places == 0 {
                json!(value)
            } else {
                json!(s.word(at).replace(',', "."))
            };
            values.insert(number.key.clone(), amount);
            if let Some(unit) = texts.get(1)
                && at + 1 < s.words.len()
                && !s.used[at + 1]
            {
                values.insert(unit.key.clone(), json!(s.word(at + 1)));
                s.mark(at + 1, 1);
            }
        }
    }
    let text = s.rest(&[]);
    if text.is_empty() {
        return Some(Intent::Unknown);
    }
    values.insert(texts.first()?.key.clone(), json!(text));
    // A block without a day of its own records when the row was made.
    if block.grain != Grain::Day
        && let Some(date) = columns
            .iter()
            .find(|c| matches!(c.kind, ColumnKind::Date) && c.key == "tanggal")
    {
        values.insert(date.key.clone(), json!(time.from.to_string()));
    }
    record(block, calendar, time.from, values)
}

fn slot_value(
    s: &mut Sentence,
    vocabulary: &Vocabulary,
    calendar: &dyn Calendar,
) -> Option<Intent> {
    if !s.has("menu") {
        return None;
    }
    for block in &vocabulary.blocks {
        let Shape::Slots { field, slots } = &block.shape else {
            continue;
        };
        let Some(slot) = slots
            .iter()
            .find(|x| s.has(&x.key) || s.has(&x.label.to_lowercase()))
        else {
            continue;
        };
        s.take("menu");
        if !s.take(&slot.label.to_lowercase()) {
            s.take(&slot.key);
        }
        let time = when(s, vocabulary.today, calendar);
        let text = s.rest(&["catat", "isi", "untuk", "adalah"]);
        if text.is_empty() {
            return Some(Intent::Unknown);
        }
        return Some(Intent::SetValue {
            block: block.reference.clone(),
            field: field.clone(),
            item: slot.key.clone(),
            persons: Vec::new(),
            periods: range(calendar, time.from, time.from, Grain::Day)?,
            value: json!(text),
        });
    }
    None
}

fn schedule(s: &mut Sentence, vocabulary: &Vocabulary, calendar: &dyn Calendar) -> Option<Intent> {
    let at = (0..s.words.len()).find(|&i| s.word(i) == "jam")?;
    let time_word = s.word(at + 1).replace('.', ":");
    let (hour, minute) = time_word.split_once(':').unwrap_or((&time_word, "00"));
    let wanted = format!("{:02}:{minute}", hour.parse::<u32>().ok()?);
    let (block, field) = vocabulary.blocks.iter().find_map(|b| match &b.shape {
        Shape::Schedule { field, times } if times.contains(&wanted) => Some((b, field)),
        _ => None,
    })?;
    s.mark(at, 2);
    let time = when(s, vocabulary.today, calendar);
    let Some(who) = who_for(s, vocabulary, block) else {
        return Some(ask_person());
    };
    let text = s.rest(&["jadwalkan", "jadwal", "catat", "tambah", "pukul", "pagi"]);
    if text.is_empty() {
        return Some(Intent::Unknown);
    }
    Some(Intent::SetValue {
        block: block.reference.clone(),
        field: field.clone(),
        item: wanted,
        persons: who,
        periods: range(calendar, time.from, time.from, Grain::Day)?,
        value: json!(text),
    })
}

/// "ayah baca 10 halaman", "listrik sudah lunas".
fn field_value(
    s: &mut Sentence,
    vocabulary: &Vocabulary,
    calendar: &dyn Calendar,
) -> Option<Intent> {
    for block in &vocabulary.blocks {
        let Shape::Values { fields, items } = &block.shape else {
            continue;
        };
        for field in fields {
            let name = field.key.replace('-', " ");
            if !s.has(&name) {
                continue;
            }
            let item = items.iter().find(|i| naming(s, i).is_some());
            if !items.is_empty() && item.is_none() {
                continue;
            }
            let value = match field.kind {
                ColumnKind::Check => json!("done"),
                ColumnKind::Number => {
                    let at = (0..s.words.len())
                        .find(|&i| decimal(s.word(i)).is_some_and(|d| d.1 == 0))?;
                    let value = decimal(s.word(at))?.0;
                    s.mark(at, 1);
                    json!(value)
                }
                _ => continue,
            };
            let time = when(s, vocabulary.today, calendar);
            let Some(who) = who_for(s, vocabulary, block) else {
                return Some(ask_person());
            };
            if time.from > vocabulary.today {
                return Some(refuse("future_date"));
            }
            return Some(Intent::SetValue {
                block: block.reference.clone(),
                field: field.key.clone(),
                item: item.map(|i| i.key.clone()).unwrap_or_default(),
                persons: who,
                periods: range(calendar, time.from, time.from, block.grain)?,
                value,
            });
        }
    }
    None
}

fn query(s: &mut Sentence, vocabulary: &Vocabulary, calendar: &dyn Calendar) -> Option<Intent> {
    if !s.any(&["berapa", "total", "jumlah"]) {
        return None;
    }
    let window = if s.has("minggu ini") {
        Some("period")
    } else if s.has("bulan ini") {
        Some("month")
    } else if s.has("tahun ini") {
        Some("year")
    } else {
        None
    };
    let default = if calendar.season().is_some() {
        "season"
    } else {
        "month"
    };
    if s.any(&["bintang", "poin"]) {
        let block = vocabulary.blocks.iter().find(
            |b| matches!(&b.shape, Shape::Checks { items } if items.iter().any(|i| i.points > 0)),
        )?;
        return Some(Intent::Query {
            op: "points".into(),
            block: block.reference.clone(),
            field: None,
            item: None,
            filter: Map::new(),
            persons: persons(s, vocabulary, block),
            window: window.unwrap_or("period").into(),
        });
    }
    if s.any(&["pengeluaran", "pemasukan", "belanja"]) {
        let block = ledger(vocabulary)?;
        let mut filter = Map::new();
        if has_column(block, "jenis") {
            let kind = if s.has("pemasukan") {
                "masuk"
            } else {
                "keluar"
            };
            filter.insert("jenis".into(), json!(kind));
        }
        return Some(Intent::Query {
            op: "sum".into(),
            block: block.reference.clone(),
            field: money_of(match &block.shape {
                Shape::Table { columns } => columns,
                _ => return None,
            }),
            item: None,
            filter,
            persons: Vec::new(),
            window: window.unwrap_or(default).into(),
        });
    }
    let (block, item, _) = check_target(s, vocabulary)?;
    let who = persons(s, vocabulary, block);
    Some(Intent::Query {
        op: "count".into(),
        block: block.reference.clone(),
        field: None,
        item: Some(item.item.key.clone()),
        filter: Map::new(),
        persons: who,
        window: window.unwrap_or(default).into(),
    })
}

fn open_page(s: &Sentence, vocabulary: &Vocabulary) -> Option<Intent> {
    let rest = s.words.join(" ");
    let wanted = rest
        .strip_prefix("buka halaman ")
        .or_else(|| rest.strip_prefix("buka "))?;
    let found = vocabulary.pages.iter().find(|p| {
        let title = p.label.to_lowercase();
        p.key.replace('-', " ") == wanted || title == wanted
    });
    let found = found.or_else(|| {
        rest.starts_with("buka halaman ").then(|| {
            vocabulary.pages.iter().find(|p| {
                p.label
                    .to_lowercase()
                    .split_whitespace()
                    .any(|w| w == wanted)
            })
        })?
    })?;
    Some(Intent::OpenPage {
        page: found.key.clone(),
    })
}

type Rule = fn(&mut Sentence, &Vocabulary, &dyn Calendar) -> Option<Intent>;

/// What the sentence asks for.
pub fn parse(text: &str, vocabulary: &Vocabulary, calendar: &dyn Calendar) -> Intent {
    let mut s = Sentence::new(text);
    if s.words.first().is_some_and(|w| w == "ingat") {
        let mut words = s.words.get(1..).unwrap_or_default();
        while words
            .first()
            .is_some_and(|w| matches!(w.as_str(), "ya" | "bahwa" | "kalau"))
        {
            words = words.get(1..).unwrap_or_default();
        }
        return if words.is_empty() {
            Intent::Unknown
        } else {
            Intent::Remember {
                content: words.join(" "),
            }
        };
    }
    if let Some(intent) = guard(&s) {
        // A health question about a private number also says where the number is.
        return match (
            intent,
            vocabulary.private_words.iter().find(|(w, _)| s.has(w)),
        ) {
            (Intent::Refuse { reason, page: None }, Some((_, page)))
                if reason == "medical_advice" =>
            {
                Intent::Refuse {
                    reason,
                    page: Some(page.clone()),
                }
            }
            (intent, _) => intent,
        };
    }
    if let Some(intent) = open_page(&s, vocabulary) {
        return intent;
    }
    let has_number = s
        .words
        .iter()
        .any(|w| w.starts_with(|c: char| c.is_ascii_digit()));
    if (has_number || s.any(&["berapa", "normal"]))
        && let Some((_, page)) = vocabulary.private_words.iter().find(|(w, _)| s.has(w))
    {
        return Intent::Refuse {
            reason: "sensitive_block".into(),
            page: Some(page.clone()),
        };
    }
    if let Some(intent) = query(&mut s, vocabulary, calendar) {
        return intent;
    }
    if let Some(amount) = money(&mut s) {
        return money_record(&mut s, amount, vocabulary, calendar).unwrap_or(Intent::Unknown);
    }
    let steps: [Rule; 5] = [slot_value, table_record, schedule, field_value, checks];
    for step in steps {
        // Each rule starts from an untouched sentence.
        s.used.fill(false);
        if let Some(intent) = step(&mut s, vocabulary, calendar) {
            return intent;
        }
    }
    Intent::Unknown
}
