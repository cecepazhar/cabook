use chrono::NaiveDate;
use edition_format::{Edition, Format, RawEdition, expr, parse_and_validate};
use planner_engine::period::list;
use planner_engine::{Book, Cell, Hijri, Kind, PeriodKey, Person, Record, Scope, Value, formula};
use rust_decimal::Decimal;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn vectors(name: &str) -> Json {
    serde_json::from_slice(&fs::read(repo().join("tests/vectors").join(name)).unwrap()).unwrap()
}

fn date(v: &Json) -> NaiveDate {
    v.as_str().unwrap().parse().unwrap()
}

fn key(v: &Json) -> PeriodKey {
    let s = v.as_str().unwrap();
    let k = PeriodKey::parse(s).unwrap_or_else(|| panic!("{s}"));
    assert_eq!(k.to_string(), s);
    k
}

#[test]
fn period_and_hijri_cases() {
    let v = vectors("kasus-periode.json");
    let mut hijri = Hijri::bundled();
    for c in v["gregorian_to_hijri"].as_array().unwrap() {
        let (y, m, d) = hijri.from_gregorian(date(&c["date"])).unwrap();
        assert_eq!(PeriodKey::HijriDay(y, m, d), key(&c["hijri"]), "{c}");
    }
    for c in v["spans"].as_array().unwrap() {
        assert_eq!(
            key(&c["key"]).span(&hijri),
            Some((date(&c["start"]), date(&c["end"]))),
            "{c}"
        );
    }
    for c in v["widen"].as_array().unwrap() {
        let to = match c["window"].as_str().unwrap() {
            "month" => Kind::Month,
            "quarter" => Kind::Quarter,
            "year" => Kind::Year,
            "season" => Kind::Season,
            "book" => Kind::Book,
            other => panic!("{other}"),
        };
        assert_eq!(key(&c["key"]).widen(to), Some(key(&c["expected"])), "{c}");
    }
    for c in v["ramadan"].as_array().unwrap() {
        let y = i32::try_from(c["year"].as_i64().unwrap()).unwrap();
        let m = hijri.month(y, 9).unwrap();
        assert_eq!(m.start, date(&c["start"]), "{c}");
        assert_eq!(
            u64::from(hijri.length(y, 9).unwrap()),
            c["length"].as_u64().unwrap(),
            "{c}"
        );
        assert_eq!(m.borderline, c["borderline"].as_bool().unwrap(), "{c}");
    }
    for c in v["corrections"].as_array().unwrap() {
        let y = i32::try_from(c["year"].as_i64().unwrap()).unwrap();
        let month = u32::try_from(c["month"].as_u64().unwrap()).unwrap();
        hijri.set_start(y, month, date(&c["new_start"])).unwrap();
        for (k, g) in c["check"].as_object().unwrap() {
            assert_eq!(
                PeriodKey::parse(k).unwrap().span(&hijri).unwrap().0,
                date(g),
                "{k}"
            );
        }
        assert_eq!(
            u64::from(hijri.length(y, month - 1).unwrap()),
            c["prev_month_length"].as_u64().unwrap()
        );
    }
}

#[test]
fn a_correction_outside_the_rules_changes_nothing() {
    let mut hijri = Hijri::bundled();
    let start = hijri.month(1448, 9).unwrap().start;
    assert!(
        hijri
            .set_start(1448, 9, start + chrono::Days::new(2))
            .is_err()
    );
    // 1448-08 has 30 days, so starting Ramadan a day later would make it 31.
    assert!(hijri.set_start(1448, 9, start.succ_opt().unwrap()).is_err());
    assert_eq!(hijri.month(1448, 9).unwrap().start, start);
    assert_eq!(
        PeriodKey::HijriDay(1448, 9, 5).span(&hijri).unwrap().0,
        "2027-02-12".parse::<NaiveDate>().unwrap()
    );
}

#[test]
fn formula_cases() {
    let v = vectors("kasus-rumus.json");
    for c in v["cases"].as_array().unwrap() {
        let (parsed, _) = expr::parse(c["formula"].as_str().unwrap()).unwrap();
        let vars: BTreeMap<String, Option<Decimal>> = c["vars"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, x)| !x.is_null())
            .map(|(k, x)| (k.clone(), formula::parse_decimal(&x.to_string())))
            .collect();
        let format = if c["format"] == "money" {
            Format::Money
        } else {
            Format::Number
        };
        let got = formula::finish(formula::eval(&parsed, &vars), format).map(|d| d.to_string());
        assert_eq!(got, c["expected"].as_str().map(str::to_string), "{c}");
    }
    for bad in v["must_fail"].as_array().unwrap() {
        assert!(expr::parse(bad.as_str().unwrap()).is_err(), "{bad}");
    }
}

#[test]
fn a_hundred_thousand_random_dates() {
    let hijri = Hijri::bundled();
    let base: NaiveDate = "2027-01-01".parse().unwrap();
    let mut x = 0x2545_F491_4F6C_DD1D_u64;
    for _ in 0..100_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let day = base + chrono::Days::new(x % 3650);
        let (y, m, d) = hijri.from_gregorian(day).unwrap();
        assert_eq!(hijri.to_gregorian(y, m, d), Some(day));
        for kind in [
            Kind::Day,
            Kind::Week,
            Kind::Month,
            Kind::Quarter,
            Kind::Year,
        ] {
            let k = PeriodKey::of_date(day, kind).unwrap();
            let (start, end) = k.span(&hijri).unwrap();
            assert!(start <= day && day <= end);
            let next = k.next(&hijri).unwrap();
            assert_eq!(next.span(&hijri).unwrap().0, end.succ_opt().unwrap(), "{k}");
            assert_eq!(next.previous(&hijri), Some(k));
        }
    }
}

#[test]
fn book_period_lists() {
    let hijri = Hijri::bundled();
    assert_eq!(list(&hijri, Kind::Season, 1448, 1457, Some(9)).len(), 10);
    assert_eq!(list(&hijri, Kind::Month, 2027, 2036, None).len(), 120);
    assert_eq!(list(&hijri, Kind::Year, 2027, 2036, None).len(), 10);
    let weeks = list(&hijri, Kind::Week, 2027, 2036, None);
    assert_eq!(weeks[0], PeriodKey::Week(2026, 53));
}

#[test]
fn availability() {
    use edition_format::Available::{Anytime, Day, Eve};
    use planner_engine::availability::is_available;
    let day: NaiveDate = "2027-02-12".parse().unwrap();
    let at = |s: &str| s.parse::<chrono::NaiveDateTime>().unwrap();
    assert!(!is_available(Day, day, at("2027-02-11T23:59:59")));
    assert!(is_available(Day, day, at("2027-02-12T00:00:00")));
    assert!(!is_available(Eve, day, at("2027-02-11T17:59:59")));
    assert!(is_available(Eve, day, at("2027-02-11T18:00:00")));
    assert!(is_available(Anytime, day, at("2027-01-01T00:00:00")));
}

#[test]
fn no_binary_floating_point_in_the_engine() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("f32") && !text.contains("f64"),
            "{}",
            path.display()
        );
    }
}

fn load(dir: &Path) -> Edition {
    let mut raw = RawEdition::new();
    for name in ["edition.json", "lists.json", "sample.json"] {
        raw.insert(name.into(), fs::read(dir.join(name)).unwrap());
    }
    for sub in ["pages", "content"] {
        for e in fs::read_dir(dir.join(sub)).into_iter().flatten() {
            let e = e.unwrap();
            raw.insert(
                format!("{sub}/{}", e.file_name().to_string_lossy()),
                fs::read(e.path()).unwrap(),
            );
        }
    }
    parse_and_validate(&raw).unwrap()
}

fn sample_book<'a>(e: &'a Edition, hijri: &'a Hijri) -> Book<'a> {
    let mut book = Book::new(e, hijri);
    book.people = e
        .sample
        .people
        .iter()
        .map(|p| Person {
            id: p.key.clone(),
            role: p.role.clone(),
        })
        .collect();
    for (n, x) in e.sample.entries.iter().enumerate() {
        book.cells.push(Cell {
            block: x.block.clone(),
            period: PeriodKey::parse(&x.period).unwrap(),
            person: x.person.clone(),
            item: x.item.clone(),
            field: x.field.clone(),
            value: Value::from_json(&x.value).unwrap(),
            updated_at: n as i64,
        });
    }
    for (n, r) in e.sample.records.iter().enumerate() {
        book.records.push(Record {
            id: r.id.clone().unwrap_or_else(|| format!("sample-{n}")),
            block: r.block.clone(),
            period: PeriodKey::parse(&r.period).unwrap(),
            person: r.person.clone().unwrap_or_default(),
            values: r
                .values
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), Value::from_json(v)?)))
                .collect(),
            updated_at: n as i64,
        });
    }
    book
}

/// Expected totals come from the reference engine and the private edition samples.
#[test]
fn summary_cases() {
    let root = std::env::var_os("CABOOK_EDITIONS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo().join("../cabook-editions/editions"));
    if !root.is_dir() {
        println!(
            "BELUM DIVERIFIKASI: no private editions at {}",
            root.display()
        );
        return;
    }
    let hijri = Hijri::bundled();
    let cases = vectors("kasus-ringkasan.json");
    let mut editions = BTreeMap::new();
    let mut failures = Vec::new();
    for c in cases["cases"].as_array().unwrap() {
        let name = c["edition"].as_str().unwrap();
        let e = editions
            .entry(name.to_string())
            .or_insert_with(|| load(&root.join(name)));
        let book = sample_book(e, &hijri);
        let at = c["where"].as_str().unwrap();
        let parts: Vec<&str> = at.split('.').collect();
        let reference = format!("{}.{}", parts[0], parts[1]);
        let person = c["person"].as_str().unwrap();
        let scope = Scope {
            period: key(&c["context"]),
            person: if person == "*" { "" } else { person },
            row: c["row"].as_str(),
        };
        let (block, _) = book.block(&reference).unwrap_or_else(|| panic!("{at}"));
        let got = match parts[2] {
            "target" => book.source(block.target.as_ref().unwrap(), &reference, scope),
            "progress" => book.source(block.progress.as_ref().unwrap(), &reference, scope),
            part => match part.strip_prefix("tiles[") {
                Some(i) => {
                    let i: usize = i.trim_end_matches(']').parse().unwrap();
                    book.source(&block.tiles.as_ref().unwrap()[i].source, &reference, scope)
                }
                None => {
                    let field = book
                        .field(&reference, part)
                        .unwrap_or_else(|| panic!("{at}"));
                    book.source(field.computed.as_ref().unwrap(), &reference, scope)
                }
            },
        };
        let got = got.and_then(|v| v.number()).map(|d| d.normalize());
        let expected = (!c["expected"].is_null()).then(|| {
            formula::parse_decimal(&c["expected"].to_string())
                .unwrap()
                .normalize()
        });
        if got != expected {
            failures.push(format!(
                "{name} {at} row={} person={person}: got {got:?}, expected {expected:?}",
                c["row"]
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
