use serde::{Deserialize, Serialize};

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

impl Award {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mvp => "MVP",
            Self::KeyPlayer => "Key Player",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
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
    pub award: Option<Award>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub id: u64,
    pub start: i64,
    pub duration: u32,
    pub winner: Team,
    pub mode: u32,
    pub me: Player,
    pub roster: Option<Vec<Player>>,
    #[serde(default)]
    pub awards_checked: bool,
}

impl Game {
    pub fn players(&self) -> &[Player] {
        self.roster.as_deref().unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub account: u32,
    pub name: String,
}
