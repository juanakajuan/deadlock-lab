use std::{
    collections::HashMap,
    time::{Duration, Instant, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    local::Local,
    performance::{BaselineKey, BaselineMap, HeroBaseline},
};

const KEY: &str = "hero-averages-v1.json";
const LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);
const RETRY_DELAY: Duration = Duration::from_secs(10 * 60);

pub struct HeroAverages {
    pub heroes: HashMap<u32, HeroBaseline>,
    pub complete: bool,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    key: BaselineKey,
    fetched_at: u64,
    heroes: HashMap<u32, HeroBaseline>,
}

#[derive(Default)]
pub struct Averages {
    baselines: BaselineMap,
    fetched_at: HashMap<BaselineKey, u64>,
    retry_at: HashMap<BaselineKey, Instant>,
}

impl Averages {
    pub fn load(local: &Local) -> Self {
        let entries: Vec<Entry> = local.load(KEY).ok().flatten().unwrap_or_default();
        let mut averages = Self::default();
        for entry in entries {
            averages.fetched_at.insert(entry.key, entry.fetched_at);
            averages.baselines.insert(entry.key, entry.heroes);
        }
        averages
    }

    pub fn baselines(&self) -> &BaselineMap {
        &self.baselines
    }

    pub fn due(&self, key: BaselineKey) -> bool {
        let fresh = self.fetched_at.get(&key).is_some_and(|&at| {
            unix_now()
                .checked_sub(at)
                .is_some_and(|age| age < LIFETIME.as_secs())
        });
        let waiting = self
            .retry_at
            .get(&key)
            .is_some_and(|&at| Instant::now() < at);
        !fresh && !waiting
    }

    pub fn retry_now(&mut self) {
        self.retry_at.clear();
    }

    pub fn record(
        &mut self,
        key: BaselineKey,
        result: anyhow::Result<HeroAverages>,
        local: &Local,
    ) -> bool {
        let complete = result.as_ref().is_ok_and(|averages| averages.complete);
        if complete {
            self.retry_at.remove(&key);
            self.fetched_at.insert(key, unix_now());
        } else {
            self.retry_at.insert(key, Instant::now() + RETRY_DELAY);
        }
        let Ok(HeroAverages { heroes, .. }) = result else {
            return false;
        };
        if heroes.is_empty() || !complete && self.fetched_at.contains_key(&key) {
            return false;
        }
        let changed = self.baselines.get(&key) != Some(&heroes);
        self.baselines.insert(key, heroes);
        if complete {
            self.save(local);
        }
        changed
    }

    fn save(&self, local: &Local) {
        let entries: Vec<Entry> = self
            .fetched_at
            .iter()
            .filter_map(|(&key, &fetched_at)| {
                Some(Entry {
                    key,
                    fetched_at,
                    heroes: self.baselines.get(&key)?.clone(),
                })
            })
            .collect();
        let _ = local.save(KEY, &entries);
    }
}

fn unix_now() -> u64 {
    UNIX_EPOCH.elapsed().unwrap_or_default().as_secs()
}
