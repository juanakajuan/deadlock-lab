use super::*;
use chrono::{DateTime, Local};
use std::cmp::Reverse;
use std::collections::HashMap;

const DAY: i64 = 86_400;
const PLOT_TOP: f32 = 0.12;
const PLOT_BOTTOM: f32 = 0.88;
const PLOT_LEFT: f32 = 0.03;
const PLOT_RIGHT: f32 = 0.97;

#[derive(Clone)]
struct RankPoint {
    id: u64,
    start: i64,
    hero: u32,
    outcome: Outcome,
    badge: Option<Rank>,
    delta: i32,
    points: i32,
    x: f32,
    y: f32,
    badge_changed: bool,
}

struct RankRecord {
    badge: Rank,
    name: &'static str,
    games: usize,
    wins: usize,
    losses: usize,
    points: Option<i32>,
}

struct HeroRank {
    hero: u32,
    games: usize,
    wins: usize,
    losses: usize,
    points: Option<i32>,
    peak: Option<Rank>,
}

struct RankHistory {
    points: Vec<RankPoint>,
    ranked_games: usize,
    missing: usize,
    current: Option<Rank>,
    peak: Option<Rank>,
    week: Option<i32>,
    month: Option<i32>,
    records: Vec<RankRecord>,
    heroes: Vec<HeroRank>,
}

fn window_delta(points: &[RankPoint], now: i64, days: i64) -> Option<i32> {
    let cutoff = now - days * DAY;
    let mut any = false;
    let mut sum = 0;
    for point in points.iter().filter(|point| point.start >= cutoff) {
        any = true;
        sum += point.delta;
    }
    any.then_some(sum)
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
        let mut missing = 0;
        let mut cumulative = 0;
        let mut previous_badge = None;
        for game in &ranked {
            let Some(delta) = game.ranked_delta else {
                missing += 1;
                continue;
            };
            cumulative += delta;
            let badge = game.ranked_badge;
            let badge_changed = badge.is_some() && badge != previous_badge;
            if badge.is_some() {
                previous_badge = badge;
            }
            points.push(RankPoint {
                id: game.id,
                start: game.start,
                hero: game.me.hero,
                outcome: game.result(),
                badge,
                delta,
                points: cumulative,
                x: 0.,
                y: 0.,
                badge_changed,
            });
        }
        if !points.is_empty() {
            let min_start = points.iter().map(|point| point.start).min().unwrap_or(0);
            let max_start = points.iter().map(|point| point.start).max().unwrap_or(0);
            let min_points = points.iter().map(|point| point.points).min().unwrap_or(0);
            let max_points = points.iter().map(|point| point.points).max().unwrap_or(0);
            let span = max_start - min_start;
            let range = max_points - min_points;
            let count = points.len();
            for (index, point) in points.iter_mut().enumerate() {
                let time_x = if count == 1 {
                    0.5
                } else if span > 0 {
                    (point.start - min_start) as f32 / span as f32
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
        }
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
                let record = tiers.entry(badge.tier()).or_insert_with(|| RankRecord {
                    badge,
                    name: badge.tier_name(),
                    games: 0,
                    wins: 0,
                    losses: 0,
                    points: None,
                });
                record.badge = record.badge.max(badge);
                record.games += 1;
                record.wins += usize::from(win);
                record.losses += usize::from(!win);
                if let Some(delta) = game.ranked_delta {
                    record.points = Some(record.points.unwrap_or(0) + delta);
                }
            }
            let hero = heroes.entry(game.me.hero).or_insert_with(|| HeroRank {
                hero: game.me.hero,
                games: 0,
                wins: 0,
                losses: 0,
                points: None,
                peak: game.ranked_badge,
            });
            hero.games += 1;
            hero.wins += usize::from(win);
            hero.losses += usize::from(!win);
            if let Some(delta) = game.ranked_delta {
                hero.points = Some(hero.points.unwrap_or(0) + delta);
            }
            if let Some(badge) = game.ranked_badge {
                hero.peak = Some(hero.peak.map_or(badge, |peak| peak.max(badge)));
            }
        }
        let mut records: Vec<RankRecord> = tiers.into_values().collect();
        records.sort_by_key(|record| Reverse(record.badge.tier()));
        let mut heroes: Vec<HeroRank> = heroes.into_values().collect();
        heroes.sort_by_key(|hero| (Reverse(hero.games), Reverse(hero.wins), hero.hero));

        Self {
            points,
            ranked_games,
            missing,
            current,
            peak,
            week,
            month,
            records,
            heroes,
        }
    }
}

fn signed(value: i32) -> String {
    let sign = match value {
        value if value > 0 => "+",
        value if value < 0 => "-",
        _ => "",
    };
    format!("{sign}{}", grouped(value.unsigned_abs().into()))
}

fn delta_color(value: Option<i32>) -> u32 {
    match value {
        Some(value) if value > 0 => WIN,
        Some(value) if value < 0 => LOSS,
        _ => MUTED,
    }
}

fn delta_text(value: Option<i32>, size: f32) -> Div {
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
        .min_w_0()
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

fn outcome_color(outcome: Outcome) -> u32 {
    match outcome {
        Outcome::Win => WIN,
        Outcome::Loss => LOSS,
        _ => MUTED,
    }
}

fn outcome_label(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Win => "Victory",
        Outcome::Loss => "Defeat",
        Outcome::Penalized => "Penalized",
        Outcome::PartyPenalty => "Party penalty",
        Outcome::NotScored => "Not scored",
    }
}

fn point_tip(point: &RankPoint) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let heading = format!(
        "{}  ·  {}",
        outcome_label(point.outcome),
        date_label(point.start)
    );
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

fn chart(history: &RankHistory, compact: bool) -> Div {
    let height = if compact { 160. } else { 220. };
    let min = history
        .points
        .iter()
        .map(|point| point.points)
        .min()
        .unwrap_or(0);
    let max = history
        .points
        .iter()
        .map(|point| point.points)
        .max()
        .unwrap_or(0);
    let middle = ((i64::from(min) + i64::from(max)) / 2) as i32;
    let axis = column()
        .w(dp(64.))
        .flex_none()
        .h(dp(height))
        .pt(dp(height * PLOT_TOP))
        .pb(dp(height * (1. - PLOT_BOTTOM)))
        .justify_between()
        .items_end()
        .children([max, middle, min].map(|value| text(signed(value), 12., MUTED)));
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
            .bg(rgb(outcome_color(point.outcome)))
            .border_1()
            .border_color(rgb(PANEL))
            .tooltip(point_tip(point))
            .into_any_element()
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
                    .tooltip(point_tip(point))
                    .into_any_element(),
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
    let first = history.points.first().map(|point| point.start).unwrap_or(0);
    let last = history.points.last().map(|point| point.start).unwrap_or(0);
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
                .child(
                    row()
                        .gap(dp(5.))
                        .child(div().size(dp(7.)).rounded_full().bg(rgb(WIN)))
                        .child(label("Win")),
                )
                .child(
                    row()
                        .gap(dp(5.))
                        .child(div().size(dp(7.)).rounded_full().bg(rgb(LOSS)))
                        .child(label("Loss")),
                )
                .when(
                    history.points.iter().any(|point| point.badge_changed),
                    |row| row.child(label("Rank change shown above its match")),
                ),
        )
}

fn table_line(cells: [Div; 5], widths: [f32; 5], compact: bool) -> Div {
    row()
        .w_full()
        .px(dp(if compact { 10. } else { 14. }))
        .children(
            cells
                .into_iter()
                .zip(widths)
                .enumerate()
                .map(|(index, (cell, width))| {
                    row()
                        .w(relative(width))
                        .min_w_0()
                        .when(index != 0, |row| row.justify_end())
                        .child(cell)
                }),
        )
}

fn record_row(record: &RankRecord, compact: bool) -> Div {
    let size = if compact { 13. } else { 14. };
    let win_rate = if record.games == 0 {
        "—".into()
    } else {
        format!("{:.0}%", 100. * record.wins as f32 / record.games as f32)
    };
    let win_color = if record.wins * 2 >= record.games {
        WIN
    } else {
        LOSS
    };
    let cells = [
        row()
            .gap(dp(7.))
            .min_w_0()
            .child(rank_icon(record.badge, if compact { 26. } else { 30. }))
            .child(
                ellipsis(record.name, size, TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1(),
            ),
        text(record.games.to_string(), size, TEXT_STAT),
        text(
            format!("{}W {}L", record.wins, record.losses),
            size,
            TEXT_STAT,
        ),
        text(win_rate, size, win_color).font_weight(FontWeight::SEMIBOLD),
        delta_text(record.points, size),
    ];
    table_line(cells, [0.34, 0.12, 0.18, 0.16, 0.20], compact)
        .py(dp(8.))
        .border_t_1()
        .border_color(rgb(BORDER_SUBTLE))
}

fn hero_row(hero: &HeroRank, compact: bool) -> Div {
    let size = if compact { 13. } else { 14. };
    let win_rate = if hero.games == 0 {
        "—".into()
    } else {
        format!("{:.0}%", 100. * hero.wins as f32 / hero.games as f32)
    };
    let win_color = if hero.wins * 2 >= hero.games {
        WIN
    } else {
        LOSS
    };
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
        text(hero.games.to_string(), size, TEXT_STAT),
        text(format!("{}W {}L", hero.wins, hero.losses), size, TEXT_STAT),
        text(win_rate, size, win_color).font_weight(FontWeight::SEMIBOLD),
        delta_text(hero.points, size),
    ];
    let peak_cell = row().min_w_0().child(peak);
    row()
        .w_full()
        .px(dp(if compact { 10. } else { 14. }))
        .children(
            cells
                .into_iter()
                .enumerate()
                .map(|(index, cell)| {
                    let width = [0.26, 0.10, 0.16, 0.14, 0.16][index];
                    row()
                        .w(relative(width))
                        .min_w_0()
                        .when(index != 0, |row| row.justify_end())
                        .child(cell)
                })
                .chain(std::iter::once(
                    row()
                        .w(relative(0.18))
                        .min_w_0()
                        .justify_end()
                        .child(peak_cell),
                )),
        )
        .py(dp(8.))
        .border_t_1()
        .border_color(rgb(BORDER_SUBTLE))
}

pub(super) fn rank_view(games: &[Game], current_rank: Option<Rank>, compact: bool) -> Div {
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
    if history.points.is_empty() {
        let message = if history.ranked_games == 0 {
            "No ranked games loaded yet. Play a ranked match, or press Refresh to fetch ranked match history."
        } else {
            "Ranked games are loaded, but none reported rank points. Refresh after the next ranked match."
        };
        view = view.child(panel().p(dp(18.)).child(body(message, 14., MUTED)));
    } else {
        view = view.child(chart(&history, compact));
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
    }
    if !history.records.is_empty() {
        let header = table_line(
            ["Rank", "Games", "W–L", "Win %", "Points"].map(label),
            [0.34, 0.12, 0.18, 0.16, 0.20],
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
        let header = row()
            .w_full()
            .px(dp(if compact { 10. } else { 14. }))
            .py(dp(9.))
            .bg(rgb(SURFACE))
            .children(
                ["Hero", "Games", "W–L", "Win %", "Points", "Peak"]
                    .map(label)
                    .into_iter()
                    .enumerate()
                    .map(|(index, cell)| {
                        let width = [0.26, 0.10, 0.16, 0.14, 0.16, 0.18][index];
                        row()
                            .w(relative(width))
                            .min_w_0()
                            .when(index != 0, |row| row.justify_end())
                            .child(cell)
                    }),
            );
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
    use serde_json::json;

    fn ranked_game(
        id: u64,
        start: i64,
        hero: u32,
        won: bool,
        badge: Option<u32>,
        delta: Option<i32>,
    ) -> Game {
        let mut game: Game = serde_json::from_value(json!({
            "id": id,
            "start": start,
            "duration": 600,
            "winner": if won { "Amber" } else { "Sapphire" },
            "mode": 1,
            "match_mode": 4,
            "me": {
                "account": 1, "hero": hero, "team": "Amber",
                "kills": 2, "deaths": 3, "assists": 4, "souls": 10000, "last_hits": 42
            },
            "roster": null
        }))
        .unwrap();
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
        assert_eq!(history.records[0].games, 5);
        assert_eq!(history.records[0].wins, 3);
        assert_eq!(history.records[0].losses, 2);
        assert_eq!(history.records[0].points, Some(700));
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
        assert_eq!(history.heroes[0].points, Some(0));
        assert_eq!(history.heroes[0].peak, None);
        assert_eq!(history.current, None);
        assert_eq!(history.peak, None);
    }
}
