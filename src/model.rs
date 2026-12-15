use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

const GAME_MODE_NORMAL: u32 = 1;
const GAME_MODE_STREET_BRAWL: u32 = 4;
const MATCH_MODE_RANKED: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GameMode {
    Standard,
    Ranked,
    StreetBrawl,
    Other(u32),
}

impl GameMode {
    pub const KNOWN: [Self; 3] = [Self::Standard, Self::Ranked, Self::StreetBrawl];

    pub fn from_raw(mode: u32, match_mode: Option<u32>) -> Self {
        match (mode, match_mode) {
            (GAME_MODE_NORMAL, Some(MATCH_MODE_RANKED)) => Self::Ranked,
            (GAME_MODE_NORMAL, _) => Self::Standard,
            (GAME_MODE_STREET_BRAWL, _) => Self::StreetBrawl,
            (other, _) => Self::Other(other),
        }
    }

    pub fn label(self) -> Cow<'static, str> {
        match self {
            Self::Standard => Cow::Borrowed("Standard"),
            Self::Ranked => Cow::Borrowed("Ranked"),
            Self::StreetBrawl => Cow::Borrowed("Street Brawl"),
            Self::Other(id) => Cow::Owned(format!("Deadlock #{id}")),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Team {
    Amber,
    Sapphire,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Award {
    Mvp,
    KeyPlayer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    Win,
    Loss,
    Penalized,
    PartyPenalty,
    NotScored,
}

impl Award {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mvp => "MVP",
            Self::KeyPlayer => "Key Player",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Weapon,
    Spirit,
    Vitality,
}

#[derive(Deserialize)]
pub struct Upgrade {
    pub name: &'static str,
    pub cost: u32,
    pub kind: ItemKind,
}

pub fn upgrade(id: u32) -> Option<&'static Upgrade> {
    static UPGRADES: LazyLock<HashMap<u32, Upgrade>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../assets/upgrades.json")).expect("bundled upgrades")
    });
    UPGRADES.get(&id)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub outcome: Option<Outcome>,
    pub account: u32,
    pub hero: u32,
    pub team: Team,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub souls: u32,
    pub last_hits: u32,
    pub damage: Option<u32>,
    pub healing: Option<u32>,
    pub level: Option<u32>,
    pub denies: Option<u32>,
    pub damage_taken: Option<u32>,
    pub boss_damage: Option<u32>,
    pub award: Option<Award>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<u32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub at: u32,
    pub event: MatchEvent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MatchEvent {
    Souls { amber_lead: i64, changed: bool },
    Purchase(String),
    Destroyed { owner: Team, objective: String },
    MidBoss { killed_by: Team },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub id: u64,
    pub start: i64,
    pub duration: u32,
    pub winner: Team,
    pub mode: u32,
    #[serde(default)]
    pub match_mode: Option<u32>,
    pub me: Player,
    pub roster: Option<Vec<Player>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Vec<Moment>>,
    #[serde(default)]
    pub details_checked: bool,
}

impl Game {
    pub fn result(&self) -> Outcome {
        self.me.outcome.unwrap_or(if self.winner == self.me.team {
            Outcome::Win
        } else {
            Outcome::Loss
        })
    }

    pub fn players(&self) -> &[Player] {
        self.roster.as_deref().unwrap_or_default()
    }

    pub fn game_mode(&self) -> GameMode {
        GameMode::from_raw(self.mode, self.match_mode)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub account: u32,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn game_mode_classifies_and_labels_ranked_standard_street_brawl_and_other() {
        let cases = [
            (1, Some(4), GameMode::Ranked, "Ranked"),
            (1, Some(1), GameMode::Standard, "Standard"),
            (1, None, GameMode::Standard, "Standard"),
            (4, Some(4), GameMode::StreetBrawl, "Street Brawl"),
            (4, None, GameMode::StreetBrawl, "Street Brawl"),
            (12, Some(4), GameMode::Other(12), "Deadlock #12"),
            (0, None, GameMode::Other(0), "Deadlock #0"),
        ];
        for (mode, match_mode, expected, label) in cases {
            let parsed = GameMode::from_raw(mode, match_mode);
            assert_eq!(parsed, expected);
            assert_eq!(parsed.label(), label);
        }
    }

    #[test]
    fn legacy_cached_game_without_match_mode_deserializes() {
        let cached: Game = serde_json::from_value(json!({
            "id": 42,
            "start": 100,
            "duration": 600,
            "winner": "Amber",
            "mode": 1,
            "me": {
                "account": 5,
                "hero": 7,
                "team": "Amber",
                "kills": 4,
                "deaths": 2,
                "assists": 6,
                "souls": 15000,
                "last_hits": 40,
                "damage": 12000,
                "healing": 500
            },
            "roster": null
        }))
        .unwrap();
        assert_eq!(cached.match_mode, None);
        assert_eq!(cached.timeline, None);
        assert_eq!(cached.game_mode(), GameMode::Standard);
    }
}
