use super::*;
use chrono::{DateTime, Local};
use std::cmp::Reverse;
use std::collections::HashMap;

const DAY: i64 = 86_400;
const PLOT_TOP: f32 = 0.12;
const PLOT_BOTTOM: f32 = 0.88;
const PLOT_LEFT: f32 = 0.03;
const PLOT_RIGHT: f32 = 0.97;

struct RankPoint {
    id: u64,
    start: i64,
    hero: u32,
    outcome: &'static str,
    tint: u32,
    badge: Option<Rank>,
    delta: i64,
    points: i64,
    x: f32,
    y: f32,
    badge_changed: bool,
}

#[derive(Default)]
struct Tally {
    games: usize,
    wins: usize,
    points: Option<i64>,
}

impl Tally {
    fn add(&mut self, win: bool, delta: Option<i32>) {
        self.games += 1;
        self.wins += usize::from(win);
        if let Some(delta) = delta {
            *self.points.get_or_insert(0) += i64::from(delta);
        }
    }

    fn record(&self) -> String {
        format!("{}W {}L", self.wins, self.games - self.wins)
    }
}

struct RankRecord {
    badge: Rank,
    tally: Tally,
}

struct HeroRank {
    hero: u32,
    tally: Tally,
    peak: Option<Rank>,
}

struct RankHistory {
    points: Vec<RankPoint>,
    bounds: Option<(i64, i64)>,
    ranked_games: usize,
    missing: usize,
    current: Option<Rank>,
    peak: Option<Rank>,
    week: Option<i64>,
    month: Option<i64>,
    records: Vec<RankRecord>,
    heroes: Vec<HeroRank>,
}

fn window_delta(points: &[RankPoint], now: i64, days: i64) -> Option<i64> {
    let cutoff = now.saturating_sub(days * DAY);
    points
        .iter()
        .filter(|p| (cutoff..=now).contains(&p.start))
        .map(|p| p.delta)
        .reduce(|sum, d| sum + d)
}

fn position_points(points: &mut [RankPoint]) -> Option<(i64, i64)> {
    let first = points.first()?;
    let min_start = first.start;
    let initial = first.points;
    let span = points.last()?.start.abs_diff(min_start);
    let (min_points, max_points) = points
        .iter()
        .map(|p| p.points)
        .fold((initial, initial), |(min, max), value| {
            (min.min(value), max.max(value))
        });
    let range = max_points - min_points;
    let count = points.len();
    for (index, point) in points.iter_mut().enumerate() {
        let time_x = if count == 1 {
            0.5
        } else if span > 0 {
            point.start.abs_diff(min_start) as f32 / span as f32
        } else {
            index as f32 / (count - 1) as f32
        };
        point.x = PLOT_LEFT + (PLOT_RIGHT - PLOT_LEFT) * time_x;
        point.y = if range == 0 {
            0.5
        } else {
            let value = (point.points - min_points) as f32 / range as f32;
            PLOT_TOP + (PLOT_BOTTOM - PLOT_TOP) * (1. - value)
        };
    }
    Some((min_points, max_points))
}

impl RankHistory {
    fn build(games: &[Game], current_rank: Option<Rank>, now: i64) -> Self {
        let mut ranked: Vec<&Game> = games
            .iter()
            .filter(|game| game.game_mode() == GameMode::Ranked)
            .collect();
        ranked.sort_by_key(|game| (game.start, game.id));
        let ranked_games = ranked.len();
        let mut points = Vec::new();
        let mut cumulative = 0;
        let mut previous_badge = None;
        for game in &ranked {
            let Some(delta) = game.ranked_delta else {
                continue;
            };
            let delta = i64::from(delta);
            cumulative += delta;
            let badge = game.ranked_badge;
            let badge_changed =
                previous_badge.is_some() && badge.is_some() && badge != previous_badge;
            if badge.is_some() {
                previous_badge = badge;
            }
            points.push(RankPoint {
                id: game.id,
                start: game.start,
                hero: game.me.hero,
                outcome: game.outcome(),
                tint: game.tint(),
                badge,
                delta,
                points: cumulative,
                x: 0.,
                y: 0.,
                badge_changed,
            });
        }
        let bounds = position_points(&mut points);
        let latest_badge = ranked.iter().rev().find_map(|game| game.ranked_badge);
        let current = current_rank.or(latest_badge);
        let peak = ranked
            .iter()
            .filter_map(|game| game.ranked_badge)
            .chain(current)
            .max();
        let week = window_delta(&points, now, 7);
        let month = window_delta(&points, now, 30);

        let mut tiers: HashMap<u8, RankRecord> = HashMap::new();
        let mut heroes: HashMap<u32, HeroRank> = HashMap::new();
        for game in &ranked {
            let outcome = game.result();
            if !matches!(outcome, Outcome::Win | Outcome::Loss) {
                continue;
            }
            let win = outcome == Outcome::Win;
            if let Some(badge) = game.ranked_badge {
                let record = tiers.entry(badge.tier()).or_insert(RankRecord {
                    badge,
                    tally: Tally::default(),
                });
                record.badge = record.badge.max(badge);
                record.tally.add(win, game.ranked_delta);
            }
            let hero = heroes.entry(game.me.hero).or_insert(HeroRank {
                hero: game.me.hero,
                tally: Tally::default(),
                peak: None,
            });
            hero.tally.add(win, game.ranked_delta);
            hero.peak = hero.peak.max(game.ranked_badge);
        }
        let mut records: Vec<RankRecord> = tiers.into_values().collect();
        records.sort_by_key(|record| Reverse(record.badge.tier()));
        let mut heroes: Vec<HeroRank> = heroes.into_values().collect();
        heroes.sort_by_key(|hero| {
            (
                Reverse(hero.tally.games),
                Reverse(hero.tally.wins),
                hero.hero,
            )
        });

        Self {
            bounds,
            missing: ranked_games - points.len(),
            points,
            ranked_games,
            current,
            peak,
            week,
            month,
            records,
            heroes,
        }
    }
}

fn signed(value: i64) -> String {
    let sign = match value {
        value if value > 0 => "+",
        value if value < 0 => "-",
        _ => "",
    };
    format!("{sign}{}", grouped(value.unsigned_abs()))
}

fn delta_color(value: Option<i64>) -> u32 {
    match value {
        Some(value) if value > 0 => WIN,
        Some(value) if value < 0 => LOSS,
        _ => MUTED,
    }
}

fn delta_text(value: Option<i64>, size: f32) -> Div {
    let label = value.map_or_else(|| "—".into(), signed);
    text(label, size, delta_color(value)).font_weight(FontWeight::SEMIBOLD)
}

fn date_label(timestamp: i64) -> String {
    DateTime::from_timestamp(timestamp, 0)
        .map(|date| date.with_timezone(&Local).format("%b %-d").to_string())
        .unwrap_or_default()
}

fn rank_value(rank: Option<Rank>, compact: bool) -> Div {
    match rank {
        Some(rank) => row()
            .gap(dp(7.))
            .min_w_0()
            .child(rank_icon(rank, if compact { 24. } else { 28. }))
            .child(
                ellipsis(rank.label(), if compact { 14. } else { 16. }, TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1(),
            ),
        None => text("—", if compact { 20. } else { 24. }, MUTED),
    }
}

fn summary_card(name: &'static str, value: Div, hint: Option<&'static str>, compact: bool) -> Div {
    panel()
        .flex_1()
        .p(dp(if compact { 11. } else { 15. }))
        .gap(dp(5.))
        .child(label(name))
        .child(value)
        .when_some(hint, |card, hint| card.child(text(hint, 12., MUTED)))
}

fn summary_cards(history: &RankHistory, compact: bool) -> Div {
    let size = if compact { 20. } else { 24. };
    div()
        .flex()
        .gap(dp(9.))
        .child(summary_card(
            "Current rank",
            rank_value(history.current, compact),
            None,
            compact,
        ))
        .child(summary_card(
            "Peak rank",
            rank_value(history.peak, compact),
            None,
            compact,
        ))
        .child(summary_card(
            "Last 7 days",
            delta_text(history.week, size),
            Some("rank points"),
            compact,
        ))
        .child(summary_card(
            "Last 30 days",
            delta_text(history.month, size),
            Some("rank points"),
            compact,
        ))
}

fn point_tip(point: &RankPoint) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let heading = format!("{}  ·  {}", point.outcome, date_label(point.start));
    let lines = vec![
        (heading.into(), TEXT),
        (
            format!(
                "{}  ·  {}",
                hero_name(point.hero),
                point.badge.map_or_else(|| "Unranked".into(), Rank::label)
            )
            .into(),
            TEXT_SECONDARY,
        ),
        (
            format!("{} rank points  ·  #{}", signed(point.delta), point.id).into(),
            delta_color(Some(point.delta)),
        ),
    ];
    build::tip(lines)
}

fn chart(history: &RankHistory, (min, max): (i64, i64), compact: bool) -> Div {
    let height = if compact { 160. } else { 220. };
    let middle = min.midpoint(max);
    let ticks = [
        Some(max),
        (middle != min && middle != max).then_some(middle),
        (min != max).then_some(min),
    ];
    let axis = column()
        .w(dp(64.))
        .flex_none()
        .h(dp(height))
        .pt(dp(height * PLOT_TOP))
        .pb(dp(height * (1. - PLOT_BOTTOM)))
        .when(min == max, |axis| axis.justify_center())
        .when(min != max, |axis| axis.justify_between())
        .items_end()
        .children(
            ticks
                .into_iter()
                .flatten()
                .map(|value| text(signed(value), 12., MUTED)),
        );
    let line_points: Vec<(f32, f32)> = history
        .points
        .iter()
        .map(|point| (point.x, point.y))
        .collect();
    let line = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if line_points.len() < 2 {
                return;
            }
            let stroke = dp(2.).to_pixels(window.rem_size());
            let mut path = PathBuilder::stroke(stroke);
            for (index, &(x, y)) in line_points.iter().enumerate() {
                let target = point(
                    bounds.origin.x + bounds.size.width * x,
                    bounds.origin.y + bounds.size.height * y,
                );
                if index == 0 {
                    path.move_to(target);
                } else {
                    path.line_to(target);
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(TEXT_SECONDARY));
            }
        },
    )
    .absolute()
    .size_full();
    let grid = [PLOT_TOP, 0.5, PLOT_BOTTOM].map(|y| {
        div()
            .absolute()
            .top(relative(y))
            .w_full()
            .h(dp(1.))
            .bg(rgb(BORDER_SUBTLE))
    });
    let badge_size = if compact { 16. } else { 20. };
    let marker_size = if compact { 7. } else { 8. };
    let markers = history.points.iter().map(|point| {
        row()
            .id(("rank-point", point.id))
            .absolute()
            .left(relative(point.x))
            .top(relative(point.y))
            .ml(dp(-marker_size / 2.))
            .mt(dp(-marker_size / 2.))
            .size(dp(marker_size))
            .rounded_full()
            .bg(rgb(point.tint))
            .border_1()
            .border_color(rgb(PANEL))
            .tooltip(point_tip(point))
    });
    let badges = history
        .points
        .iter()
        .filter(|point| point.badge_changed)
        .filter_map(|point| {
            let badge = point.badge?;
            Some(
                row()
                    .id(("rank-change", point.id))
                    .absolute()
                    .left(relative(point.x))
                    .top(relative(point.y))
                    .ml(dp(-badge_size / 2.))
                    .mt(dp(-badge_size - 2.))
                    .child(rank_icon(badge, badge_size))
                    .tooltip(point_tip(point)),
            )
        });
    let plot = div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(dp(height))
        .children(grid)
        .child(line)
        .children(markers)
        .children(badges);
    let first = history.points[0].start;
    let last = history.points[history.points.len() - 1].start;
    panel()
        .p(dp(if compact { 14. } else { 20. }))
        .gap(dp(12.))
        .child(
            row()
                .justify_between()
                .gap(dp(12.))
                .child(heading(
                    "Rank points over time",
                    if compact { 17. } else { 18. },
                ))
                .child(label("Cumulative reported progress")),
        )
        .child(
            row().gap(dp(10.)).child(axis).child(
                column().flex_1().min_w_0().gap(dp(6.)).child(plot).child(
                    row()
                        .justify_between()
                        .child(label(date_label(first)))
                        .when(last != first, |row| row.child(label(date_label(last)))),
                ),
            ),
        )
        .child(
            row()
                .gap(dp(14.))
                .children([("Win", WIN), ("Loss", LOSS)].map(|(name, color)| {
                    row()
                        .gap(dp(5.))
                        .child(div().size(dp(7.)).rounded_full().bg(rgb(color)))
                        .child(label(name))
                }))
                .when(
                    history.points.iter().any(|point| point.badge_changed),
                    |row| row.child(label("Rank change shown above its match")),
                ),
        )
}

const TIER_WIDTHS: [f32; 5] = [0.34, 0.12, 0.18, 0.16, 0.20];
const HERO_WIDTHS: [f32; 6] = [0.26, 0.10, 0.16, 0.14, 0.16, 0.18];

fn win_rate_cell(wins: usize, games: usize, size: f32) -> Div {
    let color = if wins * 2 >= games { WIN } else { LOSS };
    text(
        format!("{:.0}%", 100. * wins as f32 / games as f32),
        size,
        color,
    )
    .font_weight(FontWeight::SEMIBOLD)
}
fn record_row(record: &RankRecord, compact: bool) -> Div {
    let size = if compact { 13. } else { 14. };
    let cells = [
        row()
            .gap(dp(7.))
            .min_w_0()
            .child(rank_icon(record.badge, if compact { 26. } else { 30. }))
            .child(
                ellipsis(record.badge.tier_name(), size, TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1(),
            ),
        text(record.tally.games.to_string(), size, TEXT_STAT),
        text(record.tally.record(), size, TEXT_STAT),
        win_rate_cell(record.tally.wins, record.tally.games, size),
        delta_text(record.tally.points, size),
    ];
    table_line(cells, TIER_WIDTHS, compact)
        .py(dp(8.))
        .border_t_1()
        .border_color(rgb(BORDER_SUBTLE))
}

fn hero_row(hero: &HeroRank, compact: bool) -> Div {
    let size = if compact { 13. } else { 14. };
    let peak = match hero.peak {
        Some(rank) => row()
            .gap(dp(5.))
            .child(rank_icon(rank, if compact { 18. } else { 20. }))
            .child(text(rank.label(), 12., TEXT_SECONDARY)),
        None => text("—", size, MUTED),
    };
    let cells = [
        row()
            .gap(dp(7.))
            .min_w_0()
            .child(
                portrait(hero.hero, true)
                    .size(dp(if compact { 28. } else { 32. }))
                    .rounded(dp(RADIUS_XS)),
            )
            .child(
                ellipsis(hero_name(hero.hero), size, TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1(),
            ),
        text(hero.tally.games.to_string(), size, TEXT_STAT),
        text(hero.tally.record(), size, TEXT_STAT),
        win_rate_cell(hero.tally.wins, hero.tally.games, size),
        delta_text(hero.tally.points, size),
        row().min_w_0().child(peak),
    ];
    table_line(cells, HERO_WIDTHS, compact)
        .py(dp(8.))
        .border_t_1()
        .border_color(rgb(BORDER_SUBTLE))
}

pub(in crate::ui) fn rank_view(games: &[Game], current_rank: Option<Rank>, compact: bool) -> Div {
    let now = Local::now().timestamp();
    let history = RankHistory::build(games, current_rank, now);
    let noun = if history.ranked_games == 1 {
        "game"
    } else {
        "games"
    };
    let scope = format!(
        "Ranked only  ·  {} ranked {noun} loaded",
        history.ranked_games
    );
    let mut view = column()
        .w_full()
        .flex_none()
        .gap(dp(12.))
        .child(title("Rank progression", scope, compact))
        .child(summary_cards(&history, compact));
    if let Some(bounds) = history.bounds {
        view = view.child(chart(&history, bounds, compact));
        let mut note = String::from(
            "Cumulative rank points are relative to the first ranked game with reported progress.",
        );
        if history.missing > 0 {
            note.push_str(&format!(
                " {} ranked {} without reported rank points {} hidden, not shown as zero.",
                history.missing,
                if history.missing == 1 {
                    "game"
                } else {
                    "games"
                },
                if history.missing == 1 { "is" } else { "are" },
            ));
        }
        note.push_str(" Sidebar filters do not change this view.");
        view = view.child(body(note, 12., MUTED));
    } else {
        let message = if history.ranked_games == 0 {
            "No ranked games loaded yet. Play a ranked match, or press Refresh to fetch ranked match history."
        } else {
            "Ranked games are loaded, but none reported rank points. Refresh after the next ranked match."
        };
        view = view.child(panel().p(dp(18.)).child(body(message, 14., MUTED)));
    }
    if !history.records.is_empty() {
        let header = table_line(
            ["Rank", "Games", "W–L", "Win %", "Points"].map(label),
            TIER_WIDTHS,
            compact,
        )
        .py(dp(9.))
        .bg(rgb(SURFACE));
        view = view
            .child(title("Record per rank", "Scored ranked games".into(), compact).mt(dp(6.)))
            .child(
                panel().child(header).children(
                    history
                        .records
                        .iter()
                        .map(|record| record_row(record, compact)),
                ),
            );
    }
    if !history.heroes.is_empty() {
        let header = table_line(
            ["Hero", "Games", "W–L", "Win %", "Points", "Peak"].map(label),
            HERO_WIDTHS,
            compact,
        )
        .py(dp(9.))
        .bg(rgb(SURFACE));
        view = view
            .child(title("Ranked by hero", "Scored ranked games".into(), compact).mt(dp(6.)))
            .child(
                panel()
                    .child(header)
                    .children(history.heroes.iter().map(|hero| hero_row(hero, compact))),
            );
    }
    view
}

#[cfg(test)]
mod tests {
    use super::{DAY, RankHistory};
    use crate::model::{Game, Outcome, Rank};

    fn ranked_game(
        id: u64,
        start: i64,
        hero: u32,
        won: bool,
        badge: Option<u32>,
        delta: Option<i32>,
    ) -> Game {
        let mut game = crate::model::test_game(id, hero, won);
        game.start = start;
        game.match_mode = Some(4);
        game.ranked_badge = badge.and_then(Rank::from_badge);
        game.ranked_delta = delta;
        game
    }

    #[test]
    fn rank_history_sums_deltas_skips_missing_values_and_tracks_current_peak_and_windows() {
        let now = 1_800_000_000;
        let games = [
            ranked_game(3, now - 20 * DAY, 1, true, Some(42), Some(350)),
            ranked_game(2, now - 5 * DAY, 2, false, Some(43), Some(-175)),
            ranked_game(1, now - 2 * DAY, 1, false, Some(43), None),
            ranked_game(4, now - 2 * DAY + 60, 1, true, Some(43), Some(350)),
            ranked_game(5, now - 2 * DAY + 120, 1, true, Some(43), Some(175)),
        ];
        let history = RankHistory::build(&games, None, now);
        assert_eq!(history.ranked_games, 5);
        assert_eq!(history.missing, 1);
        assert_eq!(history.points.len(), 4);
        assert!(!history.points[0].badge_changed);
        assert!(history.points[1].badge_changed);
        assert_eq!(
            history
                .points
                .iter()
                .map(|point| point.id)
                .collect::<Vec<_>>(),
            [3, 2, 4, 5]
        );
        assert_eq!(
            history
                .points
                .iter()
                .map(|point| point.points)
                .collect::<Vec<_>>(),
            [350, 175, 525, 700]
        );
        assert_eq!(history.current, Rank::from_badge(43));
        assert_eq!(history.peak, Rank::from_badge(43));
        assert_eq!(history.week, Some(350));
        assert_eq!(history.month, Some(700));
        assert_eq!(history.records.len(), 1);
        assert_eq!(history.records[0].tally.games, 5);
        assert_eq!(history.records[0].tally.wins, 3);
        assert_eq!(history.records[0].tally.record(), "3W 2L");
        assert_eq!(history.records[0].tally.points, Some(700));
        assert_eq!(history.heroes.len(), 2);
    }

    #[test]
    fn rank_history_reports_no_window_delta_without_matches_and_keeps_flat_points_centered() {
        let now = 1_800_000_000;
        let games = [
            ranked_game(1, now - 60 * DAY, 1, true, Some(42), Some(0)),
            ranked_game(2, now - 61 * DAY, 1, false, Some(42), Some(0)),
        ];
        let history = RankHistory::build(&games, Rank::from_badge(93), now);
        assert_eq!(history.week, None);
        assert_eq!(history.month, None);
        assert_eq!(history.current, Rank::from_badge(93));
        assert_eq!(history.peak, Rank::from_badge(93));
        assert!(history.points.iter().all(|point| point.y == 0.5));
        assert!(history.points.iter().any(|point| point.x < 0.5));
        assert!(history.points.iter().any(|point| point.x > 0.5));
    }

    #[test]
    fn non_ranked_and_unscored_games_do_not_enter_records_or_heroes() {
        let now = 1_800_000_000;
        let mut standard = ranked_game(10, now - DAY, 3, true, Some(42), Some(350));
        standard.match_mode = None;
        let mut unscored = ranked_game(11, now - DAY + 1, 4, false, None, Some(0));
        unscored.me.outcome = Some(Outcome::NotScored);
        let games = [
            standard,
            unscored,
            ranked_game(12, now - DAY + 2, 1, true, None, Some(0)),
        ];
        let history = RankHistory::build(&games, None, now);
        assert_eq!(history.ranked_games, 2);
        assert!(history.records.is_empty());
        assert_eq!(history.heroes.len(), 1);
        assert_eq!(history.heroes[0].hero, 1);
        assert_eq!(history.heroes[0].tally.points, Some(0));
        assert_eq!(history.heroes[0].peak, None);
        assert_eq!(history.current, None);
        assert_eq!(history.peak, None);
    }
}
