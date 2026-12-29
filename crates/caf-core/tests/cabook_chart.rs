//! A chart by record date draws one point per recorded date, not one per day of the book.

use caf_core::cabook::data::BookData;
use caf_core::cabook::view::{self, PageRequest};
use edition_format::{Bucket, RawEdition, parse_and_validate};
use planner_engine::aggregate::{Record, Value};
use planner_engine::{Hijri, PeriodKey};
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
fn a_record_date_chart_has_only_the_recorded_dates() {
    let mut raw = RawEdition::new();
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editions/contoh"),
        "",
        &mut raw,
    );
    let mut edition = parse_and_validate(&raw).unwrap();
    let chart = edition
        .pages
        .get_mut("bulan")
        .unwrap()
        .blocks
        .iter_mut()
        .find(|b| b.id == "grafik")
        .unwrap();
    chart.x = Some(Bucket::RecordDate);

    let records = ["D:2027-01-12", "D:2027-01-20"]
        .iter()
        .enumerate()
        .map(|(i, period)| Record {
            id: format!("r{i}"),
            block: "hari.belanja".into(),
            period: PeriodKey::parse(period).unwrap(),
            person: String::new(),
            values: [("harga", 1000), ("jumlah", 1)]
                .into_iter()
                .map(|(k, v)| {
                    let value = Value::from_json(&serde_json::json!(v)).unwrap();
                    (k.to_string(), value)
                })
                .collect(),
            updated_at: 0,
        })
        .collect();
    let data = BookData {
        records,
        ..BookData::default()
    };
    let request = PageRequest {
        page: "bulan",
        period: Some("M:2027-01"),
        date: None,
        person: None,
        show_hidden: false,
    };
    let now = "2027-01-25T08:00:00".parse().unwrap();
    let page = view::page(&edition, &Hijri::bundled(), &data, now, &request).unwrap();
    let chart = page["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["type"] == "chart")
        .unwrap();
    let dates: Vec<&str> = chart["series"][0]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["x"]["from"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2027-01-12", "2027-01-20"]);
}
