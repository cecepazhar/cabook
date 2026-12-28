use ed25519_dalek::SigningKey;
use edition_format::{RawEdition, pack};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

fn source() -> RawEdition {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editions/contoh");
    let mut out = RawEdition::new();
    for name in [
        "edition.json",
        "lists.json",
        "sample.json",
        "content/tips.json",
        "pages/mulai.json",
        "pages/hari.json",
        "pages/bulan.json",
    ] {
        out.insert(name.into(), fs::read(dir.join(name)).unwrap());
    }
    out
}

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn entries(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(data)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut body = Vec::new();
            f.read_to_end(&mut body).unwrap();
            (f.name().to_string(), body)
        })
        .collect()
}

fn zip_of(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, body) in entries {
        zip.start_file(name.as_str(), opts).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn good() -> Vec<u8> {
    pack::pack(&source(), &key()).unwrap()
}

fn rejected(data: &[u8]) -> bool {
    pack::open(data, &key().verifying_key()).is_err()
}

#[test]
fn a_good_pack_opens() {
    let (edition, raw) = pack::open(&good(), &key().verifying_key()).unwrap();
    assert_eq!(edition.manifest.key, "contoh");
    assert_eq!(raw.len(), source().len());
    // Rebuilding the archive from the same entries is still valid.
    assert!(!rejected(&zip_of(&entries(&good()))));
}

#[test]
fn hostile_names_and_extra_or_missing_files_are_rejected() {
    for name in [
        "../evil.json",
        "/abs.json",
        "a\\b.json",
        "C:/x.json",
        "extra.json",
    ] {
        let mut e = entries(&good());
        e.push((name.into(), b"{}".to_vec()));
        assert!(rejected(&zip_of(&e)), "{name}");
    }
    let mut e = entries(&good());
    e.retain(|(n, _)| n != "lists.json");
    assert!(rejected(&zip_of(&e)));
}

#[test]
fn duplicate_name_is_rejected() {
    let mut e = entries(&good());
    e.push(("lisTs.json".into(), b"{}".to_vec()));
    let mut data = zip_of(&e);
    // The writer refuses duplicates, so rename the extra entry in the raw bytes.
    let mut i = 0;
    while i + 10 <= data.len() {
        if &data[i..i + 10] == b"lisTs.json" {
            data[i..i + 10].copy_from_slice(b"lists.json");
        }
        i += 1;
    }
    assert!(rejected(&data));
}

#[test]
fn any_changed_byte_in_a_file_is_rejected() {
    let base = entries(&good());
    for (i, (name, body)) in base.iter().enumerate() {
        let mut e = base.clone();
        let mut b = body.clone();
        let at = b.len() / 2;
        b[at] ^= 1;
        e[i].1 = b;
        assert!(rejected(&zip_of(&e)), "{name}");
    }
}

#[test]
fn one_changed_byte_in_the_archive_never_changes_the_content() {
    let data = good();
    let original = pack::open(&data, &key().verifying_key()).unwrap().1;
    for at in 0..data.len() {
        let mut d = data.clone();
        d[at] ^= 0x01;
        // Header bytes such as timestamps may be ignored, the content may not differ.
        if let Ok((_, raw)) = pack::open(&d, &key().verifying_key()) {
            assert_eq!(raw, original, "byte {at}");
        }
    }
}

#[test]
fn wrong_key_is_rejected() {
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    assert!(matches!(
        pack::open(&good(), &other),
        Err(pack::PackError::Signature)
    ));
}

#[test]
fn zip_bomb_is_rejected() {
    let mut e = entries(&good());
    let i = e.iter().position(|(n, _)| n == "manifest.json").unwrap();
    e[i].1 = vec![b' '; 30 * 1024 * 1024];
    assert!(matches!(
        pack::open(&zip_of(&e), &key().verifying_key()),
        Err(pack::PackError::TooLarge)
    ));
}
