use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

const GAME_MODE_NORMAL: u32 = 1;
const GAME_MODE_STREET_BRAWL: u32 = 4;
const MATCH_MODE_RANKED: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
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

static UPGRADES: LazyLock<HashMap<u32, Upgrade>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/upgrades.json")).expect("bundled upgrades")
});

pub fn upgrade(id: u32) -> Option<&'static Upgrade> {
    UPGRADES.get(&id)
}

pub fn upgrade_ids() -> impl Iterator<Item = u32> {
    UPGRADES.keys().copied()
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
    pub match_mode: Option<u32>,
    pub me: Player,
    pub roster: Option<Vec<Player>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Vec<Moment>>,
    #[serde(default, rename = "details_with_raw_inventory")]
    pub details_checked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked_badge: Option<Rank>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked_delta: Option<i32>,
}

#[cfg(test)]
pub(crate) fn test_game(id: u64, hero: u32, won: bool) -> Game {
    Game {
        id,
        start: i64::try_from(id).unwrap() * 1000,
        duration: 600,
        mode: 1,
        match_mode: None,
        winner: if won { Team::Amber } else { Team::Sapphire },
        me: Player {
            account: 1,
            outcome: None,
            hero,
            team: Team::Amber,
            kills: 2,
            deaths: 5,
            assists: 4,
            souls: 10000,
            last_hits: 42,
            damage: None,
            healing: None,
            level: None,
            denies: None,
            damage_taken: None,
            boss_damage: None,
            award: None,
            items: None,
        },
        roster: None,
        timeline: None,
        details_checked: true,
        ranked_badge: None,
        ranked_delta: None,
    }
}

impl Game {
    pub fn per_minute(&self, value: u32) -> Option<f64> {
        (self.duration > 0).then(|| f64::from(value) * 60. / f64::from(self.duration))
    }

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

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Rank {
    badge: u8,
}

#[derive(Deserialize)]
struct RankMeta {
    name: &'static str,
}

impl Rank {
    pub fn from_badge(badge: u32) -> Option<Self> {
        let badge = u8::try_from(badge).ok()?;
        let tier = badge / 10;
        let subrank = badge % 10;
        ((1..=11).contains(&tier) && (1..=6).contains(&subrank)).then_some(Self { badge })
    }

    pub fn badge(self) -> u8 {
        self.badge
    }

    pub fn tier(self) -> u8 {
        self.badge / 10
    }

    pub fn subrank(self) -> u8 {
        self.badge % 10
    }

    pub fn tier_name(self) -> &'static str {
        static RANKS: LazyLock<HashMap<u8, RankMeta>> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../assets/ranks.json")).expect("bundled ranks")
        });
        RANKS.get(&self.tier()).map_or("", |meta| meta.name)
    }

    pub fn subrank_roman(self) -> &'static str {
        ["I", "II", "III", "IV", "V", "VI"][usize::from(self.subrank() - 1)]
    }

    pub fn label(self) -> String {
        format!("{} {}", self.tier_name(), self.subrank_roman())
    }

    pub fn asset_path(self) -> String {
        format!("ranks/{}.webp", self.badge)
    }
}

impl TryFrom<u32> for Rank {
    type Error = &'static str;

    fn try_from(badge: u32) -> Result<Self, Self::Error> {
        Self::from_badge(badge).ok_or("invalid Deadlock rank badge")
    }
}

impl From<Rank> for u32 {
    fn from(rank: Rank) -> Self {
        u32::from(rank.badge)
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

    fn cached_game() -> Game {
        serde_json::from_value(json!({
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
        .unwrap()
    }

    #[test]
    fn legacy_cached_game_without_match_mode_deserializes() {
        let cached = cached_game();
        assert_eq!(cached.match_mode, None);
        assert_eq!(cached.timeline, None);
        assert_eq!(cached.ranked_badge, None);
        assert_eq!(cached.ranked_delta, None);
        assert_eq!(cached.game_mode(), GameMode::Standard);
    }

    #[test]
    fn ranked_badge_and_delta_round_trip_through_game_cache() {
        let mut cached = cached_game();
        cached.match_mode = Some(4);
        cached.ranked_badge = Rank::from_badge(43);
        cached.ranked_delta = Some(-175);
        let saved = serde_json::to_vec(&cached).unwrap();
        let loaded: Game = serde_json::from_slice(&saved).unwrap();
        assert_eq!(loaded.ranked_badge.map(Rank::badge), Some(43));
        assert_eq!(loaded.ranked_delta, Some(-175));
    }

    #[test]
    fn rank_validates_badges_formats_labels_orders_and_round_trips_serde() {
        for invalid in [0, 1, 10, 17, 20, 110, 117, 121, 255, u32::MAX] {
            assert_eq!(Rank::from_badge(invalid), None, "badge {invalid}");
            assert!(serde_json::from_value::<Rank>(json!(invalid)).is_err());
        }

        let initiate = Rank::from_badge(11).unwrap();
        let phantom = Rank::from_badge(93).unwrap();
        let eternus = Rank::from_badge(116).unwrap();

        assert_eq!(
            (initiate.badge(), initiate.tier(), initiate.subrank()),
            (11, 1, 1)
        );
        assert_eq!(initiate.label(), "Initiate I");
        assert_eq!(initiate.asset_path(), "ranks/11.webp");

        assert_eq!(
            (phantom.badge(), phantom.tier(), phantom.subrank()),
            (93, 9, 3)
        );
        assert_eq!(phantom.label(), "Phantom III");
        assert_eq!(phantom.asset_path(), "ranks/93.webp");

        assert_eq!(
            (eternus.badge(), eternus.tier(), eternus.subrank()),
            (116, 11, 6)
        );
        assert_eq!(eternus.label(), "Eternus VI");
        assert_eq!(eternus.asset_path(), "ranks/116.webp");

        assert!(initiate < phantom);
        assert!(phantom < eternus);

        let encoded = serde_json::to_value(phantom).unwrap();
        assert_eq!(encoded, json!(93));
        let decoded: Rank = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded, phantom);
    }
}
