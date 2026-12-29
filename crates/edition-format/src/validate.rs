//! Structure checks (equal to `skema/`) and semantic checks (port of `alat/validasi_edisi.py`).

use crate::expr;
use crate::model::*;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// The source files of an edition, keyed by relative path with `/` separators.
pub type RawEdition = BTreeMap<String, Vec<u8>>;

#[derive(Debug, Clone)]
pub struct Edition {
    pub manifest: Manifest,
    pub lists: Lists,
    pub pages: BTreeMap<String, Page>,
    pub content: BTreeMap<String, ContentSet>,
    pub sample: Sample,
}

#[derive(Default)]
struct Issues(Vec<Issue>);

impl Issues {
    fn bad(&mut self, path: &str, message: impl Into<String>) {
        self.0.push(Issue {
            path: path.to_string(),
            message: message.into(),
        });
    }
}

pub fn parse_and_validate(raw: &RawEdition) -> Result<Edition, Vec<Issue>> {
    let mut iss = Issues::default();
    let manifest: Option<Manifest> = file(raw, "edition.json", &mut iss);
    let lists: Option<Lists> = file(raw, "lists.json", &mut iss);
    let sample: Option<Sample> = file(raw, "sample.json", &mut iss);
    let mut pages = BTreeMap::new();
    let mut content = BTreeMap::new();
    for path in raw.keys() {
        let stem = |dir: &str| {
            path.strip_prefix(dir)
                .and_then(|p| p.strip_suffix(".json"))
                .filter(|p| !p.contains('/'))
                .map(str::to_string)
        };
        if let Some(k) = stem("pages/") {
            if let Some(p) = file::<Page>(raw, path, &mut iss) {
                pages.insert(k, p);
            }
        } else if let Some(k) = stem("content/")
            && let Some(c) = file::<ContentSet>(raw, path, &mut iss)
        {
            content.insert(k, c);
        }
    }
    let (Some(manifest), Some(lists), Some(sample)) = (manifest, lists, sample) else {
        return Err(iss.0);
    };
    let ed = Edition {
        manifest,
        lists,
        pages,
        content,
        sample,
    };
    structure(&ed, &mut iss);
    if iss.0.is_empty() {
        semantics(&ed, &mut iss);
    }
    if iss.0.is_empty() { Ok(ed) } else { Err(iss.0) }
}

fn file<T: DeserializeOwned>(raw: &RawEdition, path: &str, iss: &mut Issues) -> Option<T> {
    let Some(bytes) = raw.get(path) else {
        iss.bad(path, "file is missing");
        return None;
    };
    serde_json::from_slice(bytes)
        .map_err(|e| iss.bad(path, format!("schema: {e}")))
        .ok()
}

// ---------------------------------------------------------------- structure

fn is_slug(s: &str) -> bool {
    s.len() <= 40
        && s.split('-').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn is_ref(s: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    s.split_once('.').is_some_and(|(a, b)| part(a) && part(b))
}

/// `#` in the mask is one ASCII digit, every other byte must be equal.
fn mask(s: &str, m: &str) -> bool {
    s.len() == m.len()
        && s.bytes().zip(m.bytes()).all(|(c, p)| {
            if p == b'#' {
                c.is_ascii_digit()
            } else {
                c == p
            }
        })
}

fn is_period_key(s: &str) -> bool {
    s == "B"
        || [
            "Y:####",
            "Q:####-#",
            "M:####-##",
            "W:####-##",
            "D:####-##-##",
            "H:####-##",
            "H:####-##-##",
        ]
        .iter()
        .any(|m| mask(s, m) && (!s.starts_with("Q:") || matches!(s.as_bytes()[7], b'1'..=b'4')))
}

fn is_clock(s: &str) -> bool {
    mask(s, "##:##")
        && matches!(s.as_bytes()[0], b'0'..=b'2')
        && matches!(s.as_bytes()[3], b'0'..=b'5')
}

struct S<'a> {
    iss: &'a mut Issues,
    path: String,
}

impl S<'_> {
    fn bad(&mut self, m: impl Into<String>) {
        self.iss.bad(&self.path, format!("schema: {}", m.into()));
    }
    fn need(&mut self, ok: bool, m: impl FnOnce() -> String) {
        if !ok {
            self.bad(m());
        }
    }
    fn slug(&mut self, s: &str) {
        self.need(is_slug(s), || format!("invalid key {s:?}"));
    }
    fn text(&mut self, t: &Text) {
        self.need(!t.id.is_empty() && t.en.as_deref() != Some(""), || {
            "empty text".into()
        });
    }
    fn keyed(&mut self, k: &Keyed) {
        self.slug(&k.key);
        self.text(&k.label);
    }
    fn source(&mut self, s: &Source, depth: usize) {
        if depth > 8 {
            return self.bad("source is nested too deeply");
        }
        let has = [
            ("block", s.block.is_some()),
            ("field", s.field.is_some()),
            ("window", s.window.is_some()),
            ("item", s.item.is_some()),
            ("person", s.person.is_some()),
            ("where", s.filter.is_some()),
            ("expr", s.expr.is_some()),
            ("vars", s.vars.is_some()),
            ("output", s.output.is_some()),
        ];
        let (need, allow): (&[&str], &[&str]) = match s.op {
            Op::Expr => (&["expr", "vars"], &[]),
            Op::Row => (&["field"], &[]),
            Op::Calc => (&["block", "output"], &[]),
            _ => (&["block", "window"], &["field", "item", "person", "where"]),
        };
        for (name, present) in has {
            if need.contains(&name) && !present {
                self.bad(format!("source {}: {name} is required", s.op.as_str()));
            } else if present && !need.contains(&name) && !allow.contains(&name) {
                self.bad(format!("source {}: {name} is not allowed", s.op.as_str()));
            }
        }
        if let Some(b) = &s.block {
            self.need(is_ref(b), || format!("invalid block reference {b:?}"));
        }
        for k in [&s.field, &s.output].into_iter().flatten() {
            self.slug(k);
        }
        for c in s.filter.iter().flatten() {
            self.slug(&c.field);
            self.need(c.eq.is_string() || c.eq.is_number(), || {
                "where.eq must be text or number".into()
            });
        }
        if let Some(e) = &s.expr {
            self.need(e.chars().count() <= expr::MAX_LEN, || {
                "expr is too long".into()
            });
        }
        for v in s.vars.iter().flat_map(|v| v.values()) {
            self.source(v, depth + 1);
        }
    }
    fn field(&mut self, f: &Field) {
        self.slug(&f.key);
        self.text(&f.label);
        self.need(f.decimals.is_none_or(|d| d <= 3), || {
            "decimals above 3".into()
        });
        if let Some(o) = &f.options {
            self.need(!o.is_empty(), || "options is empty".into());
            o.iter().for_each(|k| self.keyed(k));
        }
        for k in f
            .options_from
            .iter()
            .chain(&f.ref_label)
            .chain(f.roles.iter().flatten())
        {
            self.slug(k);
        }
        if let Some(r) = &f.target {
            self.need(is_ref(r), || format!("invalid ref {r:?}"));
        }
        if let Some(c) = &f.computed {
            self.source(c, 0);
        }
        if let Some(s) = &f.show_if {
            self.slug(&s.field);
        }
    }
    fn fields(&mut self, f: &[Field]) {
        self.need(!f.is_empty(), || "fields is empty".into());
        f.iter().for_each(|f| self.field(f));
    }
    fn axis(&mut self, a: &Axis) {
        let has = [
            ("list", a.list.is_some()),
            ("roles", a.roles.is_some()),
            ("range", a.range.is_some()),
            ("fields", a.fields.is_some()),
        ];
        let (need, allow): (&str, &str) = match a.from {
            AxisFrom::List => ("list", ""),
            AxisFrom::People => ("", "roles"),
            AxisFrom::Days => ("", "range"),
            AxisFrom::Single => ("", ""),
            AxisFrom::Fields => ("fields", ""),
        };
        for (name, present) in has {
            if name == need && !present {
                self.bad(format!("axis: {name} is required"));
            } else if present && name != need && name != allow {
                self.bad(format!("axis: {name} is not allowed"));
            }
        }
        for k in a.list.iter().chain(a.roles.iter().flatten()) {
            self.slug(k);
        }
        if let Some([lo, hi]) = a.range {
            self.need(lo >= 1 && hi <= 31, || "range outside 1..31".into());
        }
        if let Some(f) = &a.fields {
            self.fields(f);
        }
    }
    fn block(&mut self, b: &Block) {
        const COMMON: [&str; 6] = [
            "title",
            "help",
            "per_person",
            "person_roles",
            "ai",
            "sensitive",
        ];
        let (need, allow): (&[&str], &[&str]) = match b.kind {
            BlockType::People => (&[], &[]),
            BlockType::Text => (&["body"], &[]),
            BlockType::Fields => (&["fields"], &[]),
            BlockType::Grid => (&[], &["rows", "cols", "cell", "view_of", "item"]),
            BlockType::Table => (&["columns"], &["totals"]),
            BlockType::Goal => (&["target", "progress"], &["unit", "format"]),
            BlockType::Schedule => (&["start", "end", "step_minutes", "fields"], &[]),
            BlockType::Calendar => (&["marks"], &["show_hijri"]),
            BlockType::Chart => (&["kind", "x", "series"], &["date_field"]),
            BlockType::Summary => (&["tiles"], &[]),
            BlockType::Reading => (&["content", "select"], &[]),
            BlockType::Calculator => (&["inputs", "outputs"], &["note"]),
        };
        let present = b.present_keys();
        for k in need.iter().chain(&["title"]) {
            self.need(present.contains(k), || {
                format!("{}: {k} is required", b.kind.as_str())
            });
        }
        for k in &present {
            self.need(
                COMMON.contains(k) || need.contains(k) || allow.contains(k),
                || format!("{}: {k} is not allowed", b.kind.as_str()),
            );
        }
        if b.kind == BlockType::Grid {
            self.need(
                b.view_of.is_some() || (b.rows.is_some() && b.cols.is_some()),
                || "grid needs rows and cols, or view_of".into(),
            );
        }
        self.slug(&b.id);
        for t in [&b.title, &b.help, &b.body, &b.note].into_iter().flatten() {
            self.text(t);
        }
        if let Some(t) = &b.unit {
            self.text(t);
        }
        b.person_roles.iter().flatten().for_each(|r| self.slug(r));
        for k in [&b.item, &b.date_field, &b.content].into_iter().flatten() {
            self.slug(k);
        }
        if let Some(v) = &b.view_of {
            self.need(is_ref(v), || "invalid view_of".into());
        }
        if let Some(f) = &b.fields {
            self.fields(f);
        }
        for a in [&b.rows, &b.cols].into_iter().flatten() {
            self.axis(a);
        }
        if let Some(c) = &b.cell {
            self.field(c);
        }
        if let Some(c) = &b.columns {
            self.fields(c);
        }
        b.totals.iter().flatten().for_each(|t| self.slug(&t.column));
        for s in [&b.target, &b.progress].into_iter().flatten() {
            self.source(s, 0);
        }
        self.need(
            b.format != Some(Format::Percent) || b.kind != BlockType::Goal,
            || "goal format must be money or number".into(),
        );
        for t in [&b.start, &b.end].into_iter().flatten() {
            self.need(is_clock(t), || format!("invalid time {t:?}"));
        }
        self.need(
            b.step_minutes.is_none_or(|m| [15, 30, 60].contains(&m)),
            || "step_minutes must be 15, 30 or 60".into(),
        );
        for m in b.marks.iter().flatten() {
            self.text(&m.label);
            self.need(is_ref(&m.block), || "invalid mark block".into());
            self.slug(&m.date_field);
            self.slug(&m.title_field);
            m.repeat_field.iter().for_each(|k| self.slug(k));
        }
        if let Some(s) = &b.series {
            self.need((1..=4).contains(&s.len()), || {
                "series needs 1 to 4 entries".into()
            });
            for s in s {
                self.text(&s.label);
                self.source(&s.source, 0);
            }
        }
        if let Some(t) = &b.tiles {
            self.need(!t.is_empty(), || "tiles is empty".into());
            for t in t {
                self.text(&t.label);
                self.source(&t.source, 0);
            }
        }
        if let Some(i) = &b.inputs {
            self.fields(i);
        }
        if let Some(o) = &b.outputs {
            self.need(!o.is_empty(), || "outputs is empty".into());
            for o in o {
                self.slug(&o.key);
                self.text(&o.label);
                self.need(o.formula.chars().count() <= expr::MAX_LEN, || {
                    "formula is too long".into()
                });
            }
        }
    }
}

fn structure(e: &Edition, iss: &mut Issues) {
    let m = &e.manifest;
    let mut s = S {
        iss,
        path: "edition.json".into(),
    };
    s.need(m.format == "cabook.edition/1", || "unknown format".into());
    s.slug(&m.key);
    let parts: Vec<&str> = m.version.split('.').collect();
    s.need(
        parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
        || "invalid version".into(),
    );
    s.need(m.min_engine >= 1, || "min_engine below 1".into());
    s.need(
        (4..=20).contains(&m.sku.len())
            && m.sku
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
        || "invalid sku".into(),
    );
    s.text(&m.title);
    s.text(&m.subtitle);
    let month_ok = match m.calendar.system {
        System::Hijri => m
            .calendar
            .season_month
            .is_some_and(|x| (1..=12).contains(&x)),
        System::Gregorian => m.calendar.season_month.is_none(),
    };
    s.need(month_ok, || {
        "calendar: season_month does not fit the system".into()
    });
    m.people.roles.iter().for_each(|r| s.keyed(r));
    m.contents.iter().for_each(|c| s.slug(c));
    s.need(!m.sections.is_empty(), || "sections is empty".into());
    for sec in &m.sections {
        s.slug(&sec.key);
        s.text(&sec.title);
        s.need(!sec.pages.is_empty(), || "section without pages".into());
        sec.pages.iter().for_each(|p| s.slug(p));
    }
    s.text(&m.hana.greeting);
    s.need(m.hana.suggestions.len() <= 5, || {
        "more than 5 suggestions".into()
    });
    m.hana.suggestions.iter().for_each(|t| s.text(t));

    s.path = "lists.json".into();
    for list in e.lists.lists.values() {
        s.text(&list.title);
        for i in &list.items {
            s.slug(&i.key);
            s.text(&i.label);
            s.need(i.points.is_none_or(|p| p <= 100), || {
                "points above 100".into()
            });
            if let Some(states) = &i.states {
                s.need(!states.is_empty(), || "states is empty".into());
                for st in states {
                    s.slug(&st.key);
                    s.text(&st.label);
                }
            }
        }
    }

    for (k, p) in &e.pages {
        s.path = format!("pages/{k}.json");
        s.slug(&p.key);
        s.text(&p.title);
        s.need(!p.blocks.is_empty(), || "page without blocks".into());
        s.need(!p.print.papers.is_empty(), || "papers is empty".into());
        for b in &p.blocks {
            s.path = format!("pages/{k}.json#{}", b.id);
            s.block(b);
        }
    }

    for (k, c) in &e.content {
        s.path = format!("content/{k}.json");
        s.slug(&c.key);
        s.text(&c.title);
        s.need(!c.items.is_empty(), || "content without items".into());
        for i in &c.items {
            s.slug(&i.key);
            s.text(&i.title);
            s.text(&i.body);
            i.question.iter().for_each(|q| s.text(q));
            s.need(i.day.is_none_or(|d| (1..=30).contains(&d)), || {
                "day outside 1..30".into()
            });
            s.need(!i.refs.is_empty(), || format!("{}: refs is empty", i.key));
            for r in &i.refs {
                let ok = match r.kind {
                    RefType::Quran => {
                        r.text.is_none()
                            && r.surah.is_some_and(|x| (1..=114).contains(&x))
                            && r.ayah.as_deref().is_some_and(|a| {
                                let mut p = a.split('-');
                                p.clone().count() <= 2
                                    && p.all(|n| {
                                        (1..=3).contains(&n.len())
                                            && n.bytes().all(|b| b.is_ascii_digit())
                                    })
                            })
                    }
                    _ => {
                        r.surah.is_none()
                            && r.ayah.is_none()
                            && r.text.as_deref().is_some_and(|t| t.chars().count() >= 3)
                    }
                };
                s.need(ok, || format!("{}: wrong ref", i.key));
            }
        }
    }

    s.path = "sample.json".into();
    let x = &e.sample;
    s.need(mask(&x.today, "####-##-##"), || {
        "today is not a date".into()
    });
    for p in &x.people {
        s.slug(&p.key);
        s.slug(&p.role);
    }
    for en in &x.entries {
        s.need(is_ref(&en.block), || "invalid block reference".into());
        s.need(is_period_key(&en.period), || {
            format!("malformed period key {:?}", en.period)
        });
        s.slug(&en.field);
        s.need(
            en.value.is_string() || en.value.is_number() || en.value.is_array(),
            || "invalid value".into(),
        );
    }
    for r in &x.records {
        s.need(is_ref(&r.block), || "invalid block reference".into());
        s.need(is_period_key(&r.period), || {
            format!("malformed period key {:?}", r.period)
        });
    }
}

// ---------------------------------------------------------------- semantics

type FieldMap<'a> = BTreeMap<&'a str, &'a Field>;

struct C<'a> {
    e: &'a Edition,
    blocks: BTreeMap<String, (&'a Block, &'a Page)>,
    allowed: &'static [Period],
    iss: &'a mut Issues,
}

fn order(p: &str) -> usize {
    ["day", "week", "month", "quarter", "year", "season", "book"]
        .iter()
        .position(|x| *x == p)
        .unwrap_or(0)
}

impl<'a> C<'a> {
    fn fields_of(&self, block: &str) -> FieldMap<'a> {
        let mut out = FieldMap::new();
        let Some(&(mut b, _)) = self.blocks.get(block) else {
            return out;
        };
        if let Some(v) = &b.view_of {
            match self.blocks.get(v) {
                Some(&(t, _)) if t.view_of.is_none() => b = t,
                _ => return out,
            }
        }
        let mut add = |list: &'a [Field]| {
            for f in list {
                out.insert(f.key.as_str(), f);
            }
        };
        match b.kind {
            BlockType::Fields | BlockType::Schedule => add(b.fields.as_deref().unwrap_or_default()),
            BlockType::Table => add(b.columns.as_deref().unwrap_or_default()),
            BlockType::Calculator => add(b.inputs.as_deref().unwrap_or_default()),
            BlockType::Grid => {
                for a in [&b.rows, &b.cols].into_iter().flatten() {
                    add(a.fields.as_deref().unwrap_or_default());
                }
                add(b.cell.as_slice());
            }
            _ => {}
        }
        out
    }

    fn source(&mut self, w: &str, s: &'a Source, row: Option<&FieldMap<'a>>, per_person: bool) {
        if s.op == Op::Expr {
            let (Some(text), Some(vars)) = (&s.expr, &s.vars) else {
                return;
            };
            match expr::parse(text) {
                Err(e) => return self.iss.bad(w, e),
                Ok((_, names)) => {
                    let have: BTreeSet<String> = vars.keys().cloned().collect();
                    if names != have {
                        self.iss.bad(
                            w,
                            format!("formula variables {names:?} differ from vars {have:?}"),
                        );
                    }
                }
            }
            for v in vars.values() {
                self.source(w, v, row, per_person);
            }
            return;
        }
        if s.op == Op::Row {
            let field = s.field.as_deref().unwrap_or_default();
            if !row.is_some_and(|r| r.contains_key(field)) {
                self.iss.bad(w, format!("row.{field} does not exist"));
            }
            return;
        }
        let name = s.block.as_deref().unwrap_or_default();
        let Some(&(b, source_page)) = self.blocks.get(name) else {
            return self.iss.bad(w, format!("block {name} does not exist"));
        };
        if s.op == Op::Calc {
            let out = s.output.as_deref().unwrap_or_default();
            if b.kind != BlockType::Calculator || !b.outputs.iter().flatten().any(|o| o.key == out)
            {
                self.iss.bad(w, format!("calc {name}.{out} does not exist"));
            }
            return;
        }
        if b.view_of.is_some() {
            self.iss.bad(w, "a source may not point at view_of");
        }
        let fs = self.fields_of(name);
        let f = s
            .field
            .as_deref()
            .or(fs.contains_key("v").then_some("v"))
            .unwrap_or_default();
        let shown = s.op.as_str();
        if matches!(s.op, Op::Sum | Op::Avg | Op::Min | Op::Max | Op::Last) {
            let numeric = |k: FieldType| {
                matches!(
                    k,
                    FieldType::Number | FieldType::Money | FieldType::Percent | FieldType::Rating
                )
            };
            if !fs
                .get(f)
                .is_some_and(|x| s.op == Op::Last || numeric(x.kind))
            {
                self.iss.bad(
                    w,
                    format!("field {f} of {name} cannot be used with {shown}"),
                );
            }
        }
        if matches!(s.op, Op::Count | Op::Points | Op::Streak) && !fs.contains_key(f) {
            self.iss
                .bad(w, format!("field {f} does not exist in {name}"));
        }
        if let Some(win) = s.window.filter(|x| *x != Window::Period) {
            if !self.allowed.iter().any(|a| a.as_str() == win.as_str()) {
                self.iss.bad(
                    w,
                    format!("window {} is not used by this calendar", win.as_str()),
                );
            }
            if order(win.as_str()) < order(source_page.period.as_str()) {
                self.iss.bad(
                    w,
                    format!(
                        "window {} is smaller than the period of {name}",
                        win.as_str()
                    ),
                );
            }
        }
        if let Some(it) = s.item.as_deref().filter(|i| *i != "*" && *i != "$row") {
            let found = [&b.rows, &b.cols]
                .into_iter()
                .flatten()
                .filter(|a| a.from == AxisFrom::List)
                .filter_map(|a| self.e.lists.lists.get(a.list.as_deref()?))
                .any(|l| l.items.iter().any(|i| i.key == it));
            if !found {
                self.iss
                    .bad(w, format!("item {it} does not exist in {name}"));
            }
        }
        if s.person == Some(PersonScope::Current) && !per_person {
            self.iss.bad(w, "person=current needs a per_person block");
        }
        for c in s.filter.iter().flatten() {
            let Some(field) = fs.get(c.field.as_str()) else {
                self.iss
                    .bad(w, format!("where.{} does not exist in {name}", c.field));
                continue;
            };
            let Some(eq) = c.eq.as_str().filter(|x| !x.starts_with('$')) else {
                continue;
            };
            if field.kind == FieldType::Choice
                && field
                    .options
                    .as_ref()
                    .is_some_and(|o| !o.iter().any(|k| k.key == eq))
            {
                self.iss.bad(
                    w,
                    format!("where {}={eq} is not one of the choices", c.field),
                );
            }
        }
    }

    fn field(&mut self, w: &str, f: &'a Field, siblings: &FieldMap<'a>) {
        if matches!(f.kind, FieldType::Choice | FieldType::Multi)
            && (f.options.is_some() == f.options_from.is_some())
        {
            self.iss
                .bad(w, format!("{}: give either options or options_from", f.key));
        }
        if let Some(l) = &f.options_from
            && !self.e.lists.lists.contains_key(l)
        {
            self.iss.bad(w, format!("list {l} does not exist"));
        }
        if (f.kind == FieldType::Ref) != f.target.is_some() {
            self.iss.bad(w, format!("{}: ref is incomplete", f.key));
        }
        if f.kind == FieldType::Ref {
            let target = f.target.as_deref().unwrap_or_default();
            let ok = self
                .blocks
                .get(target)
                .is_some_and(|(b, _)| b.kind == BlockType::Table)
                && f.ref_label
                    .as_deref()
                    .is_some_and(|l| self.fields_of(target).contains_key(l));
            if !ok {
                self.iss.bad(w, format!("{}: wrong ref target", f.key));
            }
        }
        if let Some(c) = &f.computed {
            self.source(&format!("{w}.{}", f.key), c, Some(siblings), false);
        }
        if let Some(s) = &f.show_if
            && !siblings.contains_key(s.field.as_str())
        {
            self.iss.bad(w, "show_if points at a missing field");
        }
        if f.kind == FieldType::Rating && !(f.min.is_some() && f.max.is_some()) {
            self.iss
                .bad(w, format!("{}: rating needs min and max", f.key));
        }
        for r in f.roles.iter().flatten() {
            self.role(w, r);
        }
    }

    fn role(&mut self, w: &str, r: &str) {
        if !self.e.manifest.people.roles.iter().any(|x| x.key == r) {
            self.iss.bad(w, format!("role {r} does not exist"));
        }
    }

    fn block(&mut self, w: &str, b: &'a Block, page: Period) {
        let pp = b.per_person.unwrap_or(false);
        let people = self.e.manifest.people.enabled;
        if pp && !people {
            self.iss.bad(w, "per_person needs people.enabled");
        }
        for r in b.person_roles.iter().flatten() {
            self.role(w, r);
        }
        if b.sensitive == Some(true) && b.ai != Some(Ai::None) {
            self.iss.bad(w, "a sensitive block needs ai=none");
        }
        let fs = self.fields_of(w);
        if b.view_of.is_none() {
            for f in fs.values() {
                self.field(w, f, &fs);
            }
        }
        match b.kind {
            BlockType::Grid => self.grid(w, b, page, pp, people),
            BlockType::Table => {
                for t in b.totals.iter().flatten() {
                    if !fs.contains_key(t.column.as_str()) {
                        self.iss
                            .bad(w, format!("total column {} does not exist", t.column));
                    }
                }
            }
            BlockType::Goal => {
                for s in [&b.target, &b.progress].into_iter().flatten() {
                    self.source(w, s, None, pp);
                }
            }
            BlockType::Summary => {
                for t in b.tiles.iter().flatten() {
                    self.source(w, &t.source, None, pp);
                }
            }
            BlockType::Chart => {
                for s in b.series.iter().flatten() {
                    self.source(w, &s.source, None, pp);
                }
                if b.x == Some(Bucket::RecordDate) && b.date_field.is_none() {
                    self.iss.bad(w, "record_date needs date_field");
                }
            }
            BlockType::Calendar => {
                for m in b.marks.iter().flatten() {
                    if !self.blocks.contains_key(&m.block) {
                        self.iss.bad(w, format!("block {} does not exist", m.block));
                        continue;
                    }
                    let target = self.fields_of(&m.block);
                    for k in [
                        Some(&m.date_field),
                        Some(&m.title_field),
                        m.repeat_field.as_ref(),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        if !target.contains_key(k.as_str()) {
                            self.iss.bad(w, format!("mark field {k} does not exist"));
                        }
                    }
                }
            }
            BlockType::Reading => {
                let c = b.content.as_deref().unwrap_or_default();
                if !self.e.content.contains_key(c) {
                    self.iss.bad(w, format!("content {c} does not exist"));
                }
            }
            BlockType::Calculator => {
                for o in b.outputs.iter().flatten() {
                    match expr::parse(&o.formula) {
                        Err(e) => self.iss.bad(w, e),
                        Ok((_, names)) => {
                            for v in names.iter().filter(|v| !fs.contains_key(v.as_str())) {
                                self.iss.bad(w, format!("variable {v} is not an input"));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn grid(&mut self, w: &str, b: &'a Block, page: Period, pp: bool, people: bool) {
        if let Some(v) = &b.view_of {
            if !self
                .blocks
                .get(v)
                .is_some_and(|(t, _)| t.kind == BlockType::Grid && t.view_of.is_none())
            {
                self.iss.bad(w, "view_of must point at an original grid");
            }
        } else if let (Some(r), Some(c)) = (&b.rows, &b.cols) {
            let has_fields = r.from == AxisFrom::Fields || c.from == AxisFrom::Fields;
            if r.from == c.from {
                self.iss.bad(w, "rows and cols are the same");
            }
            if has_fields == b.cell.is_some() {
                self.iss
                    .bad(w, "use cell only when there is no fields axis");
            }
            if pp && (r.from == AxisFrom::People || c.from == AxisFrom::People) {
                self.iss
                    .bad(w, "per_person cannot be used with a people axis");
            }
        }
        for a in [&b.rows, &b.cols].into_iter().flatten() {
            if let Some(l) = &a.list
                && !self.e.lists.lists.contains_key(l)
            {
                self.iss.bad(w, format!("list {l} does not exist"));
            }
            if a.from == AxisFrom::Days
                && matches!(
                    page,
                    Period::Day | Period::Book | Period::Year | Period::Quarter
                )
            {
                self.iss
                    .bad(w, "a days axis is only for week, month, season");
            }
            if a.from == AxisFrom::People && !people {
                self.iss.bad(w, "a people axis needs people.enabled");
            }
        }
    }
}

fn semantics(e: &Edition, iss: &mut Issues) {
    let m = &e.manifest;
    let allowed: &'static [Period] = if m.calendar.system == System::Hijri {
        &[Period::Book, Period::Season, Period::Day]
    } else {
        &[
            Period::Book,
            Period::Year,
            Period::Quarter,
            Period::Month,
            Period::Week,
            Period::Day,
        ]
    };
    if i64::from(m.calendar.to) - i64::from(m.calendar.from) + 1 != 10 {
        iss.bad("edition.json", "the range must be exactly 10 years");
    }
    let listed: Vec<&str> = m
        .sections
        .iter()
        .flat_map(|s| &s.pages)
        .map(String::as_str)
        .collect();
    let listed_set: BTreeSet<&str> = listed.iter().copied().collect();
    if listed.len() != listed_set.len() {
        iss.bad("edition.json", "a page appears twice in sections");
    }
    let page_set: BTreeSet<&str> = e.pages.keys().map(String::as_str).collect();
    for x in listed_set.symmetric_difference(&page_set) {
        iss.bad(
            "edition.json",
            format!("page {x} differs between sections and pages/"),
        );
    }
    for reference in &m.today_off_season {
        let found = reference.split_once('.').is_some_and(|(page, block)| {
            e.pages.get(page).is_some_and(|p| {
                p.period == Period::Book
                    && p.blocks
                        .iter()
                        .any(|b| b.id == block && b.kind == BlockType::Summary)
            })
        });
        if !found {
            iss.bad(
                "edition.json",
                format!("today_off_season: {reference} is not a summary block of a book page"),
            );
        }
    }
    let declared: BTreeSet<&str> = m.contents.iter().map(String::as_str).collect();
    let present: BTreeSet<&str> = e.content.keys().map(String::as_str).collect();
    for x in declared.symmetric_difference(&present) {
        iss.bad("edition.json", format!("content {x} does not match"));
    }
    for (k, l) in &e.lists.lists {
        let set: BTreeSet<&str> = l.items.iter().map(|i| i.key.as_str()).collect();
        if set.len() != l.items.len() {
            iss.bad("lists.json", format!("duplicate key in {k}"));
        }
    }
    let mut blocks = BTreeMap::new();
    for (k, p) in &e.pages {
        let w = format!("pages/{k}.json");
        if &p.key != k {
            iss.bad(&w, "key differs from the file name");
        }
        if !allowed.contains(&p.period) {
            iss.bad(
                &w,
                format!("period {} is not used by this calendar", p.period.as_str()),
            );
        }
        let ids: BTreeSet<&str> = p.blocks.iter().map(|b| b.id.as_str()).collect();
        if ids.len() != p.blocks.len() {
            iss.bad(&w, "duplicate block id");
        }
        for b in &p.blocks {
            blocks.insert(format!("{k}.{}", b.id), (b, p));
        }
    }
    let mut c = C {
        e,
        blocks,
        allowed,
        iss,
    };
    let all: Vec<(String, &Block, Period)> = c
        .blocks
        .iter()
        .map(|(k, (b, p))| (k.clone(), *b, p.period))
        .collect();
    for (w, b, period) in all {
        c.block(&w, b, period);
    }
    for (k, set) in &e.content {
        let days: Vec<u8> = set.items.iter().filter_map(|i| i.day).collect();
        if days.iter().collect::<BTreeSet<_>>().len() != days.len() {
            c.iss.bad(&format!("content/{k}"), "duplicate day");
        }
        for i in &set.items {
            let filled = |v: &Option<String>| v.as_deref().is_some_and(|s| !s.is_empty());
            if i.status == Status::Approved && !(filled(&i.reviewed_by) && filled(&i.reviewed_at)) {
                c.iss.bad(
                    &format!("content/{k}/{}", i.key),
                    "approved without reviewer name and date",
                );
            }
        }
    }
    let people: BTreeSet<&str> = e.sample.people.iter().map(|p| p.key.as_str()).collect();
    for (n, x) in e.sample.entries.iter().enumerate() {
        let w = format!("sample.entries[{n}]");
        let fs = c.fields_of(&x.block);
        match fs.get(x.field.as_str()) {
            None => c.iss.bad(&w, "block or field does not exist"),
            Some(_) if !x.person.is_empty() && !people.contains(x.person.as_str()) => {
                c.iss.bad(&w, "person does not exist")
            }
            Some(f) if f.computed.is_some() => c.iss.bad(&w, "a computed field may not be filled"),
            Some(_) => {}
        }
    }
    for (n, r) in e.sample.records.iter().enumerate() {
        let w = format!("sample.records[{n}]");
        if !c.blocks.contains_key(&r.block) {
            c.iss.bad(&w, "block does not exist");
            continue;
        }
        let fs = c.fields_of(&r.block);
        for v in r.values.keys().filter(|v| !fs.contains_key(v.as_str())) {
            c.iss.bad(&w, format!("column {v} does not exist"));
        }
        for f in fs.values().filter(|f| f.required == Some(true)) {
            if !r.values.contains_key(&f.key) {
                c.iss.bad(&w, format!("required column {} is empty", f.key));
            }
        }
    }
}
