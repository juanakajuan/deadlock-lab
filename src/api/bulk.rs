use std::time::Duration;

use anyhow::{Result, ensure};
use chrono::NaiveDateTime;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{Line, MatchInfo, Stats, get_within, timeline};
use crate::model;

const MATCH_COLUMNS: &str = "start_time,duration_s,winning_team,game_mode,match_mode,\
    objectives.destroyed_time_s,objectives.team,objectives.team_objective,\
    mid_boss.destroyed_time_s,mid_boss.team_killed";
const PLAYER_COLUMNS: &str = "player_slot,account_id,hero_id,team,kills,deaths,assists,net_worth,\
    last_hits,denies,player_level,player_match_outcome,mvp_rank,\
    items.game_time_s,items.item_id,items.sold_time_s,\
    stats.time_stamp_s,stats.net_worth,stats.player_damage,stats.player_healing,\
    stats.player_damage_taken,stats.boss_damage";

#[derive(Clone, Copy, Deserialize)]
enum Team {
    Team0,
    Team1,
}

impl From<Team> for model::Team {
    fn from(team: Team) -> Self {
        match team {
            Team::Team0 => Self::Amber,
            Team::Team1 => Self::Sapphire,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum GameMode {
    Normal = 1,
    StreetBrawl = 4,
}

impl GameMode {
    fn roster_size(self) -> usize {
        match self {
            Self::Normal => 12,
            Self::StreetBrawl => 8,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum MatchMode {
    Unranked = 1,
    Ranked = 4,
}

#[derive(Clone, Copy, Deserialize)]
enum Outcome {
    Invalid = 0,
    Win = 1,
    Loss = 2,
    Penalized = 3,
    PenalizedParty = 4,
    NotScored = 5,
}

#[derive(Clone, Copy, Deserialize)]
enum Objective {
    Core = 0,
    Tier1Lane1 = 1,
    Tier1Lane2 = 2,
    Tier1Lane3 = 3,
    Tier1Lane4 = 4,
    Tier2Lane1 = 5,
    Tier2Lane2 = 6,
    Tier2Lane3 = 7,
    Tier2Lane4 = 8,
    Titan = 9,
    TitanShieldGenerator1 = 10,
    TitanShieldGenerator2 = 11,
    BarrackBossLane1 = 12,
    BarrackBossLane2 = 13,
    BarrackBossLane3 = 14,
    BarrackBossLane4 = 15,
}

fn timestamp<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    let text = String::deserialize(de)?;
    NaiveDateTime::parse_from_str(&text, "%Y-%m-%d %H:%M:%S")
        .map_err(serde::de::Error::custom)?
        .and_utc()
        .timestamp()
        .try_into()
        .map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct Player {
    player_slot: u32,
    account_id: u32,
    hero_id: u32,
    team: Team,
    kills: u32,
    deaths: u32,
    assists: u32,
    net_worth: u32,
    last_hits: u32,
    denies: Option<u32>,
    player_level: Option<u32>,
    player_match_outcome: Option<Outcome>,
    mvp_rank: Option<u32>,
    items_game_time_s: Vec<u32>,
    items_item_id: Vec<u32>,
    items_sold_time_s: Vec<u32>,
    stats_time_stamp_s: Vec<u32>,
    stats_net_worth: Vec<u32>,
    stats_player_damage: Vec<u32>,
    stats_player_healing: Vec<u32>,
    stats_player_damage_taken: Vec<u32>,
    stats_boss_damage: Vec<u32>,
}

impl TryFrom<Player> for Line {
    type Error = anyhow::Error;

    fn try_from(row: Player) -> Result<Self> {
        let items = row.items_item_id.len();
        ensure!(
            [&row.items_game_time_s, &row.items_sold_time_s]
                .iter()
                .all(|column| column.len() == items),
            "uneven item columns"
        );
        let samples = row.stats_time_stamp_s.len();
        ensure!(
            [
                &row.stats_net_worth,
                &row.stats_player_damage,
                &row.stats_player_healing,
                &row.stats_player_damage_taken,
                &row.stats_boss_damage,
            ]
            .iter()
            .all(|column| column.len() == samples),
            "uneven stat columns"
        );
        Ok(Self {
            account_id: row.account_id,
            hero_id: row.hero_id,
            team: row.team.into(),
            kills: row.kills,
            deaths: row.deaths,
            assists: row.assists,
            net_worth: row.net_worth,
            last_hits: row.last_hits,
            level: row.player_level,
            denies: row.denies,
            player_match_outcome: row.player_match_outcome.map(|outcome| outcome as i32),
            stats: Some(
                (0..samples)
                    .map(|i| Stats {
                        time_stamp_s: Some(row.stats_time_stamp_s[i]),
                        net_worth: Some(row.stats_net_worth[i]),
                        player_damage: Some(row.stats_player_damage[i]),
                        player_healing: Some(row.stats_player_healing[i]),
                        player_damage_taken: Some(row.stats_player_damage_taken[i]),
                        boss_damage: Some(row.stats_boss_damage[i]),
                    })
                    .collect(),
            ),
            items: (0..items)
                .map(|i| timeline::Item {
                    item_id: row.items_item_id[i],
                    game_time_s: row.items_game_time_s[i],
                    sold_time_s: Some(row.items_sold_time_s[i]),
                })
                .collect(),
            mvp_rank: row.mvp_rank,
        })
    }
}

#[derive(Deserialize)]
struct Match {
    match_id: u64,
    #[serde(deserialize_with = "timestamp")]
    start_time: u32,
    duration_s: u32,
    winning_team: Team,
    game_mode: GameMode,
    match_mode: MatchMode,
    objectives_destroyed_time_s: Vec<u32>,
    objectives_team: Vec<Team>,
    objectives_team_objective: Vec<Objective>,
    mid_boss_destroyed_time_s: Vec<u32>,
    mid_boss_team_killed: Vec<Team>,
    players: Vec<Player>,
}

impl TryFrom<Match> for MatchInfo {
    type Error = anyhow::Error;

    fn try_from(mut row: Match) -> Result<Self> {
        ensure!(
            row.players.len() == row.game_mode.roster_size(),
            "incomplete roster"
        );
        let objectives = row.objectives_destroyed_time_s.len();
        ensure!(
            row.objectives_team.len() == objectives
                && row.objectives_team_objective.len() == objectives
                && row.mid_boss_team_killed.len() == row.mid_boss_destroyed_time_s.len(),
            "uneven objective columns"
        );
        row.players.sort_by_key(|player| player.player_slot);
        Ok(Self {
            match_id: row.match_id,
            start_time: row.start_time,
            duration_s: row.duration_s,
            winning_team: row.winning_team.into(),
            game_mode: row.game_mode as u32,
            match_mode: Some(row.match_mode as u32),
            ranked_display_badge: None,
            ranked_delta: None,
            players: row
                .players
                .into_iter()
                .map(Line::try_from)
                .collect::<Result<_>>()?,
            objectives: (0..objectives)
                .map(|i| timeline::Objective {
                    destroyed_time_s: row.objectives_destroyed_time_s[i],
                    team: row.objectives_team[i].into(),
                    team_objective_id: row.objectives_team_objective[i] as u32,
                })
                .collect(),
            mid_boss: row
                .mid_boss_destroyed_time_s
                .into_iter()
                .zip(row.mid_boss_team_killed)
                .map(|(destroyed_time_s, team)| timeline::MidBoss {
                    destroyed_time_s,
                    team_killed: team.into(),
                })
                .collect(),
        })
    }
}

fn parse(rows: Vec<Value>) -> Vec<MatchInfo> {
    rows.into_iter()
        .filter_map(|row| serde_json::from_value::<Match>(row).ok()?.try_into().ok())
        .collect()
}

fn none_found(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref(), Some(ureq::Error::StatusCode(404)))
}

pub(super) fn matches(ids: &[u64], timeout: Duration) -> Result<Vec<MatchInfo>> {
    let query = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let path = format!(
        "matches/metadata?match_ids={query}&match_mode=ranked,unranked&include_info=false&include_player_info=false&extra_match_columns={MATCH_COLUMNS}&extra_player_columns={PLAYER_COLUMNS}&limit={}",
        ids.len()
    );
    match get_within(&path, timeout) {
        Err(error) if none_found(&error) => Ok(Vec::new()),
        rows => Ok(parse(rows?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bulk_rows_become_the_same_game_as_metadata_and_unusable_rows_are_dropped() {
        let slots = 1..=8_u32;
        let bulk_players: Vec<_> = slots
            .clone()
            .rev()
            .map(|slot| {
                let mut player = json!({
                    "player_slot": slot, "account_id": slot, "hero_id": 7, "kills": 1,
                    "team": if slot < 5 { "Team0" } else { "Team1" },
                    "deaths": 2, "assists": 3, "net_worth": 900 * slot, "last_hits": 5,
                    "denies": 0, "player_level": 23, "player_match_outcome": "PenalizedParty",
                    "items_game_time_s": [299, 73, 80], "items_item_id": [2064029594, 1998374645, 968099481],
                    "items_sold_time_s": [0, 0, 90],
                    "stats_time_stamp_s": [180, 600], "stats_net_worth": [50 * slot, 900 * slot],
                    "stats_player_damage": [1, 30], "stats_player_healing": [0, 0],
                    "stats_player_damage_taken": [2, 27], "stats_boss_damage": [3, 90]
                });
                if slot == 5 {
                    player["mvp_rank"] = json!(1);
                }
                player
            })
            .collect();
        let bulk = json!({
            "match_id": 42, "start_time": "2024-07-26 13:21:14", "duration_s": 600,
            "winning_team": "Team1", "game_mode": "StreetBrawl", "match_mode": "Unranked",
            "objectives_destroyed_time_s": [415, 0, 500],
            "objectives_team": ["Team0", "Team1", "Team1"],
            "objectives_team_objective": ["Tier1Lane4", "Titan", "BarrackBossLane1"],
            "mid_boss_destroyed_time_s": [550], "mid_boss_team_killed": ["Team0"],
            "players": bulk_players
        });
        let players: Vec<_> = slots
            .map(|slot| {
                json!({
                    "account_id": slot, "team": u32::from(slot > 4), "hero_id": 7, "kills": 1,
                    "deaths": 2, "assists": 3, "net_worth": 900 * slot, "last_hits": 5,
                    "denies": 0, "level": 23, "player_match_outcome": 4,
                    "mvp_rank": (slot == 5).then_some(1),
                    "items": [
                        {"game_time_s": 299, "item_id": 2064029594, "sold_time_s": 0},
                        {"game_time_s": 73, "item_id": 1998374645, "sold_time_s": 0},
                        {"game_time_s": 80, "item_id": 968099481, "sold_time_s": 90}
                    ],
                    "stats": [
                        {"time_stamp_s": 180, "net_worth": 50 * slot, "player_damage": 1},
                        {"time_stamp_s": 600, "net_worth": 900 * slot, "player_damage": 30,
                         "player_healing": 0, "player_damage_taken": 27, "boss_damage": 90}
                    ]
                })
            })
            .collect();
        let metadata: MatchInfo = serde_json::from_value(json!({
            "match_id": 42, "start_time": 1722000074, "duration_s": 600, "winning_team": 1,
            "game_mode": 4, "match_mode": 1, "players": players,
            "objectives": [
                {"team": 0, "team_objective_id": 4, "destroyed_time_s": 415},
                {"team": 1, "team_objective_id": 9, "destroyed_time_s": 0},
                {"team": 1, "team_objective_id": 12, "destroyed_time_s": 500}
            ],
            "mid_boss": [{"team_killed": 0, "destroyed_time_s": 550}]
        }))
        .unwrap();

        let mut short = bulk.clone();
        short["players"].as_array_mut().unwrap().pop();
        let mut unknown = bulk.clone();
        unknown["objectives_team_objective"][0] = json!("Tier9Lane1");
        let mut uneven = bulk.clone();
        uneven["players"][0]["stats_net_worth"] = json!([50]);
        let mut parsed = parse(vec![short, unknown, uneven, bulk]);
        assert_eq!(parsed.len(), 1);
        let game = parsed.pop().unwrap().scoreboard(42, 5).unwrap();
        assert!(game.is_some());
        assert_eq!(game, metadata.scoreboard(42, 5).unwrap());
    }
}
