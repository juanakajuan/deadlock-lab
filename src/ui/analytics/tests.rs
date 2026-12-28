use super::stats::*;
use crate::model::{Award, GameMode, Outcome, test_game as game};
use std::{cmp::Ordering, collections::HashMap};

#[test]
fn previous_requires_earlier_start_same_hero_mode_and_scored_result() {
    let selected = game(10, 1, true);
    let mut same_time = game(9, 1, true);
    same_time.start = selected.start;
    let mut ranked = game(8, 1, true);
    ranked.match_mode = Some(4);
    let mut unscored = game(7, 1, true);
    unscored.me.outcome = Some(Outcome::NotScored);
    let mut penalized = game(6, 1, true);
    penalized.me.outcome = Some(Outcome::Penalized);
    let games = [
        game(11, 1, true),
        selected.clone(),
        same_time,
        ranked,
        unscored,
        penalized,
        game(5, 2, true),
        game(4, 1, false),
        game(3, 1, true),
    ];
    let prior = previous(&games, &selected);
    assert_eq!(prior.iter().map(|g| g.id).collect::<Vec<_>>(), [4, 3]);
    assert!(previous(&games, &games[8]).is_empty());
}

#[test]
fn per_minute_averages_count_reported_zeros_but_skip_missing_values_and_zero_duration() {
    let mut fast = game(1, 1, true);
    fast.me.damage = Some(20000);
    fast.me.healing = Some(0);
    let mut slow = game(2, 1, false);
    slow.duration = 1200;
    slow.me.damage = Some(10000);
    let mut untimed = game(3, 1, true);
    untimed.duration = 0;
    untimed.me.healing = Some(2000);
    let games = [&fast, &slow, &untimed];
    assert_eq!(Metric::SoulsPerMinute.average(&games), (Some(750.), 2));
    assert_eq!(Metric::LastHitsPerMinute.value(&fast), Some(4.2));
    assert_eq!(Metric::LastHitsPerMinute.value(&untimed), None);
    assert_eq!(Metric::DamagePerMinute.average(&games), (Some(1250.), 2));
    assert_eq!(Metric::HealingPerMinute.average(&games), (Some(0.), 1));
    assert_eq!(
        Metric::HealingPerMinute.average(&[&slow, &untimed]),
        (None, 0)
    );
    assert_eq!(Metric::Deaths.average(&games), (Some(5.), 3));
}

#[test]
fn differences_reward_fewer_deaths_and_ignore_changes_below_display_precision() {
    assert_eq!(
        Metric::Deaths.difference(2., 3.5),
        (-1.5, Ordering::Greater)
    );
    assert_eq!(Metric::Kills.difference(2., 3.5), (-1.5, Ordering::Less));
    assert_eq!(Metric::Assists.difference(3., 3.01), (0., Ordering::Equal));
}

#[test]
fn records_use_selected_mode_and_keep_real_zeros_distinct_from_missing_stats() {
    let mut ranked = game(1, 1, false);
    ranked.match_mode = Some(4);
    ranked.me.kills = 30;
    ranked.me.healing = Some(12345);
    let mut short = game(2, 2, true);
    short.duration = 300;
    short.me.damage = Some(0);
    let mut long = game(3, 2, false);
    long.me.souls = 15000;
    long.me.kills = 8;
    let mut penalty = game(4, 3, false);
    penalty.me.outcome = Some(Outcome::PartyPenalty);
    penalty.me.kills = 50;
    let history = [ranked, short, long, penalty];
    let games: Vec<_> = scored(&history, Some(GameMode::Standard)).collect();
    assert_eq!(Metric::Kills.record(&games), (Some((8., &history[2])), 2));
    assert_eq!(
        Metric::SoulsPerMinute.record(&games),
        (Some((2000., &history[1])), 2)
    );
    assert_eq!(Metric::Damage.record(&games), (Some((0., &history[1])), 1));
    assert_eq!(Metric::Healing.record(&games), (None, 0));
    let all: Vec<_> = scored(&history, None).collect();
    assert_eq!(
        Metric::Healing.record(&all),
        (Some((12345., &history[0])), 1)
    );
    assert_eq!(Metric::Kills.record(&all), (Some((30., &history[0])), 3));
}

#[test]
fn hero_rows_show_averages_recent_five_and_only_rank_distinct_rates_at_five_games() {
    let mut history: Vec<_> = (1..=6).map(|id| game(id, 1, id != 3)).collect();
    history[0].me.kills = 8;
    history[0].me.deaths = 2;
    history[0].me.assists = 13;
    history.extend((7..=11).map(|id| game(id, 2, id == 7)));
    history.extend((12..=15).map(|id| game(id, 3, true)));
    let games: Vec<_> = scored(&history, None).collect();
    let rows = heroes(&games);
    let first = &rows[0];
    assert_eq!((first.hero, first.games.len(), first.wins), (1, 6, 5));
    assert_eq!(
        first.recent().collect::<Vec<_>>(),
        [true, false, true, true, true]
    );
    assert_eq!(Metric::Kills.average(&first.games).0, Some(3.));
    assert_eq!(Metric::Deaths.average(&first.games).0, Some(4.5));
    assert_eq!(Metric::Assists.average(&first.games).0, Some(5.5));
    assert_eq!(rows[1].win_rate(), 20.);
    assert!(highlights(&rows[1..]).is_empty());
    assert_eq!(
        highlights(&rows),
        HashMap::from([(1, "Best"), (2, "Worst")])
    );
}

#[test]
fn tied_heroes_do_not_get_conflicting_ranks() {
    let games: Vec<_> = (1..=10)
        .map(|id| game(id, if id > 5 { 1 } else { 2 }, true))
        .collect();
    let rows = heroes(&games.iter().collect::<Vec<_>>());
    assert!(highlights(&rows).is_empty());
}

#[test]
fn award_rate_combines_mvp_and_key_without_assuming_unchecked_games_had_no_award() {
    let mut mvp = game(1, 1, true);
    mvp.me.award = Some(Award::Mvp);
    let mut key = game(2, 1, true);
    key.me.award = Some(Award::KeyPlayer);
    let mut other = game(3, 1, false);
    assert_eq!(heroes(&[&mvp, &key, &other])[0].award_rate(), "67%");
    assert_eq!(heroes(&[&other])[0].award_rate(), "0%");
    other.details_checked = false;
    assert_eq!(heroes(&[&mvp, &key, &other])[0].award_rate(), "≥66%");
    assert_eq!(heroes(&[&other])[0].award_rate(), "—");
}

#[test]
fn comparison_uses_latest_twenty_matching_games_even_when_history_is_unsorted() {
    let mut games: Vec<_> = (1..=23).map(|id| game(id, 1, id % 2 == 0)).collect();
    games.push(game(24, 2, true));
    games.rotate_left(8);
    let prior = previous(&games, &game(25, 1, true));
    assert_eq!(
        prior.iter().map(|g| g.id).collect::<Vec<_>>(),
        (4..=23).rev().collect::<Vec<_>>()
    );
}
