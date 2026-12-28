//! Sentences Hana must understand without AI. The same runner reads the private cases of the
//! paid editions: set HANA_CASES to their file and CABOOK_EDITIONS_DIR to their folder.

use caf_core::cabook::catalog::read_source;
use caf_core::cabook::hana_bridge::understand_sample;
use edition_format::parse_and_validate;
use serde_json::{Value, json};
use std::path::PathBuf;

/// Whether everything the case expects is in the answer. Numbers compare as their text.
fn matches(expected: &Value, got: &Value) -> bool {
    match (expected, got) {
        (Value::Object(e), Value::Object(g)) => e.iter().all(|(k, v)| {
            let empty =
                v.as_array().is_some_and(Vec::is_empty) || v == &json!(0) || v == &json!("");
            let exact = k == "values" || k == "partial";
            g.get(k).map_or(empty, |x| {
                matches(v, x)
                    && (!exact
                        || x.as_object().map(serde_json::Map::len)
                            == v.as_object().map(serde_json::Map::len))
            })
        }),
        (Value::Number(n), Value::String(s)) => &n.to_string() == s,
        _ => expected == got,
    }
}

#[test]
fn every_case_is_understood_without_ai() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cases = std::env::var("HANA_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("tests/hana-contoh.json"));
    let editions = std::env::var("CABOOK_EDITIONS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("../../editions"));
    let cases: Value = serde_json::from_slice(&std::fs::read(&cases).unwrap()).unwrap();
    let cases = cases["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    let mut wrong = Vec::new();
    for (number, case) in cases.iter().enumerate() {
        let name = case["edition"].as_str().unwrap();
        let raw = read_source(&editions.join(name)).unwrap();
        let edition = parse_and_validate(&raw).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let today = case["today"].as_str().unwrap().parse().unwrap();
        let text = case["text"].as_str().unwrap();
        let got = understand_sample(&edition, today, text);
        if !matches(&case["expected"], &got) {
            wrong.push(format!(
                "{number} {text:?}\n   want {}\n   got  {got}",
                case["expected"]
            ));
        }
    }
    println!(
        "{} of {} cases understood",
        cases.len() - wrong.len(),
        cases.len()
    );
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
