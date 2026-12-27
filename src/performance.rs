use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{Game, GameMode, Outcome, Rank};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct BaselineKey {
    pub mode: GameMode,
    pub tier: Option<u8>,
}

impl BaselineKey {
    pub fn mode(mode: GameMode) -> Self {
        Self { mode, tier: None }
    }

    pub fn scope(mode: GameMode, rank: Option<Rank>) -> Option<Self> {
        match mode {
            GameMode::Standard | GameMode::StreetBrawl => Some(Self::mode(mode)),
            GameMode::Ranked => Some(Self {
                mode,
                tier: rank.map(Rank::tier),
            }),
            GameMode::Other(_) => None,
        }
    }

    pub fn label(self) -> String {
        match self.tier {
            Some(tier) => {
                let rank = Rank::from_badge(u32::from(tier) * 10 + 1)
                    .map_or_else(String::new, |rank| format!(" {} ", rank.tier_name()));
                format!("{}{rank}tier averages", self.mode.label())
            }
            None => format!("{} hero averages", self.mode.label()),
        }
    }
}

pub type BaselineMap = HashMap<BaselineKey, HashMap<u32, HeroBaseline>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroBaseline {
    pub matches: u64,
    pub kda: Option<f64>,
    pub souls_per_min: Option<f64>,
    pub damage_per_min: Option<f64>,
    pub objective_damage_per_min: Option<f64>,
    pub healing_per_min: Option<f64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PerformanceMetric {
    Kda,
    SoulsPerMinute,
    DamagePerMinute,
    ObjectiveDamagePerMinute,
    HealingPerMinute,
}

impl PerformanceMetric {
    pub const ALL: [Self; 5] = [
        Self::Kda,
        Self::SoulsPerMinute,
        Self::DamagePerMinute,
        Self::ObjectiveDamagePerMinute,
        Self::HealingPerMinute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kda => "KDA",
            Self::SoulsPerMinute => "Souls/min",
            Self::DamagePerMinute => "Player dmg/min",
            Self::ObjectiveDamagePerMinute => "Objective dmg/min",
            Self::HealingPerMinute => "Healing/min",
        }
    }

    pub fn value(self, game: &Game) -> Option<f64> {
        let me = &game.me;
        let per_minute = |value: u32| {
            (game.duration > 0).then_some(f64::from(value) * 60. / f64::from(game.duration))
        };
        match self {
            Self::Kda => Some(
                (f64::from(me.kills) + f64::from(me.assists))
                    / f64::from(me.deaths.max(1)),
            ),
            Self::SoulsPerMinute => per_minute(me.souls),
            Self::DamagePerMinute => per_minute(me.damage?),
            Self::ObjectiveDamagePerMinute => per_minute(me.boss_damage?),
            Self::HealingPerMinute => per_minute(me.healing?),
        }
    }

    pub fn baseline(self, baseline: &HeroBaseline) -> Option<f64> {
        match self {
            Self::Kda => baseline.kda,
            Self::SoulsPerMinute => baseline.souls_per_min,
            Self::DamagePerMinute => baseline.damage_per_min,
            Self::ObjectiveDamagePerMinute => baseline.objective_damage_per_min,
            Self::HealingPerMinute => baseline.healing_per_min,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driver {
    pub metric: PerformanceMetric,
    pub value: Option<f64>,
    pub baseline: Option<f64>,
    pub ratio: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PerformanceScore {
    pub score: f64,
    pub drivers: [Driver; 5],
    pub used: usize,
}

fn ratio(value: Option<f64>, baseline: Option<f64>) -> Option<f64> {
    let (value, baseline) = value.zip(baseline)?;
    (baseline > 0.).then_some(value / baseline)
}

pub fn evaluate(game: &Game, baseline: &HeroBaseline) -> Option<PerformanceScore> {
    if !matches!(game.result(), Outcome::Win | Outcome::Loss) {
        return None;
    }
    let drivers = PerformanceMetric::ALL.map(|metric| {
        let value = metric.value(game);
        let mean = metric.baseline(baseline);
        Driver {
            metric,
            value,
            baseline: mean,
            ratio: ratio(value, mean),
        }
    });
    let ratios: Vec<f64> = drivers
        .iter()
        .filter_map(|driver| driver.ratio)
        .map(|ratio| ratio.clamp(0., 2.))
        .collect();
    let used = ratios.len();
    if used == 0 {
        return None;
    }
    let mean_ratio = ratios.iter().sum::<f64>() / used as f64;
    Some(PerformanceScore {
        score: (mean_ratio * 50.).clamp(0., 100.),
        drivers,
        used,
    })
}

pub fn baseline_for<'a>(
    baselines: &'a BaselineMap,
    game: &Game,
    rank: Option<Rank>,
) -> Option<(BaselineKey, &'a HeroBaseline)> {
    let mode = game.game_mode();
    let scoped = BaselineKey::scope(mode, rank)?;
    if scoped.tier.is_some()
        && let Some(hero) = baselines
            .get(&scoped)
            .and_then(|heroes| heroes.get(&game.me.hero))
    {
        return Some((scoped, hero));
    }
    let key = BaselineKey::mode(mode);
    baselines
        .get(&key)
        .and_then(|heroes| heroes.get(&game.me.hero))
        .map(|hero| (key, hero))
}

pub fn score_for(
    baselines: &BaselineMap,
    game: &Game,
    rank: Option<Rank>,
) -> Option<(BaselineKey, HeroBaseline, PerformanceScore)> {
    let (key, baseline) = baseline_for(baselines, game, rank)?;
    let score = evaluate(game, baseline)?;
    Some((key, baseline.clone(), score))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Player, Rank, Team};

    fn player() -> Player {
        Player {
            outcome: None,
            account: 1,
            hero: 7,
            team: Team::Amber,
            kills: 4,
            deaths: 4,
            assists: 8,
            souls: 12000,
            last_hits: 100,
            damage: Some(24000),
            healing: Some(6000),
            level: None,
            denies: None,
            damage_taken: None,
            boss_damage: Some(12000),
            award: None,
            items: None,
        }
    }

    fn game() -> Game {
        Game {
            id: 1,
            start: 1,
            duration: 1200,
            winner: Team::Amber,
            mode: 1,
            match_mode: None,
            me: player(),
            roster: None,
            timeline: None,
            details_checked: true,
            ranked_badge: None,
            ranked_delta: None,
        }
    }

    fn baseline() -> HeroBaseline {
        HeroBaseline {
            matches: 100,
            kda: Some(3.),
            souls_per_min: Some(600.),
            damage_per_min: Some(1200.),
            objective_damage_per_min: Some(600.),
            healing_per_min: Some(300.),
        }
    }

    #[test]
    fn matching_every_baseline_gives_fifty_and_doubling_gives_one_hundred() {
        let exact = evaluate(&game(), &baseline()).unwrap();
        assert!((exact.score - 50.).abs() < 1e-9);
        assert_eq!(exact.used, 5);
        assert!(exact.drivers.iter().all(|driver| driver.ratio == Some(1.)));

        let mut doubled = game();
        doubled.me.kills = 8;
        doubled.me.assists = 16;
        doubled.me.souls = 24000;
        doubled.me.damage = Some(48000);
        doubled.me.boss_damage = Some(24000);
        doubled.me.healing = Some(12000);
        let high = evaluate(&doubled, &baseline()).unwrap();
        assert!((high.score - 100.).abs() < 1e-9);
        assert_eq!(high.used, 5);
        assert!(high.drivers.iter().all(|driver| driver.ratio == Some(2.)));

        let mut tripled = doubled;
        tripled.me.souls = 36000;
        let capped = evaluate(&tripled, &baseline()).unwrap();
        assert_eq!(capped.score, 100.);
        assert_eq!(capped.drivers[1].ratio, Some(3.));
    }

    #[test]
    fn missing_stats_are_excluded_instead_of_counted_as_zero() {
        let mut partial = game();
        partial.me.damage = None;
        partial.me.boss_damage = None;
        partial.me.healing = None;
        let scored = evaluate(&partial, &baseline()).unwrap();
        assert_eq!(scored.used, 2);
        assert!((scored.score - 50.).abs() < 1e-9);
        for driver in &scored.drivers[2..] {
            assert_eq!(driver.value, None);
            assert_eq!(driver.ratio, None);
        }

        let mut untimed = game();
        untimed.duration = 0;
        let scored = evaluate(&untimed, &baseline()).unwrap();
        assert_eq!(scored.used, 1);
        assert_eq!(scored.drivers[1].value, None);
        assert_eq!(scored.drivers[1].ratio, None);
        assert!((scored.score - 50.).abs() < 1e-9);
    }

    #[test]
    fn kda_handles_zero_deaths_and_only_scored_games_receive_a_score() {
        let mut flawless = game();
        flawless.me.deaths = 0;
        flawless.me.kills = 3;
        flawless.me.assists = 6;
        assert_eq!(PerformanceMetric::Kda.value(&flawless), Some(9.));
        assert_eq!(
            PerformanceMetric::Kda.baseline(&HeroBaseline {
                kda: Some(2.),
                ..baseline()
            }),
            Some(2.)
        );

        for outcome in [
            Outcome::NotScored,
            Outcome::Penalized,
            Outcome::PartyPenalty,
        ] {
            let mut unscored = game();
            unscored.me.outcome = Some(outcome);
            assert!(evaluate(&unscored, &baseline()).is_none());
        }
    }

    #[test]
    fn baseline_lookup_uses_the_current_rank_tier_and_falls_back_to_mode_averages() {
        let mut ranked = game();
        ranked.match_mode = Some(4);
        let phantom = Rank::from_badge(93).unwrap();
        let hero = baseline();
        let mut baselines = BaselineMap::new();
        baselines.insert(
            BaselineKey {
                mode: GameMode::Ranked,
                tier: Some(9),
            },
            HashMap::from([(7, hero.clone())]),
        );
        baselines.insert(
            BaselineKey::mode(GameMode::Ranked),
            HashMap::from([(7, hero.clone())]),
        );
        let (key, _, _) = score_for(&baselines, &ranked, Some(phantom)).unwrap();
        assert_eq!(key.tier, Some(9));
        assert!(key.label().contains("Phantom"));

        let mut standard = game();
        standard.match_mode = Some(1);
        assert!(score_for(&baselines, &standard, Some(phantom)).is_none());

        let mut unknown = game();
        unknown.mode = 99;
        assert!(BaselineKey::scope(unknown.game_mode(), Some(phantom)).is_none());
        assert!(score_for(&baselines, &unknown, Some(phantom)).is_none());

        let (fallback_key, _) = baseline_for(
            &HashMap::from([(
                BaselineKey::mode(GameMode::Ranked),
                HashMap::from([(7, hero)]),
            )]),
            &ranked,
            Some(phantom),
        )
        .unwrap();
        assert_eq!(fallback_key.tier, None);
        assert_eq!(
            BaselineKey::mode(GameMode::Ranked).label(),
            "Ranked hero averages"
        );
        assert_eq!(
            BaselineKey::mode(GameMode::Standard).label(),
            "Standard hero averages"
        );
    }
}
