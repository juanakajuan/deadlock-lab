mod timeline;

use std::{collections::HashSet, time::Duration};

use anyhow::{Result, ensure};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

use crate::model::{Award, Game, Outcome, Player, Profile, Rank, Team};

pub(crate) fn get<T: DeserializeOwned>(path: &str) -> Result<T> {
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
    #[serde(default)]
    ranked_display_badge: Option<u32>,
    #[serde(default)]
    ranked_delta: Option<i32>,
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
            details_checked: roster.is_some(),
            timeline: None,
            roster,
            ranked_badge: self.ranked_display_badge.and_then(Rank::from_badge),
            ranked_delta: self.ranked_delta,
        }
    }
}

#[derive(Deserialize)]
struct Stats {
    #[serde(default, deserialize_with = "timeline::number")]
    time_stamp_s: Option<u32>,
    #[serde(default, deserialize_with = "timeline::number")]
    net_worth: Option<u32>,
    player_damage: Option<u32>,
    player_healing: Option<u32>,
    player_damage_taken: Option<u32>,
    boss_damage: Option<u32>,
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
    #[serde(alias = "hero_level")]
    level: Option<u32>,
    denies: Option<u32>,
    player_match_outcome: Option<i32>,
    stats: Option<Vec<Stats>>,
    #[serde(default, deserialize_with = "timeline::rows")]
    items: Vec<timeline::Item>,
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
    fn player(&self, duration: Option<u32>) -> Player {
        let last = self.stats.as_deref().and_then(|stats| stats.last());
        Player {
            outcome: match self.player_match_outcome {
                Some(1) => Some(Outcome::Win),
                Some(2) => Some(Outcome::Loss),
                Some(3) => Some(Outcome::Penalized),
                Some(4) => Some(Outcome::PartyPenalty),
                Some(5) => Some(Outcome::NotScored),
                _ => None,
            },
            account: self.account_id,
            hero: self.hero_id,
            team: self.team,
            kills: self.kills,
            deaths: self.deaths,
            assists: self.assists,
            souls: self.net_worth,
            last_hits: self.last_hits,
            level: self.level,
            denies: self.denies,
            damage_taken: last.and_then(|s| s.player_damage_taken),
            boss_damage: last.and_then(|s| s.boss_damage),
            damage: last.and_then(|s| s.player_damage),
            healing: last.and_then(|s| s.player_healing),
            award: award(self.mvp_rank),
            items: duration.map(|end| self.inventory(end)),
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

fn history_games(rows: Vec<Value>, account: u32) -> Result<Vec<Game>> {
    let empty = rows.is_empty();
    let games: Vec<_> = rows
        .into_iter()
        .filter_map(|row| serde_json::from_value::<HistoryEntry>(row).ok())
        .filter(|row| row.line.account_id == account)
        .map(|row| row.header.game(row.line.player(None), None))
        .collect();
    ensure!(empty || !games.is_empty(), "no usable match history rows");
    Ok(games)
}

pub fn history(account: u32) -> Result<Vec<Game>> {
    let rows = get(&format!("players/{account}/match-history"))?;
    history_games(rows, account)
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
    #[serde(default, deserialize_with = "timeline::rows")]
    objectives: Vec<timeline::Objective>,
    #[serde(default, deserialize_with = "timeline::rows")]
    mid_boss: Vec<timeline::MidBoss>,
}

impl MatchInfo {
    fn scoreboard(self, id: u64, account: u32) -> Result<Option<Game>> {
        ensure!(
            self.header.match_id == id,
            "metadata is for a different match"
        );
        let roster: Vec<_> = self
            .players
            .iter()
            .map(|line| line.player(Some(self.header.duration_s)))
            .collect();
        ensure!(
            roster.iter().any(|p| p.team == Team::Amber)
                && roster.iter().any(|p| p.team == Team::Sapphire),
            "missing opposing team"
        );
        let Some(index) = roster.iter().position(|p| p.account == account) else {
            return Ok(None);
        };
        let timeline = self.timeline(&self.players[index]);
        let mut game = self.header.game(roster[index].clone(), Some(roster));
        game.timeline = Some(timeline);
        Ok(Some(game))
    }
}

pub fn scoreboard(id: u64, account: u32, steam: bool) -> Result<Option<Game>> {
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

#[derive(Deserialize)]
struct AccountRank {
    account_id: u32,
    badge: u32,
}

fn parse_ranks(rows: Vec<AccountRank>) -> Vec<(u32, Option<Rank>)> {
    rows.into_iter()
        .map(|row| (row.account_id, Rank::from_badge(row.badge)))
        .collect()
}

pub fn ranks(ids: &[u32]) -> Result<Vec<(u32, Option<Rank>)>> {
    let mut seen = HashSet::new();
    let unique: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| id != 0 && seen.insert(id))
        .collect();
    if unique.is_empty() {
        return Ok(Vec::new());
    }
    let query = unique
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let rows: Vec<AccountRank> = get(&format!("players/rank?account_ids={query}"))?;
    Ok(parse_ranks(rows))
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
        assert!(history_games(vec![bad.clone()], 5).is_err());
        assert!(history_games(vec![], 5).unwrap().is_empty());
        let games = history_games(vec![bad, row], 5).unwrap();
        assert_eq!(games.len(), 1);
        let game = &games[0];
        assert_eq!(
            (game.mode, game.match_mode, game.winner, game.me.team),
            (3, Some(9), Team::Sapphire, Team::Amber)
        );
        assert_eq!((game.me.damage, game.me.healing), (None, None));
        assert!(game.roster.is_none());
        assert_eq!(game.me.items, None);
        assert!(!game.details_checked);
    }

    #[test]
    fn only_top_three_ranks_receive_awards() {
        let mut row = json!({
            "account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
            "assists": 4, "net_worth": 2000, "last_hits": 15
        });
        let player = |row| serde_json::from_value::<Line>(row).unwrap().player(None);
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
        let games = history_games(vec![ranked_row, legacy_row], 5).unwrap();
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
    fn history_decodes_ranked_badge_and_delta_without_treating_unranked_or_invalid_as_rank() {
        let base = json!({
            "account_id": 5, "match_id": 100, "hero_id": 7, "start_time": 100,
            "game_mode": 1, "match_mode": 4, "match_duration_s": 300, "match_result": 0,
            "player_team": 0, "player_kills": 2, "player_deaths": 1, "player_assists": 3,
            "net_worth": 1000, "last_hits": 12
        });
        let mut won = base.clone();
        won["match_id"] = json!(101);
        won["ranked_display_badge"] = json!(43);
        won["ranked_delta"] = json!(350);
        let mut lost = base.clone();
        lost["match_id"] = json!(102);
        lost["ranked_display_badge"] = json!(43);
        lost["ranked_delta"] = json!(-175);
        let mut placement = base.clone();
        placement["match_id"] = json!(103);
        placement["ranked_display_badge"] = json!(0);
        placement["ranked_delta"] = json!(0);
        let mut invalid = base;
        invalid["match_id"] = json!(104);
        invalid["ranked_display_badge"] = json!(999);
        invalid["ranked_delta"] = json!(null);
        let games = history_games(vec![won, lost, placement, invalid], 5).unwrap();
        assert_eq!(games.len(), 4);
        assert_eq!(games[0].ranked_badge, Rank::from_badge(43));
        assert_eq!(games[0].ranked_delta, Some(350));
        assert_eq!(games[1].ranked_badge, Rank::from_badge(43));
        assert_eq!(games[1].ranked_delta, Some(-175));
        assert_eq!(games[2].ranked_badge, None);
        assert_eq!(games[2].ranked_delta, Some(0));
        assert_eq!(games[3].ranked_badge, None);
        assert_eq!(games[3].ranked_delta, None);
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
                     "level": 23, "denies": 0, "player_match_outcome": 5,
                     "stats": [{"player_damage": 8}, {"player_damage": 30, "player_healing": 0,
                       "player_damage_taken": 27, "boss_damage": 900}]}
                ]
            }))
            .unwrap()
        };
        assert!(info().scoreboard(43, 5).is_err());
        assert!(info().scoreboard(42, 6).unwrap().is_none());
        let game = info().scoreboard(42, 5).unwrap().unwrap();
        assert_eq!(game.result(), Outcome::NotScored);
        assert_eq!(game.players().len(), 2);
        assert!(game.details_checked);
        assert_eq!(game.me, game.players()[1]);
        assert_eq!((game.me.damage, game.me.healing), (Some(30), Some(0)));
        assert_eq!((game.me.level, game.me.denies), (Some(23), Some(0)));
        assert_eq!(
            (game.me.damage_taken, game.me.boss_damage),
            (Some(27), Some(900))
        );
        assert_eq!(game.players()[0].damage_taken, None);
        assert_eq!(game.players()[0].damage, None);
    }

    #[test]
    fn inventory_orders_equipped_upgrades_and_removes_consumed_components() {
        use crate::model::{ItemKind, upgrade};
        let player: Line = serde_json::from_value(json!({
            "account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
            "assists": 4, "net_worth": 2000, "last_hits": 15,
            "items": [
                {"game_time_s": 299, "item_id": 3077079169_u32, "sold_time_s": 299},
                {"game_time_s": 299, "item_id": 2064029594, "sold_time_s": 0},
                {"game_time_s": 73, "item_id": 1998374645, "sold_time_s": 0},
                {"game_time_s": 220, "item_id": 968099481, "sold_time_s": "invalid"}
            ]
        }))
        .unwrap();
        let items = player.inventory(600);
        assert_eq!(items, [1998374645, 2064029594]);
        let burst = upgrade(items[0]).unwrap();
        assert_eq!(
            (burst.name, burst.kind, burst.cost),
            ("Mystic Burst", ItemKind::Spirit, 800)
        );
    }

    #[test]
    fn timeline_uses_complete_samples_and_marks_the_first_opposite_lead_after_a_tie() {
        use crate::model::{MatchEvent, Moment};
        let metadata: Metadata = serde_json::from_value(json!({"match_info": {
            "match_id": 42, "start_time": 100, "game_mode": 1, "duration_s": 600,
            "winning_team": 0, "players": [
                {"account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
                 "assists": 4, "net_worth": 3000, "last_hits": 15,
                 "items": [{"game_time_s": 90, "item_id": 1548066885}],
                 "stats": [{"time_stamp_s": 180, "net_worth": 900},
                           {"time_stamp_s": 360, "net_worth": 1700},
                           {"time_stamp_s": 540, "net_worth": 2500},
                           {"time_stamp_s": 600, "net_worth": 3000}]},
                {"account_id": 5, "team": 1, "hero_id": 2, "kills": 3, "deaths": 2,
                 "assists": 1, "net_worth": 6000, "last_hits": 12,
                 "stats": [{"time_stamp_s": 360, "net_worth": 3400},
                           {"time_stamp_s": 180, "net_worth": 1600},
                           {"time_stamp_s": 540, "net_worth": 4500},
                           {"time_stamp_s": 540, "net_worth": 4500},
                           {"time_stamp_s": 600, "net_worth": 6000, "player_damage": 950}],
                 "items": [{"game_time_s": 314, "item_id": 1009965641, "sold_time_s": 480},
                           {"game_time_s": 1, "item_id": 2656490109_u32, "upgrade_id": 0},
                           {"game_time_s": 82, "item_id": 2656490109_u32, "upgrade_id": 47109322},
                           {"game_time_s": 197, "item_id": 3077079169_u32, "sold_time_s": 0},
                           {"game_time_s": 197, "item_id": 968099481},
                           {"game_time_s": 601, "item_id": 968099481}, null]},
                {"account_id": 6, "team": 0, "hero_id": 3, "kills": 1, "deaths": 1,
                 "assists": 1, "net_worth": 2600, "last_hits": 9,
                 "stats": [{"time_stamp_s": 180, "net_worth": 950},
                           {"time_stamp_s": 360, "net_worth": 1700},
                           {"time_stamp_s": 540, "net_worth": null},
                           {"time_stamp_s": 600, "net_worth": 2600}]}
            ],
            "objectives": [
                {"team": 0, "team_objective_id": 4, "destroyed_time_s": 415},
                {"team": 1, "team_objective_id": 5, "destroyed_time_s": 0},
                {"team": 1, "team_objective_id": 5, "destroyed_time_s": null},
                {"team": 2, "team_objective_id": 8, "destroyed_time_s": 100}
            ],
            "mid_boss": [{"team_killed": 1, "team_claimed": 0, "destroyed_time_s": 550}]
        }}))
        .unwrap();
        let game = metadata.match_info.scoreboard(42, 5).unwrap().unwrap();
        assert_eq!(game.me.damage, Some(950));
        assert_eq!(game.me.items, Some(vec![3077079169, 968099481]));
        assert_eq!(game.players()[0].items, Some(vec![1548066885]));
        assert_eq!(game.players()[2].items, Some(vec![]));
        let events: Vec<_> = game
            .timeline
            .unwrap()
            .into_iter()
            .map(|Moment { at, event }| (at, event))
            .collect();
        assert_eq!(
            events,
            [
                (
                    180,
                    MatchEvent::Souls {
                        amber_lead: 250,
                        changed: false
                    }
                ),
                (197, MatchEvent::Purchase("High-Velocity Rounds".into())),
                (197, MatchEvent::Purchase("Extra Spirit".into())),
                (314, MatchEvent::Purchase("Monster Rounds".into())),
                (
                    360,
                    MatchEvent::Souls {
                        amber_lead: 0,
                        changed: false
                    }
                ),
                (
                    415,
                    MatchEvent::Destroyed {
                        owner: Team::Amber,
                        objective: "Guardian · Lane 4".into()
                    }
                ),
                (
                    550,
                    MatchEvent::MidBoss {
                        killed_by: Team::Sapphire
                    }
                ),
                (
                    600,
                    MatchEvent::Souls {
                        amber_lead: -400,
                        changed: true
                    }
                ),
            ]
        );
    }

    #[test]
    fn missing_or_invalid_timeline_fields_do_not_discard_the_scoreboard() {
        let info: MatchInfo = serde_json::from_value(json!({
            "match_id": 42, "start_time": 100, "game_mode": 1, "duration_s": 300,
            "winning_team": 0, "objectives": null, "mid_boss": {}, "players": [
                {"account_id": 4, "team": 0, "hero_id": 1, "kills": 2, "deaths": 3,
                 "assists": 4, "net_worth": 2000, "last_hits": 15, "items": null,
                 "stats": [{"time_stamp_s": 180, "net_worth": 1900}]},
                {"account_id": 5, "team": 1, "hero_id": 2, "kills": 3, "deaths": 2,
                 "assists": 1, "net_worth": 1000, "last_hits": 12,
                 "items": [{"item_id": 1009965641}, {"game_time_s": -10, "item_id": 1009965641}],
                 "stats": [{"time_stamp_s": 180, "net_worth": "unknown", "player_damage": 123}]}
            ]
        }))
        .unwrap();
        let game = info.scoreboard(42, 5).unwrap().unwrap();
        assert_eq!(game.timeline, Some(vec![]));
        assert_eq!(game.me.damage, Some(123));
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

    #[test]
    fn parse_ranks_decodes_valid_badges_and_maps_unranked_or_invalid_to_none() {
        let rows: Vec<AccountRank> = serde_json::from_value(json!([
            {"account_id": 10, "badge": 93, "extra_field": "ignored"},
            {"account_id": 11, "badge": 0},
            {"account_id": 12, "badge": 116},
            {"account_id": 13, "badge": 17},
            {"account_id": 14, "badge": 999}
        ]))
        .unwrap();
        assert_eq!(
            parse_ranks(rows),
            vec![
                (10, Rank::from_badge(93)),
                (11, None),
                (12, Rank::from_badge(116)),
                (13, None),
                (14, None),
            ]
        );
    }
}
