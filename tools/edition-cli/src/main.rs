//! keygen, validate, pack, verify. Private keys stay outside every repository.

use clap::{Parser, Subcommand};
use ed25519_dalek::{SigningKey, VerifyingKey};
use edition_format::{RawEdition, pack, parse_and_validate};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the pack signing key. Never overwrites an existing key.
    Keygen {
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Validate edition folders (or folders that contain edition folders).
    Validate { paths: Vec<PathBuf> },
    /// Build a signed .caedition file.
    Pack {
        source: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        key: Option<PathBuf>,
    },
    /// Verify a .caedition file.
    Verify {
        file: PathBuf,
        #[arg(long)]
        pubkey: Option<PathBuf>,
    },
}

type Res<T> = Result<T, Box<dyn Error>>;

fn key_dir() -> Res<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .ok_or("no home folder")?;
    Ok(PathBuf::from(home).join(".cabook-keys"))
}

fn read_key(path: &Path) -> Res<[u8; 32]> {
    let text = fs::read_to_string(path)?;
    let text = text.trim();
    if text.len() != 64 || !text.is_ascii() {
        return Err("a key file holds 64 hex characters".into());
    }
    let mut out = [0; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)?;
    }
    Ok(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn read_source(dir: &Path) -> Res<RawEdition> {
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

fn run(command: Command) -> Res<bool> {
    match command {
        Command::Keygen { dir } => {
            let dir = dir.map_or_else(key_dir, Ok)?;
            let private = dir.join("pack.key");
            if private.exists() {
                return Err(format!("{} already exists", private.display()).into());
            }
            let mut seed = [0; 32];
            getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
            fs::create_dir_all(&dir)?;
            fs::write(&private, hex(&seed))?;
            fs::write(
                dir.join("pack.pub"),
                hex(SigningKey::from_bytes(&seed).verifying_key().as_bytes()),
            )?;
            println!("key written to {}", dir.display());
        }
        Command::Validate { paths } => {
            let mut dirs = Vec::new();
            for p in paths {
                if p.join("edition.json").is_file() {
                    dirs.push(p);
                } else {
                    let mut found: Vec<PathBuf> = fs::read_dir(&p)?
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|d| d.join("edition.json").is_file())
                        .collect();
                    found.sort();
                    dirs.extend(found);
                }
            }
            if dirs.is_empty() {
                return Err("no edition found".into());
            }
            let mut ok = true;
            for dir in dirs {
                let name = dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                match parse_and_validate(&read_source(&dir)?) {
                    Ok(e) => {
                        let blocks: usize = e.pages.values().map(|p| p.blocks.len()).sum();
                        println!(
                            "PASS  {name}: {} pages, {blocks} blocks, {} lists",
                            e.pages.len(),
                            e.lists.lists.len()
                        );
                    }
                    Err(issues) => {
                        ok = false;
                        println!("FAIL  {name}");
                        for i in issues {
                            println!("   - {i}");
                        }
                    }
                }
            }
            return Ok(ok);
        }
        Command::Pack { source, out, key } => {
            let key = key.map_or_else(|| key_dir().map(|d| d.join("pack.key")), Ok)?;
            let bytes = pack::pack(
                &read_source(&source)?,
                &SigningKey::from_bytes(&read_key(&key)?),
            )?;
            fs::write(&out, bytes)?;
            println!("packed {}", out.display());
        }
        Command::Verify { file, pubkey } => {
            let pubkey = pubkey.map_or_else(|| key_dir().map(|d| d.join("pack.pub")), Ok)?;
            let key = VerifyingKey::from_bytes(&read_key(&pubkey)?)?;
            let (edition, _) = pack::open(&fs::read(&file)?, &key)?;
            println!(
                "VALID {} {}",
                edition.manifest.key, edition.manifest.version
            );
        }
    }
    Ok(true)
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
