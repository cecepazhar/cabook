//! The optional app lock. Off: the database opens with a random secret kept on this device.
//! On: it opens with the user's password, or with a 24-word recovery code.
//!
//! The database key itself never changes; only how it is wrapped in the keyring. Every step is
//! ordered so that an interruption leaves at least one way in.

use super::invalid;
use crate::error::{CafError, IoError};
use crate::keyring;
use crate::vault::{DEVICE_UNLOCK_FILE, MIN_PASSWORD_LEN};
use aes_gcm::aead::{OsRng, rand_core::RngCore};
use parking_lot::Mutex;
use std::fs;
use std::io::Write;
use std::path::Path;
use zeroize::Zeroizing;

/// What `prepare` made and `confirm` has not yet seen back. Memory only.
struct Pending {
    password: Zeroizing<String>,
    words: Zeroizing<String>,
    entropy: Zeroizing<Vec<u8>>,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn io_err(e: std::io::Error) -> CafError {
    CafError::Io(IoError::Generic(e.to_string()))
}

fn words_of(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn long_enough(password: &str) -> Result<(), CafError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(invalid("the password needs at least 12 characters"));
    }
    Ok(())
}

pub fn enabled(data_dir: &Path) -> bool {
    data_dir.join(keyring::KEYRING_FILE).is_file() && !data_dir.join(DEVICE_UNLOCK_FILE).exists()
}

/// Step one of turning the lock on: the recovery code to write down. Nothing changes yet.
pub fn prepare(data_dir: &Path, password: &str) -> Result<String, CafError> {
    long_enough(password)?;
    if enabled(data_dir) {
        return Err(invalid("the lock is already on"));
    }
    let (words, entropy) = keyring::generate_mnemonic();
    let shown = words.to_string();
    *PENDING.lock() = Some(Pending {
        password: Zeroizing::new(password.to_string()),
        words,
        entropy,
    });
    Ok(shown)
}

/// Step two: the user typed the code back. Only now the lock is put on.
pub fn confirm(data_dir: &Path, words: &str) -> Result<(), CafError> {
    let mut pending = PENDING.lock();
    let Some(p) = pending.as_ref() else {
        return Err(invalid("start again"));
    };
    if words_of(words) != words_of(&p.words) {
        return Err(invalid("the words do not match the recovery code"));
    }
    let key_path = data_dir.join(DEVICE_UNLOCK_FILE);
    let device = Zeroizing::new(fs::read_to_string(&key_path).map_err(io_err)?);
    let mut ring = keyring::load(data_dir)?;
    keyring::change_master_password(&mut ring, device.trim(), &p.password)?;
    keyring::replace_recovery_slot(&mut ring, &p.password, &p.entropy)?;
    keyring::save(data_dir, &ring)?;
    fs::remove_file(&key_path).map_err(io_err)?;
    *pending = None;
    Ok(())
}

/// Turns the lock off: back to a secret on this device.
pub fn disable(data_dir: &Path, password: &str) -> Result<(), CafError> {
    let mut ring = keyring::load(data_dir)?;
    keyring::unwrap_with_password(&ring, password)?;
    let mut raw = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(raw.as_mut_slice());
    let secret = Zeroizing::new(hex::encode(raw.as_slice()));
    // The secret is on disk before the keyring needs it.
    let part = data_dir.join(format!("{DEVICE_UNLOCK_FILE}.part"));
    let mut file = fs::File::create(&part).map_err(io_err)?;
    file.write_all(secret.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(io_err)?;
    drop(file);
    fs::rename(&part, data_dir.join(DEVICE_UNLOCK_FILE)).map_err(io_err)?;
    keyring::change_master_password(&mut ring, password, &secret)?;
    keyring::save(data_dir, &ring)
}

/// A forgotten password: the recovery code sets a new one. The lock stays on.
pub fn recover(data_dir: &Path, words: &str, new_password: &str) -> Result<(), CafError> {
    long_enough(new_password)?;
    let entropy = keyring::mnemonic_to_entropy(&words_of(words))?;
    let mut ring = keyring::load(data_dir)?;
    keyring::reset_password_with_recovery(&mut ring, &entropy, new_password)?;
    keyring::save(data_dir, &ring)?;
    match fs::remove_file(data_dir.join(DEVICE_UNLOCK_FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_err(e)),
        _ => Ok(()),
    }
}
