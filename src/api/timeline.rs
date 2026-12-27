use std::collections::BTreeMap;

use super::{Line, MatchInfo, team};
use crate::model::{MatchEvent, Moment, Team, upgrade};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

pub(super) fn number<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    Ok(Value::deserialize(de)?
        .as_u64()
        .and_then(|n| n.try_into().ok()))
}

pub(super) fn rows<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    de: D,
) -> Result<Vec<T>, D::Error> {
    let Value::Array(rows) = Value::deserialize(de)? else {
        return Ok(Vec::new());
    };
    Ok(rows
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect())
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub(super) item_id: u32,
    pub(super) game_time_s: u32,
    pub(super) sold_time_s: Option<u32>,
}

impl Line {
    pub(super) fn inventory(&self, duration: u32) -> Vec<u32> {
        let mut held: Vec<_> = self
            .items
            .iter()
            .filter(|item| {
                item.game_time_s <= duration
                    && !matches!(item.sold_time_s, Some(at) if at > 0 && at <= duration)
                    && upgrade(item.item_id).is_some()
            })
            .collect();
        held.sort_by_key(|item| item.game_time_s);
        held.into_iter().map(|item| item.item_id).collect()
    }
}

#[derive(Deserialize)]
pub(super) struct MidBoss {
    pub(super) destroyed_time_s: u32,
    #[serde(deserialize_with = "team")]
    pub(super) team_killed: Team,
}

#[derive(Deserialize)]
pub(super) struct Objective {
    pub(super) destroyed_time_s: u32,
    #[serde(deserialize_with = "team")]
    pub(super) team: Team,
    pub(super) team_objective_id: u32,
}

impl Objective {
    fn name(&self) -> String {
        match self.team_objective_id {
            0 => "Patron core".into(),
            lane @ 1..=4 => format!("Guardian · Lane {lane}"),
            id @ 5..=8 => format!("Walker · Lane {}", id - 4),
            9 => "Patron · First phase".into(),
            id @ 10..=11 => format!("Shrine {}", id - 9),
            id @ 12..=15 => format!("Base Guardian · Lane {}", id - 11),
            id => format!("Objective #{id}"),
        }
    }
}

impl MatchInfo {
    pub(super) fn timeline(&self, me: &Line) -> Vec<Moment> {
        let duration = self.duration_s;
        let mut moments = Vec::new();
        let mut totals = BTreeMap::<u32, (usize, i64)>::new();
        for player in &self.players {
            let samples: BTreeMap<_, _> = player
                .stats
                .iter()
                .flatten()
                .filter_map(|s| Some((s.time_stamp_s?, i64::from(s.net_worth?))))
                .collect();
            for (at, souls) in samples {
                let (count, lead) = totals.entry(at).or_default();
                *count += 1;
                *lead += if player.team == Team::Amber {
                    souls
                } else {
                    -souls
                };
            }
        }
        let mut leader = 0;
        for (at, (count, amber_lead)) in totals {
            if count != self.players.len() || at > duration {
                continue;
            }
            let sign = amber_lead.signum();
            let changed = leader != 0 && sign == -leader;
            if sign != 0 {
                leader = sign;
            }
            moments.push(Moment {
                at,
                event: MatchEvent::Souls {
                    amber_lead,
                    changed,
                },
            });
        }
        for item in &me.items {
            if item.game_time_s <= duration
                && let Some(item_info) = upgrade(item.item_id)
            {
                moments.push(Moment {
                    at: item.game_time_s,
                    event: MatchEvent::Purchase(item_info.name.into()),
                });
            }
        }
        for objective in &self.objectives {
            if (1..=duration).contains(&objective.destroyed_time_s) {
                moments.push(Moment {
                    at: objective.destroyed_time_s,
                    event: MatchEvent::Destroyed {
                        owner: objective.team,
                        objective: objective.name(),
                    },
                });
            }
        }
        for boss in &self.mid_boss {
            if (1..=duration).contains(&boss.destroyed_time_s) {
                moments.push(Moment {
                    at: boss.destroyed_time_s,
                    event: MatchEvent::MidBoss {
                        killed_by: boss.team_killed,
                    },
                });
            }
        }
        moments.sort_by_key(|moment| moment.at);
        moments
    }
}
