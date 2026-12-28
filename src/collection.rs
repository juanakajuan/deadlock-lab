mod replay;

use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::{feed::Event, local::Local, model::Game};

pub struct Collector(Sender<Vec<u64>>);

impl Collector {
    pub fn start(local: &Local, account: u32, out: async_channel::Sender<Event>) -> Option<Self> {
        if std::env::var_os("DEADLOCK_NO_COLLECTION").is_some() {
            return None;
        }
        let root = local.collection_dir(account);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || collect(root, account, rx, out));
        Some(Self(tx))
    }

    pub fn update(&self, games: &[Game]) {
        let _ = self.0.send(games.iter().map(|game| game.id).collect());
    }
}

fn collect(root: PathBuf, account: u32, rx: Receiver<Vec<u64>>, out: async_channel::Sender<Event>) {
    let mut ids = Vec::new();
    let mut retry = HashMap::new();
    let mut next = Instant::now();
    let mut allowed = next;
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(latest) => {
                ids = latest;
                retry.retain(|id, _| ids.contains(id));
                next = allowed;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        let pending = ids.iter().copied().find(|id| {
            retry.get(id).is_none_or(|at| now >= *at) && !metadata_path(&root, *id).is_file()
        });
        let Some(id) = pending else {
            next = now + Duration::from_secs(60);
            continue;
        };
        let delay = match metadata(&root, account, id) {
            Ok(_) => {
                let _ = out.send_blocking(Event::Archived(id));
                2
            }
            Err(error) => {
                eprintln!("Could not archive match {id}: {error:#}");
                retry.insert(id, now + Duration::from_secs(600));
                match error.downcast_ref::<ureq::Error>() {
                    Some(ureq::Error::StatusCode(404)) => 2,
                    _ => 60,
                }
            }
        };
        allowed = Instant::now() + Duration::from_secs(delay);
        next = allowed;
    }
}

fn metadata_path(root: &Path, id: u64) -> PathBuf {
    root.join(id.to_string()).join("metadata.json.zst")
}

#[derive(Deserialize)]
struct Metadata {
    match_info: MatchInfo,
}

#[derive(Deserialize)]
struct MatchInfo {
    match_id: u64,
    players: Vec<Participant>,
}

#[derive(Deserialize)]
struct Participant {
    account_id: Option<u32>,
}

fn validate(bytes: &[u8], account: u32, id: u64) -> Result<()> {
    let info = serde_json::from_slice::<Metadata>(bytes)?.match_info;
    ensure!(info.match_id == id, "wrong match ID");
    ensure!(
        info.players.iter().any(|p| p.account_id == Some(account)),
        "account absent from match"
    );
    Ok(())
}

fn lock(dir: &Path, name: &str) -> Result<fs::File> {
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(name))?;
    file.try_lock()?;
    Ok(file)
}

fn archive(
    root: &Path,
    account: u32,
    id: u64,
    fetch: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<PathBuf> {
    let path = metadata_path(root, id);
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let _lock = lock(dir, "metadata.lock")?;
    if !path.is_file() {
        let bytes = fetch()?;
        validate(&bytes, account, id)?;
        let temp = dir.join("metadata.tmp");
        fs::write(&temp, zstd::bulk::compress(&bytes, 3)?)?;
        fs::rename(temp, &path)?;
    }
    Ok(dir.to_owned())
}

fn metadata(root: &Path, account: u32, id: u64) -> Result<PathBuf> {
    archive(root, account, id, || crate::api::full_metadata(id))
}

pub fn command(args: Vec<OsString>) -> Result<()> {
    let usage = "Usage: deadlock-lab --collect-match MATCH_ID [--replay | --events]";
    let id = args
        .first()
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|id| *id > 0)
        .context(usage)?;
    ensure!(
        args.len() == 1 || (args.len() == 2 && (args[1] == "--replay" || args[1] == "--events")),
        usage
    );
    let local = Local::discover();
    let account = local
        .account()
        .context("Set DEADLOCK_ACCOUNT or choose an account in Deadlock Lab")?;
    let dir = metadata(&local.collection_dir(account), account, id)?;
    println!("{}", dir.display());
    if args.len() == 2 {
        if args[1] == "--replay" {
            replay::download(&dir, id)?;
        } else {
            replay::events(&dir, id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_checks_identity_and_preserves_the_original_response_once() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let bytes = br#"{"match_info":{"match_id":42,"players":[{"account_id":7}],"future_data":[1,null,3]}}"#;
        let fetch = || Ok(bytes.to_vec());
        assert!(archive(root, 7, 41, fetch).is_err());
        assert!(archive(root, 8, 42, fetch).is_err());
        assert!(!metadata_path(root, 42).exists());
        archive(root, 7, 42, fetch).unwrap();
        archive(root, 7, 42, || panic!("already archived")).unwrap();
        let compressed = fs::read(metadata_path(root, 42)).unwrap();
        assert_eq!(zstd::decode_all(&compressed[..]).unwrap(), bytes);
    }
}
