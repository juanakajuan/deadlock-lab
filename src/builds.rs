mod code;

use serde::{Deserialize, Serialize};

use crate::local::Local;

pub const STAGES: [&str; 4] = ["Early game", "Mid game", "Late game", "Situational"];
pub const NAME_BYTES: usize = 64;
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
