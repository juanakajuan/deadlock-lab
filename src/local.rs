use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};

const STEAM_BASE: u64 = 76_561_197_960_265_728;

pub fn account_id(input: &str) -> Option<u32> {
    let text = input.trim();
    let profile = text.contains('/');
    let digits = if profile {
        let url = text
            .strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))
            .unwrap_or(text);
        url.strip_prefix("www.")
            .unwrap_or(url)
            .strip_prefix("steamcommunity.com/profiles/")?
            .split(['?', '#'])
            .next()?
            .trim_end_matches('/')
    } else {
        text
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<u64>().ok()?;
    let id = if profile || number >= STEAM_BASE {
        number.checked_sub(STEAM_BASE)?
    } else {
        number
    };
    u32::try_from(id).ok().filter(|n| *n != 0)
}

fn game_dir(home: &Path) -> Option<PathBuf> {
    [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("Library/Application Support/Steam"),
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
    ]
    .into_iter()
    .map(|dir| dir.join("steamapps/common/Deadlock/game/citadel"))
    .find(|dir| dir.is_dir())
}

fn latest_account(dir: &Path) -> Option<u32> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name();
            let file = file.to_str()?;
            let id = file
                .strip_prefix("account_")
                .and_then(|s| s.strip_suffix(".stats"))
                .or_else(|| file.strip_prefix("cache_")?.strip_suffix(".soc"))?;
            Some((entry.metadata().ok()?.modified().ok()?, account_id(id)?))
        })
        .max()
        .map(|(_, account)| account)
}

#[derive(Clone)]
pub struct Local {
    pub log: Option<PathBuf>,
    pub detected: Option<u32>,
    data: PathBuf,
}

impl Local {
    pub fn discover() -> Self {
        let home = env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let log = env::var_os("DEADLOCK_LOG")
            .map(PathBuf::from)
            .or_else(|| game_dir(&home).map(|dir| dir.join("console.log")));
        let detected = log
            .as_deref()
            .and_then(Path::parent)
            .and_then(latest_account);
        let data = env::var_os("XDG_DATA_HOME")
            .or_else(|| env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
            .join("deadlock-lab");
        Self {
            log,
            detected,
            data,
        }
    }

    #[cfg(test)]
    pub fn in_dir(data: PathBuf) -> Self {
        Self {
            log: None,
            detected: None,
            data,
        }
    }

    pub fn ingest_path(&self, account: u32) -> Option<PathBuf> {
        (self.detected == Some(account)).then(|| {
            self.data
                .with_file_name("deadlock-api-ingest")
                .join("fetched-salts.jsonl")
        })
    }

    pub fn account(&self) -> Option<u32> {
        env::var("DEADLOCK_ACCOUNT")
            .ok()
            .as_deref()
            .and_then(account_id)
            .or_else(|| {
                self.load::<u32>("account")
                    .ok()
                    .flatten()
                    .filter(|n| *n > 0)
            })
            .or(self.detected)
    }

    pub fn load<T: DeserializeOwned>(&self, key: &str) -> io::Result<Option<T>> {
        match fs::read(self.data.join(key)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, key: &str, value: &impl Serialize) -> io::Result<()> {
        fs::create_dir_all(&self.data)?;
        let temp = self.data.join(format!("{key}.{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec(value)?)?;
        fs::rename(temp, self.data.join(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires DEADLOCK_ACCOUNT and a published DEADLOCK_MATCH, uses the live API"]
    fn local_postgame_resolves_without_profile_history() -> anyhow::Result<()> {
        check_direct_lookup(false)
    }

    #[test]
    #[ignore = "requires DEADLOCK_ACCOUNT and a published DEADLOCK_MATCH, uses the live API"]
    fn stale_console_uses_ingest_without_profile_history() -> anyhow::Result<()> {
        check_direct_lookup(true)
    }

    fn check_direct_lookup(ingest: bool) -> anyhow::Result<()> {
        use crate::{
            averages::Averages,
            feed::{Event, Feed},
        };
        use std::{
            io::Write,
            time::{Duration, Instant},
        };

        let account = account_id(&env::var("DEADLOCK_ACCOUNT")?).expect("Steam account");
        let id = env::var("DEADLOCK_MATCH")?.parse::<u64>()?;
        let dir = tempfile::tempdir()?;
        let log = dir.path().join("console.log");
        let mut file = fs::File::create(&log)?;
        let helper = dir.path().join("deadlock-api-ingest");
        fs::create_dir(&helper)?;
        if ingest {
            writeln!(file, "ShutdownSource2Logging")?;
            file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(3600))?;
            fs::write(dir.path().join(format!("account_{account}.stats")), [])?;
        }
        let local = Local {
            log: Some(log),
            detected: Some(account),
            data: dir.path().join("deadlock-lab"),
        };
        let (mut feed, events) = Feed::connect(account, &local, Averages::default());

        let start = Instant::now();
        let mut appended = false;
        while start.elapsed() < Duration::from_secs(20) {
            let event = events.recv_blocking()?;
            match event {
                Event::History(_) => continue,
                Event::Tick { .. } if !appended => {
                    if ingest {
                        let now = chrono::Utc::now().timestamp();
                        let line = serde_json::json!({"match_id": id, "ingested_at": now});
                        fs::write(helper.join("fetched-salts.jsonl"), format!("{line}\n"))?;
                    } else {
                        writeln!(file, "Lobby 1 for Match {id} created")?;
                        writeln!(file, "OnGameStateChanged: PostGame (8)")?;
                    }
                    appended = true;
                }
                _ => {}
            }
            feed.apply(event, &local);
            if ingest {
                assert_eq!(
                    feed.pending(),
                    None,
                    "unverified hints are not user matches"
                );
                assert_ne!(
                    feed.source,
                    crate::feed::SyncSource::Console,
                    "old log marked active"
                );
            }
            if let Some(game) = feed.game() {
                assert_eq!(game.id, id);
                assert_eq!(game.me.account, account);
                assert!(game.players().len() >= 2);
                assert_eq!(feed.pending(), None);
                return Ok(());
            }
        }
        anyhow::bail!("no scoreboard after the local PostGame event")
    }

    #[test]
    fn custom_builds_survive_reopening_and_failed_saves_protect_existing_data() {
        use crate::builds::Library;
        let dir = tempfile::tempdir().unwrap();
        let local = Local {
            data: dir.path().into(),
            detected: None,
            log: None,
        };
        let mut library = Library::load(&local);
        library.draft.name = "Dynamo".into();
        library.draft.add(0, 968099481);
        library.save(&local).unwrap();
        library.open(None);
        library.draft.name = "Fast".into();
        library.draft.add(2, 7409189);
        library.save(&local).unwrap();
        let mut reopened = Library::load(&local);
        reopened.open(Some(0));
        assert_eq!(reopened.draft.stages[0], [968099481]);
        reopened.draft.name = "Lane".into();
        reopened.save(&local).unwrap();
        assert!(library.delete(&local).is_err());
        reopened.delete(&local).unwrap();
        assert_eq!(Library::load(&local).entries, [library.draft]);
        let file = dir.path().join("builds.json");
        fs::write(&file, b"{").unwrap();
        let mut broken = Library::load(&local);
        assert!(broken.unreadable);
        broken.draft.name = "Keep".into();
        broken.draft.add(1, 123);
        assert!(broken.save(&local).is_err());
        assert!(broken.dirty());
        assert_eq!(fs::read(file).unwrap(), b"{");
    }

    #[test]
    fn missing_and_unreadable_caches_are_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let local = Local {
            data: dir.path().into(),
            detected: None,
            log: None,
        };
        assert!(
            local
                .load::<crate::feed::Library>("1.json")
                .unwrap()
                .is_none()
        );
        fs::write(dir.path().join("1.json"), b"{").unwrap();
        assert!(local.load::<crate::feed::Library>("1.json").is_err());
    }

    #[test]
    fn accepts_account_numbers_and_numeric_steam_profiles() {
        assert_eq!(account_id(" 123 "), Some(123));
        assert_eq!(
            account_id("https://steamcommunity.com/profiles/76561197960265851/"),
            Some(123)
        );
        assert_eq!(
            account_id("https://steamcommunity.com/profiles/76561197960265851/?l=english"),
            Some(123)
        );
        for invalid in [
            "0",
            "not-an-id",
            "https://example.com/profiles/123",
            "https://steamcommunity.com/id/123",
            "https://steamcommunity.com/profiles/123",
            "12/34",
            "+123",
            "4294967296",
            "76561197960265728",
            "76561202255233024",
        ] {
            assert_eq!(account_id(invalid), None);
        }
    }
}
