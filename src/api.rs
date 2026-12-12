use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

use crate::model::{Award, Game, Player, Profile, Team};

fn get<T: DeserializeOwned>(path: &str) -> Result<T> {
    Ok(ureq::get(format!("https://api.deadlock-api.com/v1/{path}"))
        .header("User-Agent", "DeadlockLab/0.1")
        .config()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .call()?
        .body_mut()
        .with_config()
        .limit(24 * 1024 * 1024)
        .read_json()?)
}

fn team<'de, D: Deserializer<'de>>(de: D) -> Result<Team, D::Error> {
    match u8::deserialize(de)? {
        0 => Ok(Team::Amber),
        1 => Ok(Team::Sapphire),
        _ => Err(serde::de::Error::custom("invalid Deadlock team")),
    }
}

#[derive(Deserialize)]
struct Header {
    match_id: u64,
    start_time: u32,
    #[serde(alias = "match_duration_s")]
    duration_s: u32,
    #[serde(alias = "match_result", deserialize_with = "team")]
    winning_team: Team,
    game_mode: u32,
    #[serde(default)]
    match_mode: Option<u32>,
}

impl Header {
    fn game(self, me: Player, roster: Option<Vec<Player>>) -> Game {
        Game {
            id: self.match_id,
            start: self.start_time.into(),
            duration: self.duration_s,
            winner: self.winning_team,
            mode: self.game_mode,
            match_mode: self.match_mode,
            me,
            awards_checked: roster.is_some(),
            roster,
        }
    }
}

#[derive(Deserialize)]
struct Stats {
    player_damage: Option<u32>,
    player_healing: Option<u32>,
}

#[derive(Deserialize)]
struct Line {
    account_id: u32,
    hero_id: u32,
    #[serde(alias = "player_team", deserialize_with = "team")]
    team: Team,
    #[serde(alias = "player_kills")]
    kills: u32,
    #[serde(alias = "player_deaths")]
    deaths: u32,
    #[serde(alias = "player_assists")]
    assists: u32,
    net_worth: u32,
    last_hits: u32,
    stats: Option<Vec<Stats>>,
    mvp_rank: Option<u32>,
}

fn award(rank: Option<u32>) -> Option<Award> {
    match rank {
        Some(1) => Some(Award::Mvp),
        Some(2 | 3) => Some(Award::KeyPlayer),
        _ => None,
    }
}

impl Line {
    fn player(self) -> Player {
        let last = self.stats.as_deref().and_then(|stats| stats.last());
        Player {
            account: self.account_id,
            hero: self.hero_id,
            team: self.team,
            kills: self.kills,
            deaths: self.deaths,
            assists: self.assists,
            souls: self.net_worth,
            last_hits: self.last_hits,
            damage: last.and_then(|s| s.player_damage),
            healing: last.and_then(|s| s.player_healing),
            award: award(self.mvp_rank),
        }
    }
}

#[derive(Deserialize)]
struct HistoryEntry {
    #[serde(flatten)]
    header: Header,
    #[serde(flatten)]
    line: Line,
}

fn history_games(rows: Vec<Value>, account: u32) -> Vec<Game> {
    rows.into_iter()
        .filter_map(|row| serde_json::from_value::<HistoryEntry>(row).ok())
        .filter(|row| row.line.account_id == account)
        .map(|row| row.header.game(row.line.player(), None))
        .collect()
}

pub fn history(account: u32) -> Result<Vec<Game>> {
    let rows = get(&format!("players/{account}/match-history"))?;
    Ok(history_games(rows, account))
}

#[derive(Deserialize)]
struct Metadata {
    match_info: MatchInfo,
}

#[derive(Deserialize)]
struct MatchInfo {
    #[serde(flatten)]
    header: Header,
    players: Vec<Line>,
}

impl MatchInfo {
    fn scoreboard(self, id: u64, account: u32) -> Result<Game> {
        ensure!(
            self.header.match_id == id,
            "metadata is for a different match"
        );
        let roster: Vec<_> = self.players.into_iter().map(Line::player).collect();
        let me = roster
            .iter()
            .find(|p| p.account == account)
            .context("tracked player not in match")?;
        ensure!(
            roster.iter().any(|p| p.team != me.team),
            "missing opposing team"
        );
        Ok(self.header.game(me.clone(), Some(roster)))
    }
}

pub fn scoreboard(id: u64, account: u32, steam: bool) -> Result<Game> {
    let metadata: Metadata = get(&format!("matches/{id}/metadata?disable_steam={}", !steam))?;
    metadata.match_info.scoreboard(id, account)
}

#[derive(Deserialize)]
struct BulkPlayer {
    account_id: u32,
    mvp_rank: Option<u32>,
}

#[derive(Deserialize)]
struct BulkMatch {
    match_id: u64,
    players: Vec<BulkPlayer>,
}

fn bulk_awards(rows: Vec<BulkMatch>, account: u32) -> Vec<(u64, Option<Award>)> {
    rows.into_iter()
        .filter_map(|row| {
            let player = row.players.into_iter().find(|p| p.account_id == account)?;
            Some((row.match_id, award(player.mvp_rank)))
        })
        .collect()
}

pub fn awards(account: u32, ids: &[u64]) -> Result<Vec<(u64, Option<Award>)>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let query = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let rows: Vec<BulkMatch> = get(&format!(
        "matches/metadata?match_ids={query}&account_ids={account}&only_filtered_players=true&include_info=false&include_player_info=false&extra_player_columns=mvp_rank&limit={}",
        ids.len()
    ))?;
    Ok(bulk_awards(rows, account))
}

#[derive(Deserialize)]
struct SteamProfile {
    account_id: u32,
    personaname: Option<String>,
}

pub fn profiles(ids: &[u32]) -> Result<Vec<Profile>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let query = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let rows: Vec<SteamProfile> = get(&format!("players/steam?account_ids={query}"))?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let name = row.personaname?;
            (!name.trim().is_empty()).then_some(Profile {
                account: row.account_id,
                name,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn history_keeps_valid_rows_without_inventing_damage() {
        let row = json!({
            "account_id": 5, "match_id": 42, "hero_id": 7, "start_time": 100,
            "game_mode": 3, "match_mode": 9, "match_duration_s": 300, "match_result": 1,
            "player_team": 0, "player_kills": 2, "player_deaths": 3, "player_assists": 4,
            "net_worth": 1000, "last_hits": 12
        });
        let mut bad = row.clone();
        bad["player_kills"] = json!(4294967296_u64);
        let games = history_games(vec![bad, row], 5);
        assert_eq!(games.len(), 1);
        let game = &games[0];
        assert_eq!(
            (game.mode, game.match_mode, game.winner, game.me.team),
            (3, Some(9), Team::Sapphire, Team::Amber)
        );
        assert_eq!((game.me.damage, game.me.healing), (None, None));
        assert!(game.roster.is_none());
        assert!(!game.awards_checked);
    }

    #[test]
    fn only_top_three_ranks_receive_awards() {
        let mut row = json!({
            "account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
            "assists": 4, "net_worth": 2000, "last_hits": 15
        });
        let player = |row| serde_json::from_value::<Line>(row).unwrap().player();
        assert_eq!(player(row.clone()).award, None);
        for (rank, expected) in [
            (None, None),
            (Some(0), None),
            (Some(1), Some(Award::Mvp)),
            (Some(2), Some(Award::KeyPlayer)),
            (Some(3), Some(Award::KeyPlayer)),
            (Some(4), None),
        ] {
            row["mvp_rank"] = json!(rank);
            assert_eq!(player(row.clone()).award, expected, "rank {rank:?}");
        }
    }

    #[test]
    fn history_and_scoreboard_decode_optional_match_mode() {
        let ranked_row = json!({
            "account_id": 5, "match_id": 100, "hero_id": 7, "start_time": 100,
            "game_mode": 1, "match_mode": 4, "match_duration_s": 300, "match_result": 0,
            "player_team": 0, "player_kills": 2, "player_deaths": 1, "player_assists": 3,
            "net_worth": 1000, "last_hits": 12
        });
        let legacy_row = json!({
            "account_id": 5, "match_id": 101, "hero_id": 7, "start_time": 100,
            "game_mode": 1, "match_duration_s": 300, "match_result": 0,
            "player_team": 0, "player_kills": 2, "player_deaths": 1, "player_assists": 3,
            "net_worth": 1000, "last_hits": 12
        });
        let games = history_games(vec![ranked_row, legacy_row], 5);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].match_mode, Some(4));
        assert_eq!(games[0].game_mode(), crate::model::GameMode::Ranked);
        assert_eq!(games[1].match_mode, None);
        assert_eq!(games[1].game_mode(), crate::model::GameMode::Standard);

        let metadata = |match_mode: Option<u32>| {
            let mut value = json!({
                "match_id": 42, "start_time": 100, "game_mode": 1, "duration_s": 300,
                "winning_team": 0, "players": [
                    {"account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
                     "assists": 4, "net_worth": 2000, "last_hits": 15, "stats": null},
                    {"account_id": 5, "team": 1, "hero_id": 2, "kills": 3, "deaths": 2,
                     "assists": 1, "net_worth": 1000, "last_hits": 12, "stats": null}
                ]
            });
            if let Some(mode) = match_mode {
                value["match_mode"] = json!(mode);
            }
            serde_json::from_value::<MatchInfo>(value)
                .unwrap()
                .scoreboard(42, 5)
                .unwrap()
        };
        let ranked = metadata(Some(4));
        assert_eq!(ranked.match_mode, Some(4));
        assert_eq!(ranked.game_mode(), crate::model::GameMode::Ranked);

        let absent = metadata(None);
        assert_eq!(absent.match_mode, None);
        assert_eq!(absent.game_mode(), crate::model::GameMode::Standard);
    }

    #[test]
    fn scoreboard_checks_identity_and_uses_final_stats() {
        let info = || {
            serde_json::from_value::<MatchInfo>(json!({
                "match_id": 42, "start_time": 100, "game_mode": 3, "duration_s": 300,
                "winning_team": 0, "players": [
                    {"account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
                     "assists": 4, "net_worth": 2000, "last_hits": 15, "stats": null},
                    {"account_id": 5, "team": 1, "hero_id": 2, "kills": 3, "deaths": 2,
                     "assists": 1, "net_worth": 1000, "last_hits": 12,
                     "stats": [{"player_damage": 8}, {"player_damage": 30, "player_healing": 0}]}
                ]
            }))
            .unwrap()
        };
        assert!(info().scoreboard(43, 5).is_err());
        assert!(info().scoreboard(42, 6).is_err());
        let game = info().scoreboard(42, 5).unwrap();
        assert_eq!(game.players().len(), 2);
        assert!(game.awards_checked);
        assert_eq!(game.me, game.players()[1]);
        assert_eq!((game.me.damage, game.me.healing), (Some(30), Some(0)));
        assert_eq!(game.players()[0].damage, None);
    }

    #[test]
    fn bulk_awards_maps_ranks_and_ignores_other_accounts() {
        let rows: Vec<BulkMatch> = serde_json::from_value(json!([
            {
                "match_id": 10,
                "players": [
                    {"account_id": 99, "mvp_rank": 2},
                    {"account_id": 5, "mvp_rank": 1}
                ]
            },
            {
                "match_id": 11,
                "players": [{"account_id": 5, "mvp_rank": 2}]
            },
            {
                "match_id": 12,
                "players": [{"account_id": 5, "mvp_rank": 3}]
            },
            {
                "match_id": 13,
                "players": [{"account_id": 5, "mvp_rank": null}]
            },
            {
                "match_id": 14,
                "players": [{"account_id": 5, "mvp_rank": 4}]
            },
            {
                "match_id": 15,
                "players": [{"account_id": 99, "mvp_rank": 1}]
            }
        ]))
        .unwrap();
        assert_eq!(
            bulk_awards(rows, 5),
            vec![
                (10, Some(Award::Mvp)),
                (11, Some(Award::KeyPlayer)),
                (12, Some(Award::KeyPlayer)),
                (13, None),
                (14, None),
            ]
        );
    }
}
