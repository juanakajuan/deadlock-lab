use crate::model::{Game, GameMode, Outcome};
use std::{cmp::Reverse, collections::HashMap};

pub(in crate::ui) fn scored(games: &[Game], mode: Option<GameMode>) -> impl Iterator<Item = &Game> {
    games.iter().filter(move |game| {
        mode.is_none_or(|mode| game.game_mode() == mode)
            && matches!(game.result(), Outcome::Win | Outcome::Loss)
    })
}

pub(in crate::ui) fn previous<'a>(games: &'a [Game], selected: &Game) -> Vec<&'a Game> {
    let mut prior: Vec<_> = scored(games, Some(selected.game_mode()))
        .filter(|game| {
            game.start < selected.start
                && game.id != selected.id
                && game.me.hero == selected.me.hero
        })
        .collect();
    prior.sort_unstable_by_key(|game| Reverse((game.start, game.id)));
    prior.truncate(20);
    prior
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Metric {
    Kills,
    Deaths,
    Assists,
    SoulsPerMinute,
    LastHitsPerMinute,
    Damage,
    Healing,
    DamagePerMinute,
    HealingPerMinute,
}

impl Metric {
    pub(super) fn value(self, game: &Game) -> Option<f64> {
        let me = &game.me;
        match self {
            Self::Kills => Some(me.kills.into()),
            Self::Deaths => Some(me.deaths.into()),
            Self::Assists => Some(me.assists.into()),
            Self::SoulsPerMinute => game.per_minute(me.souls),
            Self::LastHitsPerMinute => game.per_minute(me.last_hits),
            Self::Damage => me.damage.map(f64::from),
            Self::Healing => me.healing.map(f64::from),
            Self::DamagePerMinute => game.per_minute(me.damage?),
            Self::HealingPerMinute => game.per_minute(me.healing?),
        }
    }

    pub(super) fn average(self, games: &[&Game]) -> (Option<f64>, usize) {
        let mut count = 0;
        let mut sum = 0.;
        for value in games.iter().filter_map(|game| self.value(game)) {
            count += 1;
            sum += value;
        }
        ((count > 0).then(|| sum / count as f64), count)
    }

    pub(super) fn record<'a>(self, games: &[&'a Game]) -> (Option<(f64, &'a Game)>, usize) {
        let mut count = 0;
        let best = games
            .iter()
            .filter_map(|&game| Some((self.value(game)?, game)))
            .inspect(|_| count += 1)
            .max_by(|(a, left), (b, right)| {
                a.total_cmp(b)
                    .then_with(|| (left.start, left.id).cmp(&(right.start, right.id)))
            });
        (best, count)
    }

    pub(super) fn difference(self, current: f64, average: f64) -> (f64, std::cmp::Ordering) {
        let delta = ((current - average) * 10.).round() / 10.;
        let direction = if self == Self::Deaths { -delta } else { delta };
        (delta, direction.partial_cmp(&0.).unwrap())
    }
}

pub(super) struct HeroStats<'a> {
    pub hero: u32,
    pub games: Vec<&'a Game>,
    pub wins: usize,
}

impl HeroStats<'_> {
    pub(super) fn win_rate(&self) -> f64 {
        100. * self.wins as f64 / self.games.len() as f64
    }

    pub(super) fn award_rate(&self) -> String {
        let awarded = self
            .games
            .iter()
            .filter(|game| game.me.award.is_some())
            .count();
        let incomplete = self
            .games
            .iter()
            .any(|game| !game.details_checked && game.me.award.is_none());
        if incomplete && awarded == 0 {
            return "—".into();
        }
        let rate = 100. * awarded as f64 / self.games.len() as f64;
        if incomplete {
            format!("≥{}%", rate.floor())
        } else {
            format!("{rate:.0}%")
        }
    }

    pub(super) fn recent(&self) -> impl Iterator<Item = bool> + '_ {
        self.games
            .iter()
            .take(5)
            .rev()
            .map(|game| game.result() == Outcome::Win)
    }
}

pub(super) fn heroes<'a>(games: &[&'a Game]) -> Vec<HeroStats<'a>> {
    let mut by_hero = HashMap::new();
    for &game in games {
        let hero = game.me.hero;
        let stats = by_hero.entry(hero).or_insert_with(|| HeroStats {
            hero,
            games: Vec::new(),
            wins: 0,
        });
        stats.games.push(game);
        stats.wins += usize::from(game.result() == Outcome::Win);
    }
    let mut heroes: Vec<_> = by_hero.into_values().collect();
    for hero in &mut heroes {
        hero.games
            .sort_by_key(|game| Reverse((game.start, game.id)));
    }
    heroes.sort_by_key(|hero| (Reverse(hero.games.len()), Reverse(hero.wins), hero.hero));
    heroes
}

pub(super) fn highlights(heroes: &[HeroStats]) -> HashMap<u32, &'static str> {
    let eligible = heroes.iter().filter(|hero| hero.games.len() >= 5);
    let mut best = 0_f64;
    let mut worst = 100_f64;
    for hero in eligible.clone() {
        best = best.max(hero.win_rate());
        worst = worst.min(hero.win_rate());
    }
    let mut labels = HashMap::new();
    if best > worst {
        for hero in eligible {
            if hero.win_rate() == best {
                labels.insert(hero.hero, "Best");
            } else if hero.win_rate() == worst {
                labels.insert(hero.hero, "Worst");
            }
        }
    }
    labels
}
