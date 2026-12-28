use super::*;
use std::{fs, path::Path};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
pub(super) enum Focus {
    Fights,
    Survival,
    Income,
    Damage,
    Objectives,
    Healing,
}

impl Focus {
    pub fn value(self, g: &Game) -> Option<f64> {
        let me = &g.me;
        match self {
            Self::Fights => {
                let kills: u32 = g
                    .players()
                    .iter()
                    .filter(|p| p.team == me.team)
                    .map(|p| p.kills)
                    .sum();
                let involved = me.kills + me.assists;
                (kills > 0 && involved <= kills)
                    .then(|| 100. * f64::from(involved) / f64::from(kills))
            }
            Self::Survival => Some(10. * g.per_minute(me.deaths)?),
            Self::Income => g.per_minute(me.souls),
            Self::Damage => g.per_minute(me.damage?),
            Self::Objectives => g.per_minute(me.boss_damage?),
            Self::Healing => g.per_minute(me.healing?),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Fights => "Kill participation",
            Self::Survival => "Deaths / 10 min",
            Self::Income => "Souls / min",
            Self::Damage => "Hero damage / min",
            Self::Objectives => "Objective damage / min",
            Self::Healing => "Healing / min",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Fights => "Rotate with your team",
            Self::Survival => "Plan an exit before engaging",
            Self::Income => "Keep your income steady",
            Self::Damage => "Keep pressure on enemy heroes",
            Self::Objectives => "Turn won fights into objectives",
            Self::Healing => "Time your healing",
        }
    }
    pub fn drill(self) -> &'static str {
        match self {
            Self::Fights => {
                "After clearing a wave, check where teammates are grouping. If a fight is forming nearby, rotate before starting another camp."
            }
            Self::Survival => {
                "Before committing, pick a route back to cover. If teammates pull away, use it before chasing a low-health enemy."
            }
            Self::Income => {
                "Check for an incoming wave before leaving lane. Between fights, collect a safe wave on the way to your next objective."
            }
            Self::Damage => {
                "At the next fight, choose cover within range of a teammate. Pressure the closest exposed enemy and reset behind cover between bursts."
            }
            Self::Objectives => {
                "After a pick, check the nearest enemy structure. If your wave is close and the lane is safe, push with it before returning to farm."
            }
            Self::Healing => {
                "Review when you used your healing tools. In the next fight, look for a safe chance to use them before the team has to disengage."
            }
        }
    }
    fn rounded(self, value: f64) -> f64 {
        let scale = if self == Self::Survival { 10. } else { 1. };
        (value * scale).round() / scale
    }
    pub fn format(self, v: f64) -> String {
        let v = self.rounded(v);
        match self {
            Self::Fights => format!("{v:.0}%"),
            Self::Survival => format!("{v:.1}"),
            _ => format!("{v:.0}"),
        }
    }
    pub fn target(self, v: f64) -> String {
        format!(
            "{} {}",
            if self == Self::Survival { "≤" } else { "≥" },
            self.format(v)
        )
    }
    pub fn met(self, v: f64, t: f64) -> bool {
        let v = self.rounded(v);
        if self == Self::Survival {
            v <= t
        } else {
            v >= t
        }
    }
}

pub(super) struct Signal {
    pub focus: Focus,
    pub value: f64,
    pub median: f64,
    pub n: usize,
    pub gap: f64,
    pub recent: (usize, usize),
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.len() < 3 {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some((values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.)
}

pub(super) fn assessment(game: &Game, prior: &[&Game]) -> Vec<Signal> {
    use Focus::*;
    let mut report: Vec<_> = [Fights, Survival, Income, Damage, Objectives, Healing]
        .into_iter()
        .filter_map(|focus| {
            let value = focus.value(game)?;
            let mut values: Vec<_> = prior.iter().filter_map(|g| focus.value(g)).collect();
            let typical = median(&mut values)?;
            let target = focus.rounded(typical);
            let mut recent = std::iter::once(value)
                .chain(prior.iter().filter_map(|g| focus.value(g)))
                .take(5);
            let count = recent.clone().count();
            let missed = recent.by_ref().filter(|v| !focus.met(*v, target)).count();
            let gap = if focus == Survival {
                (value - typical) / typical.max(1.)
            } else {
                (typical - value) / typical.max(1.)
            };
            Some(Signal {
                focus,
                value,
                median: target,
                n: values.len(),
                gap,
                recent: (missed, count),
            })
        })
        .collect();
    let priority = |r: &Signal| {
        let weight = match r.focus {
            Objectives => 0.35,
            Healing => 0.6,
            Fights => 1.4,
            _ => 1.,
        };
        if r.median == 0. && r.focus != Survival {
            return -100.;
        }
        if r.gap > 0.1 {
            r.gap * weight
        } else {
            -1. + (-r.gap).clamp(0., 0.9)
        }
    };
    report.sort_by(|a, b| priority(b).total_cmp(&priority(a)));
    report
}

#[derive(Deserialize)]
struct Archive {
    match_info: Info,
}
#[derive(Deserialize)]
struct Info {
    match_id: u64,
    players: Vec<Participant>,
}
#[derive(Deserialize)]
struct Participant {
    account_id: Option<u32>,
    stats: Option<Vec<Sample>>,
}
#[derive(Deserialize)]
struct Sample {
    time_stamp_s: u32,
    player_damage: Option<u32>,
    neutral_kills: Option<u32>,
    creep_kills: Option<u32>,
    boss_damage: Option<u32>,
}

fn samples(root: &Path, account: u32, id: u64) -> Option<Vec<Sample>> {
    let file = fs::read(root.join(id.to_string()).join("metadata.json.zst")).ok()?;
    let bytes = zstd::bulk::decompress(&file, 24 * 1024 * 1024).ok()?;
    let info = serde_json::from_slice::<Archive>(&bytes).ok()?.match_info;
    if info.match_id != id {
        return None;
    }
    info.players
        .into_iter()
        .find(|p| p.account_id == Some(account))?
        .stats
}

fn delta(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    b?.checked_sub(a?)
}

pub(super) fn window(root: &Path, account: u32, ids: &[u64]) -> String {
    let Some(current) = samples(root, account, ids[0]) else {
        return "Detailed stats unavailable. This review uses the scoreboard. Archived stats appear here when collected.".into();
    };
    let prior: Vec<_> = ids[1..]
        .iter()
        .filter_map(|id| samples(root, account, *id))
        .collect();
    let mut windows = Vec::new();
    for w in current.windows(2) {
        if let Some(part) = interval(w, &prior) {
            windows.push(part);
        }
    }

    windows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
    match windows.into_iter().next() {
        Some((true, s, mut text)) if s > 0. => {
            text.push_str(" Was there a nearby fight worth rotating to, or did staying in lane secure an objective?");
            text
        }
        Some((_, _, text)) => text,
        None => "No complete stat intervals available for this match.".into(),
    }
}

fn interval(w: &[Sample], prior: &[Vec<Sample>]) -> Option<(bool, f64, String)> {
    let (a, b) = (&w[0], &w[1]);
    let (start, end) = (a.time_stamp_s, b.time_stamp_s);
    let span = end.checked_sub(start)?;
    if span < 120 {
        return None;
    }
    let damage = delta(a.player_damage, b.player_damage)?;
    let mut values: Vec<_> = prior
        .iter()
        .filter_map(|rows| {
            let first = rows.iter().find(|s| s.time_stamp_s == start)?;
            let last = rows.iter().find(|s| s.time_stamp_s == end)?;
            Some(f64::from(delta(first.player_damage, last.player_damage)?))
        })
        .collect();
    let baseline = median(&mut values);
    let score = (baseline.unwrap_or(0.) - f64::from(damage)) / f64::from(span);
    let mut description = format!(
        "{}–{}  ·  {} hero damage",
        duration(start),
        duration(end),
        grouped(damage.into())
    );
    if let Some(m) = baseline {
        description.push_str(&format!(
            " vs {} median across {} earlier games in this interval",
            grouped(m.round() as u64),
            values.len()
        ));
    }
    description.push('.');
    if let (Some(lane), Some(neutral), Some(obj)) = (
        delta(a.creep_kills, b.creep_kills),
        delta(a.neutral_kills, b.neutral_kills),
        delta(a.boss_damage, b.boss_damage),
    ) {
        description.push_str(&format!(
            " You cleared {lane} lane creeps and {neutral} neutrals and dealt {} objective damage.",
            grouped(obj.into())
        ));
    }
    Some((baseline.is_some(), score, description))
}

pub(super) fn swing(game: &Game) -> Option<String> {
    let samples: Vec<_> = game
        .timeline
        .as_ref()?
        .iter()
        .filter_map(|m| {
            let crate::model::MatchEvent::Souls { amber_lead, .. } = m.event else {
                return None;
            };
            Some((
                m.at,
                if game.me.team == Team::Amber {
                    amber_lead
                } else {
                    -amber_lead
                },
            ))
        })
        .collect();
    let pair = samples.windows(2).max_by_key(|p| {
        let (before, after) = (p[0].1, p[1].1);
        (
            before.signum() * after.signum() == -1,
            after.abs_diff(before),
        )
    })?;
    let [(start, before), (end, after)] = *pair else {
        return None;
    };
    if before == after {
        return None;
    }
    let describe = |n: i64| match n.cmp(&0) {
        std::cmp::Ordering::Equal => "tied".into(),
        std::cmp::Ordering::Greater => format!("{} ahead", grouped(n.unsigned_abs())),
        std::cmp::Ordering::Less => format!("{} behind", grouped(n.unsigned_abs())),
    };
    Some(format!(
        "{}–{}  ·  Your team went from {} to {} in souls. Check the timeline for objectives traded during this stretch.",
        duration(start),
        duration(end),
        describe(before),
        describe(after)
    ))
}

#[cfg(test)]
mod tests {
    use super::{Focus, Sample, assessment, interval};
    use crate::model::test_game;

    #[test]
    fn missing_stats_do_not_count_as_zero_or_create_a_target() {
        let mut game = test_game(8, 11, false);
        let mut earlier = game.clone();
        earlier.me.damage = Some(5000);
        game.me.damage = Some(500);
        let missing = test_game(2, 11, false);
        let sparse = assessment(&game, &[&earlier, &earlier, &missing]);
        assert!(sparse.iter().all(|r| r.focus != Focus::Damage));
        let report = assessment(&game, &[&earlier, &earlier, &earlier, &missing]);
        assert!(report[0].focus == Focus::Damage);
        assert_eq!(report[0].median, 500.);
        assert_eq!(report[0].recent, (1, 4));
        assert!(Focus::Survival.met(1.04, 1.));
        assert!(!Focus::Survival.met(1.2, 1.));
    }

    #[test]
    fn archived_review_compares_deltas_only_at_matching_times() {
        let sample = |time_stamp_s, damage| Sample {
            time_stamp_s,
            player_damage: Some(damage),
            creep_kills: None,
            neutral_kills: None,
            boss_damage: None,
        };
        let current = [sample(900, 7000), sample(1200, 7350)];
        let mut prior: Vec<_> = (0..3)
            .map(|_| vec![sample(900, 100), sample(1200, 4250)])
            .collect();
        prior.push(vec![sample(600, 10), sample(1200, 99)]);
        let (compared, score, text) = interval(&current, &prior).unwrap();
        assert!(compared && score > 0.);
        assert!(text.contains("350 hero damage") && text.contains("4,150 median across 3"));
        assert!(interval(&[sample(900, 200), sample(1200, 10)], &prior).is_none());
    }
}
