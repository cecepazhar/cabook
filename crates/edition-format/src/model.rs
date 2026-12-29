//! Types equal to `skema/*.schema.json`. Unknown keys are errors.
//! Value constraints (patterns, ranges, required keys per block type) live in `validate`.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// An optional key may be absent, but may not be `null`.
fn some<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// A key that must be present and may be `null`.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

macro_rules! model {
    ($(#[$m:meta])* struct $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $($body)* }
    };
}

macro_rules! words {
    ($name:ident { $($v:ident = $s:literal),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $s)] $v),+ }
        impl $name {
            pub fn as_str(self) -> &'static str { match self { $(Self::$v => $s),+ } }
        }
    };
}

words!(Period { Book = "book", Season = "season", Year = "year", Quarter = "quarter", Month = "month", Week = "week", Day = "day" });
words!(System { Hijri = "hijri", Gregorian = "gregorian" });
words!(BlockType { People = "people", Text = "text", Fields = "fields", Grid = "grid", Table = "table", Goal = "goal", Schedule = "schedule", Calendar = "calendar", Chart = "chart", Summary = "summary", Reading = "reading", Calculator = "calculator" });
words!(FieldType { Check = "check", Number = "number", Money = "money", Percent = "percent", Text = "text", Longtext = "longtext", Date = "date", Time = "time", Choice = "choice", Multi = "multi", Rating = "rating", Person = "person", Ref = "ref" });
words!(Op { Sum = "sum", Count = "count", CountRows = "count_rows", Avg = "avg", Last = "last", Min = "min", Max = "max", Streak = "streak", Points = "points", Expr = "expr", Row = "row", Calc = "calc" });
words!(Window { Period = "period", Month = "month", Quarter = "quarter", Year = "year", Season = "season", Book = "book" });
words!(PersonScope { All = "*", Each = "each", Current = "current" });
words!(Available { Day = "day", Eve = "eve", Anytime = "anytime" });
words!(Ai { Write = "write", Read = "read", None = "none" });
words!(Format { Money = "money", Number = "number", Percent = "percent" });
words!(Accent { Violet = "violet", Sky = "sky", Emerald = "emerald", Amber = "amber", Rose = "rose", Cyan = "cyan", Indigo = "indigo", Teal = "teal", Orange = "orange", Pink = "pink" });
words!(Paper { A4 = "A4", A5 = "A5", B5 = "B5" });
words!(Orientation { Portrait = "portrait", Landscape = "landscape" });
words!(ChartKind { Line = "line", Bar = "bar" });
words!(Bucket { Day = "day", Week = "week", Month = "month", Quarter = "quarter", Year = "year", Season = "season", RecordDate = "record_date" });
words!(Select { ByDay = "by_day", All = "all" });
words!(AxisFrom { List = "list", People = "people", Days = "days", Single = "single", Fields = "fields" });
words!(TotalOp { Sum = "sum", Count = "count", Avg = "avg" });
words!(ContentKind { Kisah = "kisah", Kajian = "kajian", Doa = "doa", Tips = "tips" });
words!(RefType { Quran = "quran", Hadith = "hadith", Book = "book", Note = "note" });
words!(Status { Draft = "draft", Approved = "approved", Rejected = "rejected" });
words!(DefaultFrom { PeopleCount = "people_count" });

model!(
    struct Text {
        pub id: String,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub en: Option<String>,
    }
);

model!(
    struct Keyed {
        pub key: String,
        pub label: Text,
    }
);

model!(
    struct Calendar {
        pub system: System,
        pub from: i32,
        pub to: i32,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub season_month: Option<u8>,
    }
);

model!(
    struct People {
        pub enabled: bool,
        pub roles: Vec<Keyed>,
    }
);
model!(
    struct Section {
        pub key: String,
        pub title: Text,
        pub pages: Vec<String>,
    }
);
model!(
    struct Hana {
        pub greeting: Text,
        pub suggestions: Vec<Text>,
    }
);

model!(
    struct Manifest {
        #[serde(
            rename = "$schema",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub schema: Option<String>,
        pub format: String,
        pub key: String,
        pub version: String,
        pub min_engine: u32,
        pub sku: String,
        pub title: Text,
        pub subtitle: Text,
        pub accent: Accent,
        pub calendar: Calendar,
        pub people: People,
        pub content_review_required: bool,
        pub contents: Vec<String>,
        /// Summary blocks of book pages, as `page.block`, that Today shows while no day of the
        /// calendar is current, such as between two fasting months.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub today_off_season: Vec<String>,
        pub sections: Vec<Section>,
        pub hana: Hana,
    }
);

model!(
    struct StateDef {
        pub key: String,
        pub label: Text,
        pub counts: bool,
    }
);

model!(
    struct Item {
        pub key: String,
        pub label: Text,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub points: Option<u32>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub available: Option<Available>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub states: Option<Vec<StateDef>>,
    }
);

model!(
    struct List {
        pub title: Text,
        pub extensible: bool,
        pub items: Vec<Item>,
    }
);

model!(
    struct Lists {
        #[serde(
            rename = "$schema",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub schema: Option<String>,
        pub lists: BTreeMap<String, List>,
    }
);

model!(
    struct Condition {
        pub field: String,
        pub eq: Value,
    }
);

model!(
    struct Source {
        pub op: Op,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub block: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub field: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub window: Option<Window>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub item: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub person: Option<PersonScope>,
        #[serde(
            rename = "where",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub filter: Option<Vec<Condition>>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub expr: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub vars: Option<BTreeMap<String, Source>>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub output: Option<String>,
    }
);

model!(
    struct ShowIf {
        pub field: String,
        pub eq: String,
    }
);

model!(
    struct Field {
        pub key: String,
        pub label: Text,
        #[serde(rename = "type")]
        pub kind: FieldType,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub required: Option<bool>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub unit: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub min: Option<serde_json::Number>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub max: Option<serde_json::Number>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub decimals: Option<u8>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub default: Option<Value>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub default_from: Option<DefaultFrom>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub options: Option<Vec<Keyed>>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub options_from: Option<String>,
        #[serde(
            rename = "ref",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub target: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub ref_label: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub roles: Option<Vec<String>>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub computed: Option<Source>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub show_if: Option<ShowIf>,
    }
);

model!(
    struct Axis {
        pub from: AxisFrom,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub list: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub roles: Option<Vec<String>>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub range: Option<[u8; 2]>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub fields: Option<Vec<Field>>,
    }
);

model!(
    struct Total {
        pub column: String,
        pub op: TotalOp,
    }
);

model!(
    struct Mark {
        pub label: Text,
        pub block: String,
        pub date_field: String,
        pub title_field: String,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub repeat_field: Option<String>,
    }
);

model!(
    struct Series {
        pub label: Text,
        pub source: Source,
    }
);
model!(
    struct Tile {
        pub label: Text,
        pub format: Format,
        pub source: Source,
    }
);

model!(
    struct Output {
        pub key: String,
        pub label: Text,
        pub format: Format,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub unit: Option<String>,
        pub formula: String,
    }
);

macro_rules! block {
    ($($(#[$a:meta])* $name:ident : $ty:ty,)*) => {
        model!(struct Block {
            pub id: String,
            #[serde(rename = "type")]
            pub kind: BlockType,
            $($(#[$a])* #[serde(default, deserialize_with = "some", skip_serializing_if = "Option::is_none")] pub $name: Option<$ty>,)*
            #[serde(rename = "kind", default, deserialize_with = "some", skip_serializing_if = "Option::is_none")]
            pub chart_kind: Option<ChartKind>,
        });
        impl Block {
            /// Names of the optional keys that are present.
            pub fn present_keys(&self) -> Vec<&'static str> {
                let mut out = Vec::new();
                $(if self.$name.is_some() { out.push(stringify!($name)); })*
                if self.chart_kind.is_some() { out.push("kind"); }
                out
            }
        }
    };
}

block! {
    title: Text,
    help: Text,
    per_person: bool,
    person_roles: Vec<String>,
    ai: Ai,
    sensitive: bool,
    body: Text,
    fields: Vec<Field>,
    rows: Axis,
    cols: Axis,
    cell: Field,
    view_of: String,
    item: String,
    columns: Vec<Field>,
    totals: Vec<Total>,
    target: Source,
    progress: Source,
    unit: Text,
    format: Format,
    start: String,
    end: String,
    step_minutes: u8,
    show_hijri: bool,
    marks: Vec<Mark>,
    x: Bucket,
    date_field: String,
    series: Vec<Series>,
    tiles: Vec<Tile>,
    content: String,
    select: Select,
    inputs: Vec<Field>,
    outputs: Vec<Output>,
    note: Text,
}

model!(
    struct PrintSpec {
        pub papers: Vec<Paper>,
        pub orientation: Orientation,
        pub blank: bool,
    }
);

model!(
    struct Page {
        #[serde(
            rename = "$schema",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub schema: Option<String>,
        pub key: String,
        pub period: Period,
        pub title: Text,
        pub blocks: Vec<Block>,
        pub print: PrintSpec,
    }
);

model!(
    struct Reference {
        #[serde(rename = "type")]
        pub kind: RefType,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub surah: Option<u16>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub ayah: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub text: Option<String>,
    }
);

model!(
    struct ContentItem {
        pub key: String,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub day: Option<u8>,
        pub kind: ContentKind,
        pub title: Text,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub arabic: Option<String>,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub latin: Option<String>,
        pub body: Text,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub question: Option<Text>,
        pub refs: Vec<Reference>,
        pub status: Status,
        #[serde(deserialize_with = "nullable")]
        pub reviewed_by: Option<String>,
        #[serde(deserialize_with = "nullable")]
        pub reviewed_at: Option<String>,
    }
);

model!(
    struct ContentSet {
        #[serde(
            rename = "$schema",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub schema: Option<String>,
        pub key: String,
        pub title: Text,
        pub review_required: bool,
        pub items: Vec<ContentItem>,
    }
);

model!(
    struct SamplePerson {
        pub key: String,
        pub name: String,
        pub role: String,
    }
);

model!(
    struct SampleEntry {
        pub block: String,
        pub period: String,
        pub person: String,
        pub item: String,
        pub field: String,
        pub value: Value,
    }
);

model!(
    struct SampleRecord {
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub id: Option<String>,
        pub block: String,
        pub period: String,
        #[serde(
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub person: Option<String>,
        pub values: serde_json::Map<String, Value>,
    }
);

model!(
    struct Sample {
        #[serde(
            rename = "$schema",
            default,
            deserialize_with = "some",
            skip_serializing_if = "Option::is_none"
        )]
        pub schema: Option<String>,
        pub today: String,
        pub people: Vec<SamplePerson>,
        pub entries: Vec<SampleEntry>,
        pub records: Vec<SampleRecord>,
    }
);
