//! `.caedition` packs (format document, section 3). Signed, not encrypted.

use crate::validate::{Edition, Issue, RawEdition, parse_and_validate};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const FORMAT: &str = "cabook.pack/1";
const DOMAIN: &[u8] = b"cabook.pack/1\n";
const MAX_ENTRIES: usize = 500;
const MAX_UNPACKED: u64 = 20 * 1024 * 1024;
const MAX_RATIO: u64 = 100;
const MAX_PACKED: usize = 24 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    pub format: String,
    pub edition: String,
    pub version: String,
    pub files: Vec<PackFile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("not a valid archive: {0}")]
    Archive(String),
    #[error("rejected entry: {0}")]
    Entry(String),
    #[error("the pack is too large")]
    TooLarge,
    #[error("the signature does not match")]
    Signature,
    #[error("content does not match the manifest: {0}")]
    Mismatch(String),
    #[error("the edition is invalid ({} problems)", .0.len())]
    Invalid(Vec<Issue>),
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn archive_err(e: impl std::fmt::Display) -> PackError {
    PackError::Archive(e.to_string())
}

/// Validates the source files and builds a signed pack. JSON files are minified.
pub fn pack(source: &RawEdition, key: &SigningKey) -> Result<Vec<u8>, PackError> {
    let edition = parse_and_validate(source).map_err(PackError::Invalid)?;
    let mut files = Vec::new();
    let mut bodies = Vec::new();
    for (path, bytes) in source {
        let value: serde_json::Value = serde_json::from_slice(bytes).map_err(archive_err)?;
        let body = serde_json::to_vec(&value).map_err(archive_err)?;
        files.push(PackFile {
            path: path.clone(),
            size: body.len() as u64,
            sha256: hex(&Sha256::digest(&body)),
        });
        bodies.push((path.clone(), body));
    }
    let manifest = serde_json::to_vec(&PackManifest {
        format: FORMAT.into(),
        edition: edition.manifest.key,
        version: edition.manifest.version,
        files,
    })
    .map_err(archive_err)?;
    let signature = STANDARD.encode(key.sign(&[DOMAIN, &manifest].concat()).to_bytes());
    bodies.push(("manifest.json".into(), manifest));
    bodies.push(("manifest.sig".into(), signature.into_bytes()));
    write_zip(&bodies)
}

pub(crate) fn write_zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, PackError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, body) in entries {
        zip.start_file(path.as_str(), options)
            .map_err(archive_err)?;
        zip.write_all(body).map_err(archive_err)?;
    }
    Ok(zip.finish().map_err(archive_err)?.into_inner())
}

/// Entry count from the end-of-central-directory record. The zip reader merges
/// duplicate names, so the raw count is how duplicates are detected.
fn declared_entries(data: &[u8]) -> Option<usize> {
    let at = data.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let count = data.get(at + 10..at + 12)?;
    Some(usize::from(u16::from_le_bytes([count[0], count[1]])))
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', '\0', ':'])
        && name
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}

fn read_entry(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    budget: &mut u64,
) -> Result<Vec<u8>, PackError> {
    let file = zip.by_name(name).map_err(archive_err)?;
    let packed = file.compressed_size().max(1);
    let mut body = Vec::new();
    file.take(*budget + 1)
        .read_to_end(&mut body)
        .map_err(archive_err)?;
    let size = body.len() as u64;
    if size > *budget || size / packed > MAX_RATIO {
        return Err(PackError::TooLarge);
    }
    *budget -= size;
    Ok(body)
}

/// Checks the signature first, then every size and hash, then the edition itself.
/// Any failure rejects the whole pack.
pub fn open(data: &[u8], key: &VerifyingKey) -> Result<(Edition, RawEdition), PackError> {
    if data.len() > MAX_PACKED {
        return Err(PackError::TooLarge);
    }
    let declared =
        declared_entries(data).ok_or_else(|| PackError::Archive("no directory".into()))?;
    if declared > MAX_ENTRIES {
        return Err(PackError::TooLarge);
    }
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(archive_err)?;
    if zip.len() != declared {
        return Err(PackError::Entry("duplicate name".into()));
    }
    let mut names = BTreeSet::new();
    for i in 0..zip.len() {
        let file = zip.by_index_raw(i).map_err(archive_err)?;
        let symlink = file.unix_mode().is_some_and(|m| m & 0o170_000 == 0o120_000);
        if !safe_name(file.name()) || file.is_dir() || symlink {
            return Err(PackError::Entry(file.name().to_string()));
        }
        names.insert(file.name().to_string());
    }
    let mut budget = MAX_UNPACKED;
    let manifest_bytes = read_entry(&mut zip, "manifest.json", &mut budget)?;
    let sig = read_entry(&mut zip, "manifest.sig", &mut budget)?;
    let sig = STANDARD
        .decode(sig.trim_ascii())
        .map_err(|_| PackError::Signature)?;
    let sig = Signature::from_slice(&sig).map_err(|_| PackError::Signature)?;
    key.verify(&[DOMAIN, &manifest_bytes].concat(), &sig)
        .map_err(|_| PackError::Signature)?;

    let manifest: PackManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|e| PackError::Mismatch(e.to_string()))?;
    if manifest.format != FORMAT {
        return Err(PackError::Mismatch("unknown pack format".into()));
    }
    let mut source = RawEdition::new();
    for f in &manifest.files {
        if !names.contains(&f.path) {
            return Err(PackError::Mismatch(format!("missing file {}", f.path)));
        }
        let body = read_entry(&mut zip, &f.path, &mut budget)?;
        if body.len() as u64 != f.size || hex(&Sha256::digest(&body)) != f.sha256 {
            return Err(PackError::Mismatch(f.path.clone()));
        }
        if source.insert(f.path.clone(), body).is_some() {
            return Err(PackError::Mismatch(format!("listed twice: {}", f.path)));
        }
    }
    if names.len() != source.len() + 2 {
        return Err(PackError::Mismatch("a file is not in the manifest".into()));
    }
    let edition = parse_and_validate(&source).map_err(PackError::Invalid)?;
    if edition.manifest.key != manifest.edition || edition.manifest.version != manifest.version {
        return Err(PackError::Mismatch("edition key or version".into()));
    }
    Ok((edition, source))
}
