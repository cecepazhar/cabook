use edition_format::{RawEdition, expr, parse_and_validate};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(dir: &Path) -> RawEdition {
    let mut out = RawEdition::new();
    for name in ["edition.json", "lists.json", "sample.json"] {
        out.insert(name.into(), fs::read(dir.join(name)).unwrap());
    }
    for sub in ["pages", "content"] {
        let Ok(entries) = fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for e in entries {
            let e = e.unwrap();
            out.insert(
                format!("{sub}/{}", e.file_name().to_string_lossy()),
                fs::read(e.path()).unwrap(),
            );
        }
    }
    out
}

fn sample_edition() -> RawEdition {
    load(&repo().join("editions/contoh"))
}

fn python_accepts(raw: &RawEdition, name: &str) -> bool {
    let dir = std::env::temp_dir().join(format!("cabook-ed-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for (path, bytes) in raw {
        fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        fs::write(dir.join(path), bytes).unwrap();
    }
    let out = Command::new("python")
        .arg(repo().join("alat/validasi_edisi.py"))
        .arg(&dir)
        .env("PYTHONIOENCODING", "utf-8")
        .output()
        .expect("python with jsonschema is required for the cross-check");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("ModuleNotFoundError"),
        "install jsonschema for the cross-check"
    );
    out.status.success()
}

#[test]
fn sample_edition_passes_in_both_validators() {
    let raw = sample_edition();
    parse_and_validate(&raw).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(python_accepts(&raw, "good"));
}

/// The paid editions live in a private folder that the public repo never contains.
#[test]
fn private_editions_pass_when_present() {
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
    for key in ["ramadan", "financial", "agenda", "anak"] {
        let raw = load(&root.join(key));
        parse_and_validate(&raw).unwrap_or_else(|e| panic!("{key}: {e:#?}"));
        assert!(python_accepts(&raw, key), "{key}");
    }
}

fn edit(raw: &mut RawEdition, file: &str, pointer: &str, value: Option<Value>) {
    let mut doc: Value = serde_json::from_slice(&raw[file]).unwrap();
    let (parent, last) = pointer.rsplit_once('/').unwrap();
    let parent = doc
        .pointer_mut(parent)
        .unwrap_or_else(|| panic!("{file}{parent}"));
    match parent {
        Value::Object(map) => match value {
            Some(v) => {
                map.insert(last.into(), v);
            }
            None => {
                assert!(map.remove(last).is_some(), "{file}{pointer}");
            }
        },
        Value::Array(list) => {
            let i: usize = last.parse().unwrap();
            match value {
                Some(v) => list[i] = v,
                None => {
                    list.remove(i);
                }
            }
        }
        _ => panic!("{file}{pointer}"),
    }
    raw.insert(file.into(), serde_json::to_vec(&doc).unwrap());
}

#[test]
fn broken_inputs_are_rejected_by_both_validators() {
    const BULAN: &str = "pages/bulan.json";
    const HARI: &str = "pages/hari.json";
    const ED: &str = "edition.json";
    // Indices: bulan = kalender, agenda, anggaran, rekap, tabungan, hitung, grafik.
    // hari = ceklis, jadwal, catatan, tips, belanja.
    let cases: Vec<(&str, &str, &str, Option<Value>)> = vec![
        (
            "missing-source-block",
            BULAN,
            "/blocks/3/tiles/0/source/block",
            Some(json!("hari.tidak-ada")),
        ),
        (
            "missing-list-item",
            BULAN,
            "/blocks/3/tiles/2/source/item",
            Some(json!("tidak-ada")),
        ),
        (
            "missing-list",
            BULAN,
            "/blocks/2/rows/list",
            Some(json!("tidak-ada")),
        ),
        (
            "broken-formula",
            BULAN,
            "/blocks/5/outputs/0/formula",
            Some(json!("pemasukan -")),
        ),
        (
            "unknown-variable",
            BULAN,
            "/blocks/5/outputs/0/formula",
            Some(json!("pemasukan - lain")),
        ),
        (
            "unknown-function",
            BULAN,
            "/blocks/5/outputs/0/formula",
            Some(json!("pow(pemasukan, 2)")),
        ),
        (
            "sensitive-open-to-ai",
            HARI,
            "/blocks/2/sensitive",
            Some(json!(true)),
        ),
        (
            "approved-without-reviewer",
            "content/tips.json",
            "/items/0/status",
            Some(json!("approved")),
        ),
        ("range-not-ten-years", ED, "/calendar/to", Some(json!(2035))),
        (
            "orphan-page",
            ED,
            "/sections/0/pages",
            Some(json!(["hari"])),
        ),
        (
            "text-without-indonesian",
            ED,
            "/title",
            Some(json!({"en": "Only English"})),
        ),
        ("unknown-key", ED, "/colour", Some(json!("teal"))),
        (
            "wrong-ref",
            "content/tips.json",
            "/items/0/refs/0",
            Some(json!({"type": "quran", "surah": 2})),
        ),
        (
            "period-not-in-calendar",
            HARI,
            "/period",
            Some(json!("season")),
        ),
        (
            "value-in-computed-field",
            "sample.json",
            "/entries/0",
            Some(
                json!({"block":"bulan.anggaran","period":"M:2027-01","person":"","item":"dapur","field":"terpakai","value":1}),
            ),
        ),
        (
            "missing-required-column",
            "sample.json",
            "/records/0/values/harga",
            None,
        ),
        (
            "malformed-period-key",
            "sample.json",
            "/entries/0/period",
            Some(json!("D:2027-1-2")),
        ),
        (
            "unknown-block-type",
            HARI,
            "/blocks/0/type",
            Some(json!("video")),
        ),
        (
            "unknown-field-type",
            HARI,
            "/blocks/0/cell/type",
            Some(json!("colour")),
        ),
        (
            "duplicate-block-id",
            HARI,
            "/blocks/1/id",
            Some(json!("ceklis")),
        ),
        (
            "duplicate-list-key",
            "lists.json",
            "/lists/pos/items/1/key",
            Some(json!("dapur")),
        ),
        ("bad-sku", ED, "/sku", Some(json!("ca-1"))),
        (
            "unknown-role",
            HARI,
            "/blocks/0/person_roles",
            Some(json!(["kakek"])),
        ),
        (
            "null-optional-key",
            BULAN,
            "/blocks/1/help",
            Some(Value::Null),
        ),
        (
            "key-not-allowed-on-type",
            BULAN,
            "/blocks/1/marks",
            Some(json!([])),
        ),
        (
            "missing-content-set",
            HARI,
            "/blocks/3/content",
            Some(json!("doa")),
        ),
        (
            "computed-row-missing",
            HARI,
            "/blocks/4/columns/4/computed/vars/j/field",
            Some(json!("x")),
        ),
        (
            "person-current-without-per-person",
            BULAN,
            "/blocks/3/tiles/0/source/person",
            Some(json!("current")),
        ),
        (
            "window-too-small",
            BULAN,
            "/blocks/3/tiles/0/source/window",
            Some(json!("season")),
        ),
        (
            "sample-unknown-person",
            "sample.json",
            "/entries/0/person",
            Some(json!("om")),
        ),
    ];
    assert!(cases.len() >= 25);
    for (name, file, pointer, value) in cases {
        let mut raw = sample_edition();
        edit(&mut raw, file, pointer, value);
        assert!(parse_and_validate(&raw).is_err(), "Rust accepted {name}");
        assert!(!python_accepts(&raw, name), "Python accepted {name}");
    }
}

/// `where` must be one of the choices. The sample uses a list, so give the column fixed options first.
#[test]
fn where_value_outside_choices_is_rejected() {
    let mut raw = sample_edition();
    edit(
        &mut raw,
        "pages/hari.json",
        "/blocks/4/columns/1/options_from",
        None,
    );
    edit(
        &mut raw,
        "pages/hari.json",
        "/blocks/4/columns/1/options",
        Some(json!([{"key":"dapur","label":{"id":"Dapur"}}])),
    );
    assert!(parse_and_validate(&raw).is_ok() && python_accepts(&raw, "where-ok"));
    edit(
        &mut raw,
        "pages/bulan.json",
        "/blocks/2/cols/fields/1/computed/where/0/eq",
        Some(json!("liburan")),
    );
    assert!(parse_and_validate(&raw).is_err() && !python_accepts(&raw, "where-bad"));
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]).verifying_key();
    let alphabet = b"abz019 .+-*/(),<>=!{}[]\":_\\";
    for _ in 0..10_000 {
        let len = (rng.next() % 300) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        assert!(edition_format::pack::open(&bytes, &key).is_err());
        let text: String = (0..len)
            .map(|_| alphabet[(rng.next() as usize) % alphabet.len()] as char)
            .collect();
        let _ = expr::parse(&text);
        let mut raw = RawEdition::new();
        raw.insert("edition.json".into(), bytes);
        assert!(parse_and_validate(&raw).is_err());
    }
}
