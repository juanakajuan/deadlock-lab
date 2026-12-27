mod code;

use serde::{Deserialize, Serialize};

use crate::local::Local;
use crate::model::{Game, Outcome};

pub const STAGES: [&str; 4] = ["Early game", "Mid game", "Late game", "Situational"];
pub const NAME_BYTES: usize = 64;
pub const MIN_GAMES: usize = 5;
const KEY: &str = "builds.json";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Build {
    pub hero: u32,
    pub name: String,
    pub stages: [Vec<u32>; STAGES.len()],
}

impl Default for Build {
    fn default() -> Self {
        Self {
            hero: 11,
            name: String::new(),
            stages: Default::default(),
        }
    }
}

impl Build {
    pub fn items(&self) -> impl Iterator<Item = u32> + '_ {
        self.stages.iter().flatten().copied()
    }

    pub fn core_items(&self) -> impl Iterator<Item = u32> + '_ {
        self.stages[..STAGES.len() - 1].iter().flatten().copied()
    }

    pub fn matches(&self, game: &Game) -> bool {
        if game.me.hero != self.hero || !matches!(game.result(), Outcome::Win | Outcome::Loss) {
            return false;
        }
        let Some(final_items) = &game.me.items else {
            return false;
        };
        let core: Vec<u32> = self.core_items().collect();
        !core.is_empty() && core.iter().all(|id| final_items.contains(id))
    }

    pub fn record(&self, games: &[Game]) -> Record {
        let mut record = Record::default();
        for game in games.iter().filter(|game| self.matches(game)) {
            record.games += 1;
            record.wins += usize::from(game.result() == Outcome::Win);
        }
        record
    }

    pub fn add(&mut self, stage: usize, id: u32) {
        if !self.items().any(|item| item == id) {
            self.stages[stage].push(id);
        }
    }

    pub fn move_item(&mut self, stage: usize, index: usize, down: bool) {
        let items = &mut self.stages[stage];
        if down && index + 1 < items.len() {
            items.swap(index, index + 1);
        } else if !down && index > 0 {
            items.swap(index, index - 1);
        } else if down && stage + 1 < STAGES.len() {
            let item = items.remove(index);
            self.stages[stage + 1].insert(0, item);
        } else if !down && stage > 0 {
            let item = items.remove(index);
            self.stages[stage - 1].push(item);
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() || self.name.len() > NAME_BYTES {
            return Err("Enter a build name (up to 64 bytes).");
        }
        if self.items().next().is_none() {
            return Err("Choose an item from the shop first.");
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub games: usize,
    pub wins: usize,
}

impl Record {
    pub fn losses(&self) -> usize {
        self.games - self.wins
    }

    pub fn win_rate(&self) -> Option<f64> {
        (self.games >= MIN_GAMES).then(|| 100. * self.wins as f64 / self.games as f64)
    }
}

pub struct Library {
    pub entries: Vec<Build>,
    pub selected: Option<usize>,
    pub draft: Build,
    pub unreadable: bool,
}

impl Library {
    pub fn load(local: &Local) -> Self {
        let entries = local.load(KEY);
        Self {
            unreadable: entries.is_err(),
            entries: entries.ok().flatten().unwrap_or_default(),
            selected: None,
            draft: Build::default(),
        }
    }

    pub fn open(&mut self, index: Option<usize>) {
        self.selected = index;
        self.draft = index.map(|i| self.entries[i].clone()).unwrap_or_default();
    }

    pub fn dirty(&self) -> bool {
        match self.selected {
            Some(i) => self.entries[i] != self.draft,
            None => !self.draft.name.is_empty() || self.draft.items().next().is_some(),
        }
    }

    pub fn save(&mut self, local: &Local) -> Result<(), &'static str> {
        self.draft.validate()?;
        let mut entries = self.entries.clone();
        let index = self.selected.unwrap_or(entries.len());
        let mut build = self.draft.clone();
        build.name = build.name.trim().to_owned();
        if entries.iter().enumerate().any(|(i, other)| {
            i != index && other.hero == build.hero && other.name.eq_ignore_ascii_case(&build.name)
        }) {
            return Err("That hero already has a build with this name.");
        }
        if index == entries.len() {
            entries.push(build);
        } else {
            entries[index] = build;
        }
        self.store(local, entries)?;
        self.open(Some(index));
        Ok(())
    }

    pub fn delete(&mut self, local: &Local) -> Result<(), &'static str> {
        let Some(index) = self.selected else {
            return Ok(());
        };
        let mut entries = self.entries.clone();
        entries.remove(index);
        self.store(local, entries)?;
        self.open(None);
        Ok(())
    }

    fn store(&mut self, local: &Local, entries: Vec<Build>) -> Result<(), &'static str> {
        let disk = local
            .load::<Vec<Build>>(KEY)
            .map_err(|_| "Cannot read builds.json. Saving paused.")?;
        if self.unreadable || disk.unwrap_or_default() != self.entries {
            return Err("Build library changed. Restart before saving.");
        }
        local
            .save(KEY, &entries)
            .map_err(|_| "Cannot write builds.json. Edits kept in this window.")?;
        self.entries = entries;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: u64, hero: u32, won: bool, items: Option<Vec<u32>>) -> Game {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "start": id,
            "duration": 600,
            "winner": if won { "Amber" } else { "Sapphire" },
            "mode": 1,
            "me": {
                "account": 1, "hero": hero, "team": "Amber",
                "kills": 1, "deaths": 1, "assists": 1, "souls": 1000, "last_hits": 10,
                "items": items
            },
            "roster": null
        }))
        .unwrap()
    }

    #[test]
    fn record_matches_hero_core_items_and_scored_games_only() {
        let mut build = Build {
            hero: 11,
            ..Default::default()
        };
        build.add(0, 100);
        build.add(2, 200);
        build.add(3, 300);
        let mut unscored = game(6, 11, true, Some(vec![100, 200]));
        unscored.me.outcome = Some(Outcome::NotScored);
        let games = vec![
            game(1, 11, true, Some(vec![100, 200])),
            game(2, 11, false, Some(vec![100, 200, 300, 400])),
            game(3, 11, true, Some(vec![100])),
            game(4, 11, true, Some(vec![100, 200, 300])),
            game(5, 12, true, Some(vec![100, 200])),
            game(6, 11, true, None),
            unscored,
        ];
        let record = build.record(&games);
        assert_eq!(record, Record { games: 3, wins: 2 });
        assert_eq!(record.losses(), 1);
        assert_eq!(record.win_rate(), None);

        let mut situational_only = Build {
            hero: 11,
            ..Default::default()
        };
        situational_only.add(3, 300);
        assert_eq!(situational_only.record(&games).games, 0);
    }

    #[test]
    fn win_rate_requires_minimum_games() {
        let mut build = Build::default();
        build.add(0, 100);
        let games: Vec<_> = (1..MIN_GAMES as u64)
            .map(|id| game(id, build.hero, true, Some(vec![100])))
            .collect();
        let record = build.record(&games);
        assert_eq!(record.games, MIN_GAMES - 1);
        assert_eq!(record.win_rate(), None);

        let mut games = games;
        games.push(game(99, build.hero, false, Some(vec![100])));
        let record = build.record(&games);
        assert_eq!(record.games, MIN_GAMES);
        assert_eq!(record.wins, MIN_GAMES - 1);
        assert!((record.win_rate().unwrap() - 80.).abs() < 1e-9);
    }

    #[test]
    fn moving_across_stages_preserves_purchase_order_and_uniqueness() {
        let mut build = Build::default();
        build.add(0, 8);
        build.add(0, 3);
        build.add(1, 5);
        build.add(2, 3);
        build.move_item(0, 0, true);
        build.move_item(0, 1, true);
        assert_eq!(build.stages, [vec![3], vec![8, 5], vec![], vec![]]);
        build.move_item(1, 0, false);
        assert_eq!(build.stages, [vec![3, 8], vec![5], vec![], vec![]]);
    }
}
