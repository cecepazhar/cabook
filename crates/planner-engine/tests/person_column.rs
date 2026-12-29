//! A table without a person selector still counts per person through its person column.

use edition_format::{FieldType, RawEdition, Source, parse_and_validate};
use planner_engine::aggregate::{Book, Record, Scope, Value};
use planner_engine::{Hijri, PeriodKey};
use serde_json::json;
use std::path::Path;

fn read(dir: &Path, prefix: &str, out: &mut RawEdition) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_str().unwrap());
        if path.is_dir() {
            read(&path, &format!("{name}/"), out);
        } else {
            out.insert(name, std::fs::read(path).unwrap());
        }
    }
}

#[test]
fn a_row_belongs_to_the_person_chosen_in_it() {
    let mut raw = RawEdition::new();
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editions/contoh"),
        "",
        &mut raw,
    );
    let mut edition = parse_and_validate(&raw).unwrap();
    let spending = edition
        .pages
        .get_mut("hari")
        .unwrap()
        .blocks
        .iter_mut()
        .find(|b| b.id == "belanja")
        .unwrap();
    for column in spending.columns.iter_mut().flatten() {
        if column.key == "uraian" {
            column.kind = FieldType::Person;
        }
    }
    let hijri = Hijri::bundled();
    let mut book = Book::new(&edition, &hijri);
    let day = PeriodKey::parse("D:2027-01-12").unwrap();
    for (id, who, price) in [("a", "ibu", 1000), ("b", "ayah", 500), ("c", "ibu", 20)] {
        book.records.push(Record {
            id: id.into(),
            block: "hari.belanja".into(),
            period: day,
            person: String::new(),
            values: [("uraian", json!(who)), ("harga", json!(price))]
                .into_iter()
                .map(|(k, v)| (k.to_string(), Value::from_json(&v).unwrap()))
                .collect(),
            updated_at: 0,
        });
    }
    let source: Source = serde_json::from_value(json!({
        "op": "sum", "block": "hari.belanja", "field": "harga", "window": "period",
        "person": "each"
    }))
    .unwrap();
    for (person, expected) in [("ibu", "1020"), ("ayah", "500")] {
        let scope = Scope {
            period: day,
            person,
            row: None,
        };
        let total = book
            .source(&source, "hari.belanja", scope)
            .and_then(|v| v.number());
        assert_eq!(
            total.map(|n| n.to_string()).as_deref(),
            Some(expected),
            "{person}"
        );
    }
}
