//! The editions this installation can show: the free sample built into the app, signed packs
//! (bundled with the installer and kept per version in the data folder) and, in debug builds
//! only, unpacked source folders named by `CABOOK_EDITIONS_DIR`.

use super::{db_err, invalid};
use crate::error::{CafError, IoError};
use ed25519_dalek::VerifyingKey;
use edition_format::{Edition, RawEdition, pack, parse_and_validate};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Public half of the pack signing key (`edition-cli keygen`). It is not a secret.
pub const PACK_PUBKEY_V1: &str = "1bd86366b3fb76338b3f686b80e4b5a83d7f70f7df5293dd979e12d1bf98b8a1";

/// The free edition. It is public and needs no licence.
pub const FREE_SKU: &str = "CABOOKCTH";

macro_rules! sample_files {
    ($($name:literal),+) => {
        &[$(($name, include_str!(concat!("../../../../editions/contoh/", $name)))),+]
    };
}

const CONTOH: &[(&str, &str)] = sample_files!(
    "edition.json",
    "lists.json",
    "sample.json",
    "pages/mulai.json",
    "pages/hari.json",
    "pages/bulan.json",
    "content/tips.json"
);

/// Folder of the packs that ship with the installer. Set once by the application shell.
static BUNDLED_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_bundled_dir(dir: PathBuf) {
    let _ = BUNDLED_DIR.set(dir);
}

pub fn hex_key(text: &str) -> Option<VerifyingKey> {
    let bytes = hex::decode(text).ok()?;
    VerifyingKey::from_bytes(&bytes.try_into().ok()?).ok()
}

#[derive(Debug, Default, Clone)]
pub struct Catalog {
    editions: BTreeMap<String, Arc<Edition>>,
    /// Packs that were refused, with the reason. Shown to the user, never silently dropped.
    pub refused: Vec<String>,
}

fn version_parts(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn read_source(dir: &Path) -> Result<RawEdition, std::io::Error> {
    let mut out = RawEdition::new();
    for name in ["edition.json", "lists.json", "sample.json"] {
        if dir.join(name).is_file() {
            out.insert(name.into(), fs::read(dir.join(name))?);
        }
    }
    for sub in ["pages", "content"] {
        let Ok(entries) = fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".json") {
                out.insert(format!("{sub}/{name}"), fs::read(entry.path())?);
            }
        }
    }
    Ok(out)
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    out.sort();
    out
}

fn packs_in(dir: &Path) -> Vec<PathBuf> {
    files_in(dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|x| x == "caedition"))
        .collect()
}

impl Catalog {
    pub fn get(&self, key: &str) -> Result<&Arc<Edition>, CafError> {
        self.editions
            .get(key)
            .ok_or_else(|| invalid(format!("edition {key} is not installed")))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<Edition>> {
        self.editions.values()
    }

    /// Keeps the newest version of each edition key.
    pub fn add(&mut self, edition: Edition) {
        let key = edition.manifest.key.clone();
        let newer = self.editions.get(&key).is_none_or(|have| {
            version_parts(&edition.manifest.version) >= version_parts(&have.manifest.version)
        });
        if newer {
            self.editions.insert(key, Arc::new(edition));
        }
    }

    pub fn sample() -> Self {
        let raw: RawEdition = CONTOH
            .iter()
            .map(|(n, t)| ((*n).to_string(), t.as_bytes().to_vec()))
            .collect();
        let mut catalog = Self::default();
        match parse_and_validate(&raw) {
            Ok(e) => catalog.add(e),
            Err(issues) => catalog
                .refused
                .push(format!("contoh: {} problems", issues.len())),
        }
        catalog
    }

    pub fn add_pack(&mut self, path: &Path, key: &VerifyingKey) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| pack::open(&b, key).map_err(|e| e.to_string()))
        {
            Ok((edition, _)) => self.add(edition),
            Err(e) => self.refused.push(format!("{name}: {e}")),
        }
    }

    pub fn add_folder(&mut self, dir: &Path) {
        for d in files_in(dir)
            .into_iter()
            .filter(|d| d.join("edition.json").is_file())
        {
            let name = d
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            match read_source(&d).map_err(|e| e.to_string()).and_then(|raw| {
                parse_and_validate(&raw).map_err(|i| format!("{} problems", i.len()))
            }) {
                Ok(e) => self.add(e),
                Err(e) => self.refused.push(format!("{name}: {e}")),
            }
        }
    }
}

/// Copies bundled packs into the data folder when they are new, so the previous version stays
/// available for rollback. User rows are never touched.
pub fn install_packs(
    conn: &Connection,
    bundled: &Path,
    store: &Path,
    key: &VerifyingKey,
    now_ms: i64,
) -> Result<Vec<String>, CafError> {
    let io = |e: std::io::Error| CafError::Io(IoError::Generic(e.to_string()));
    let mut installed = Vec::new();
    for path in packs_in(bundled) {
        let bytes = fs::read(&path).map_err(io)?;
        let Ok((edition, _)) = pack::open(&bytes, key) else {
            continue;
        };
        let (k, v) = (edition.manifest.key, edition.manifest.version);
        let target = store.join(format!("{k}-{v}.caedition"));
        let sha: String = hex::encode(Sha256::digest(&bytes));
        if target.is_file() && fs::read(&target).map_err(io)? == bytes {
            continue;
        }
        fs::create_dir_all(store).map_err(io)?;
        let temp = target.with_extension("tmp");
        fs::write(&temp, &bytes).map_err(io)?;
        fs::rename(&temp, &target).map_err(io)?;
        conn.execute(
            "INSERT INTO edition_packs (edition_key, version, sha256, installed_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(edition_key, version) DO UPDATE SET sha256 = excluded.sha256, installed_at = excluded.installed_at",
            params![k, v, sha, now_ms],
        )
        .map_err(db_err)?;
        installed.push(format!("{k} {v}"));
    }
    Ok(installed)
}

/// The catalog for one call. Installs newer bundled packs first.
pub fn load(conn: &Connection, data_dir: &Path, now_ms: i64) -> Result<Catalog, CafError> {
    let key = hex_key(PACK_PUBKEY_V1).ok_or_else(|| invalid("bad pack key"))?;
    let store = data_dir.join("packs");
    if let Some(bundled) = BUNDLED_DIR.get() {
        install_packs(conn, bundled, &store, &key, now_ms)?;
    }
    let mut catalog = Catalog::sample();
    for path in packs_in(&store) {
        catalog.add_pack(&path, &key);
    }
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("CABOOK_EDITIONS_DIR") {
        catalog.add_folder(Path::new(&dir));
    }
    Ok(catalog)
}
