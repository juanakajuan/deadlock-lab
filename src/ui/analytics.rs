mod rank;
mod stats;
#[cfg(test)]
mod tests;

use super::*;
use crate::performance::{BaselineMap, PerformanceMetric, score_for};
use stats::{Metric, heroes, highlights, previous, scored};
use std::cmp::Ordering;

pub(super) fn rank_view(games: &[Game], current_rank: Option<Rank>, compact: bool) -> Div {
    rank::rank_view(games, current_rank, compact)
}

fn panel() -> Div {
    column()
        .min_w_0()
        .rounded(dp(RADIUS_MD))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(PANEL))
        .overflow_hidden()
}

fn title(name: &'static str, context: String, compact: bool) -> Div {
    row()
        .gap(dp(12.))
        .justify_between()
        .child(heading(name, if compact { 20. } else { 22. }).flex_none())
        .child(ellipsis(context, 13., MUTED))
}

fn whole(value: f64) -> String {
    grouped(value.round() as u64)
}

fn decimal(value: f64) -> String {
    let tenths = (value * 10.).round() as u64;
    format!("{}.{}", grouped(tenths / 10), tenths % 10)
}

struct RecordEntry {
    icon: &'static str,
    name: &'static str,
    reported: usize,
    best: Option<(String, u32, u64)>,
}

struct HeroRowData {
    hero: u32,
    games: usize,
    wins: usize,
    rate: f64,
    kda: String,
    souls: String,
    award_rate: String,
    recent: Vec<bool>,
    highlight: Option<&'static str>,
}

pub(super) struct DashboardCache {
    count: usize,
    records: [RecordEntry; 4],
    heroes: Vec<HeroRowData>,
    has_highlights: bool,
}

impl DashboardCache {
    fn build(games: &[Game], mode: Option<GameMode>) -> Self {
        let games: Vec<_> = scored(games, mode).collect();
        let specs = [
            (Metric::Kills, "kill.svg", "Kills"),
            (Metric::Damage, "playerdmg.svg", "Damage"),
            (Metric::Healing, "heart.svg", "Healing"),
            (Metric::SoulsPerMinute, "souls.svg", "Souls/min"),
        ];
        let records = specs.map(|(metric, icon, name)| {
            let reported = games
                .iter()
                .filter(|game| metric.value(game).is_some())
                .count();
            let best = metric
                .record(&games)
                .map(|(value, game)| (whole(value), game.me.hero, game.id));
            RecordEntry {
                icon,
                name,
                reported,
                best,
            }
        });
        let list = heroes(&games);
        let ranks = highlights(&list);
        let has_highlights = !ranks.is_empty();
        let heroes = list
            .iter()
            .map(|hero| {
                let kda = [Metric::Kills, Metric::Deaths, Metric::Assists]
                    .map(|metric| format!("{:.1}", metric.average(&hero.games).0.unwrap()))
                    .join(" / ");
                let souls = Metric::SoulsPerMinute
                    .average(&hero.games)
                    .0
                    .map_or_else(|| "—".into(), whole);
                HeroRowData {
                    hero: hero.hero,
                    games: hero.games.len(),
                    wins: hero.wins,
                    rate: hero.win_rate(),
                    kda,
                    souls,
                    award_rate: hero.award_rate(),
                    recent: hero.recent().collect(),
                    highlight: ranks.get(&hero.hero).copied(),
                }
            })
            .collect();
        Self {
            count: games.len(),
            records,
            heroes,
            has_highlights,
        }
    }
}

fn record_card(entry: &RecordEntry, total: usize, compact: bool) -> Div {
    let size = if compact { 21. } else { 25. };
    panel()
        .flex_1()
        .p(dp(if compact { 11. } else { 15. }))
        .gap(dp(5.))
        .child(
            row()
                .gap(dp(6.))
                .child(icon(entry.icon, 14., GOLD))
                .child(label(entry.name))
                .when(entry.reported < total, |r| {
                    r.child(div().flex_1()).child(text(
                        format!("{}/{total}", entry.reported),
                        12.,
                        MUTED,
                    ))
                }),
        )
        .child(
            ellipsis(
                entry
                    .best
                    .as_ref()
                    .map_or_else(|| "—".into(), |(value, _, _)| value.clone()),
                size,
                TEXT,
            )
            .font_weight(FontWeight::SEMIBOLD),
        )
        .when_some(entry.best.as_ref(), |card, (_, hero, id)| {
            card.child(
                row()
                    .gap(dp(6.))
                    .child(portrait(*hero, true).size(dp(24.)).rounded(dp(RADIUS_XS)))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(ellipsis(hero_name(*hero), 13., TEXT_SECONDARY))
                            .child(ellipsis(format!("#{id}"), 12., MUTED)),
                    ),
            )
        })
        .when(entry.best.is_none(), |card| {
            card.child(text("No data", 13., MUTED))
        })
}

fn hero_line(cells: [Div; 7], compact: bool) -> Div {
    let widths = [0.27, 0.075, 0.085, 0.195, 0.115, 0.115, 0.145];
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
                        .when(index != 0, |r| r.justify_end())
                        .child(cell)
                }),
        )
}

fn hero_row(hero: &HeroRowData, compact: bool) -> Div {
    let n = hero.games;
    let color = if hero.rate >= 50. { WIN } else { LOSS };
    let size = if compact { 13. } else { 14. };
    let name = row()
        .flex_1()
        .min_w_0()
        .gap(dp(7.))
        .child(
            portrait(hero.hero, true)
                .size(dp(if compact { 30. } else { 34. }))
                .rounded(dp(RADIUS_XS)),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(ellipsis(hero_name(hero.hero), size, TEXT).font_weight(FontWeight::SEMIBOLD))
                .child(
                    row()
                        .gap(dp(6.))
                        .child(text(
                            format!("{}W {}L", hero.wins, n - hero.wins),
                            12.,
                            MUTED,
                        ))
                        .when_some(hero.highlight, |r, title| {
                            r.child(text(title, 12., GOLD).font_weight(FontWeight::SEMIBOLD))
                        }),
                ),
        );
    let form = row().gap(dp(2.)).children(hero.recent.iter().map(|&win| {
        let (letter, fg, bg) = if win {
            ("W", WIN, WIN_BG)
        } else {
            ("L", LOSS, LOSS_BG)
        };
        text(letter, 11., fg)
            .font_weight(FontWeight::SEMIBOLD)
            .w(dp(if compact { 13. } else { 15. }))
            .text_center()
            .bg(rgb(bg))
            .rounded(dp(3.))
    }));
    hero_line(
        [
            name,
            text(n.to_string(), size, TEXT_STAT),
            text(format!("{:.0}%", hero.rate), size, color).font_weight(FontWeight::SEMIBOLD),
            ellipsis(hero.kda.clone(), size, TEXT_STAT),
            ellipsis(hero.souls.clone(), size, SOULS),
            text(hero.award_rate.clone(), size, GOLD),
            form,
        ],
        compact,
    )
    .py(dp(8.))
    .border_t_1()
    .border_color(rgb(BORDER_SUBTLE))
}

pub(super) fn dashboard(
    games: &[Game],
    mode: Option<GameMode>,
    compact: bool,
    cache: &mut Option<DashboardCache>,
) -> Div {
    let data = cache.get_or_insert_with(|| DashboardCache::build(games, mode));
    let scope = mode.map_or_else(|| "All modes".into(), mode_label);
    let noun = if data.count == 1 { "game" } else { "games" };
    let view = column().w_full().flex_none().gap(dp(12.)).child(title(
        "Personal records",
        format!("{scope}  ·  {} scored {noun} loaded", data.count),
        compact,
    ));
    if data.count == 0 {
        return view.child(panel().p(dp(18.)).child(body(
            "No scored games loaded. Records and hero statistics appear after a win or loss.",
            14.,
            MUTED,
        )));
    }
    let cards = data
        .records
        .iter()
        .map(|entry| record_card(entry, data.count, compact));
    let header = [
        "Hero",
        "Games",
        "Win %",
        "Avg K / D / A",
        "Souls/min",
        "MVP/Key",
        "Last 5",
    ];
    let rows = data.heroes.iter().map(|hero| hero_row(hero, compact));
    let ranking = if !data.has_highlights {
        "Best and worst need different win rates with 5+ games each"
    } else {
        "Best and worst by win rate  ·  5+ games per hero"
    };
    let note = "Latest game on the right. MVP/Key counts either award. ≥ marks a minimum when award data is incomplete.";
    view.child(div().flex().gap(dp(9.)).children(cards))
        .child(title("Hero statistics", ranking.into(), compact).mt(dp(6.)))
        .child(
            panel()
                .child(
                    hero_line(header.map(label), compact)
                        .py(dp(9.))
                        .bg(rgb(SURFACE)),
                )
                .children(rows),
        )
        .child(body(note, 12., MUTED))
}

fn difference(metric: Metric, current: Option<f64>, average: Option<f64>, size: f32) -> Div {
    let Some((current, average)) = current.zip(average) else {
        return text("—", size, MUTED);
    };
    let (delta, direction) = metric.difference(current, average);
    let color = match direction {
        Ordering::Greater => WIN,
        Ordering::Less => LOSS,
        Ordering::Equal => return text("0.0", size, MUTED),
    };
    text(format!("{delta:+.1}"), size, color).font_weight(FontWeight::SEMIBOLD)
}

fn metric_number(metric: PerformanceMetric, value: f64) -> String {
    match metric {
        PerformanceMetric::Kda => format!("{value:.2}"),
        _ => whole(value),
    }
}

fn performance_panel(
    baselines: &BaselineMap,
    rank: Option<Rank>,
    game: &Game,
    compact: bool,
) -> Div {
    let Some((key, baseline, scored)) = score_for(baselines, game, rank) else {
        let unavailable = if matches!(game.result(), Outcome::Win | Outcome::Loss) {
            "Performance is unavailable until hero averages load for this match. Check your connection or press Refresh."
        } else {
            "Performance scores are shown for scored wins and losses."
        };
        return panel()
            .p(dp(if compact { 12. } else { 16. }))
            .gap(dp(8.))
            .child(heading("Performance score", 19.))
            .child(body(unavailable, 13., MUTED));
    };
    let size = if compact { 13. } else { 14. };
    let value_width = if compact { 76. } else { 96. };
    let ratio_width = if compact { 58. } else { 72. };
    let header = row()
        .py(dp(8.))
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(label("Stat").flex_1())
        .child(
            label("This game")
                .w(dp(value_width))
                .flex_none()
                .text_right(),
        )
        .child(
            label("Hero avg")
                .w(dp(value_width))
                .flex_none()
                .text_right(),
        )
        .child(label("vs avg").w(dp(ratio_width)).flex_none().text_right());
    let rows = scored.drivers.into_iter().map(|driver| {
        let value = driver
            .value
            .map_or_else(|| "—".into(), |v| metric_number(driver.metric, v));
        let baseline = driver
            .baseline
            .map_or_else(|| "—".into(), |v| metric_number(driver.metric, v));
        let (ratio, ratio_color) = match driver.ratio {
            Some(ratio) => {
                let color = if (ratio - 1.).abs() < 0.005 {
                    MUTED
                } else if ratio > 1. {
                    WIN
                } else {
                    LOSS
                };
                (format!("{ratio:.2}×"), color)
            }
            None => ("—".into(), MUTED),
        };
        row()
            .py(dp(7.))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .child(text(driver.metric.label(), size, TEXT).flex_1().min_w_0())
            .child(
                text(value, size, TEXT)
                    .w(dp(value_width))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                text(baseline, size, MUTED)
                    .w(dp(value_width))
                    .flex_none()
                    .text_right(),
            )
            .child(
                text(ratio, size, ratio_color)
                    .w(dp(ratio_width))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD),
            )
    });
    panel()
        .p(dp(if compact { 12. } else { 16. }))
        .gap(dp(9.))
        .child(
            row()
                .justify_between()
                .gap(dp(12.))
                .child(
                    row()
                        .gap(dp(10.))
                        .child(heading(format!("Performance {:.0}", scored.score), 20.))
                        .child(label("SCORE")),
                )
                .child(
                    text(
                        format!("{}  ·  {} hero games", key.label(), grouped(baseline.matches)),
                        12.,
                        MUTED,
                    )
                    .text_right(),
                ),
        )
        .child(body(
            "50 is the hero average and 100 is double the average. Each reported stat has equal weight; deaths count through KDA.",
            12.,
            TEXT_SECONDARY,
        ))
        .child(header)
        .children(rows)
        .child(body(
            format!(
                "{} of 5 stats used. Missing stats are ignored, not counted as zero; ratios are capped at 2× for scoring.",
                scored.used
            ),
            12.,
            MUTED,
        ))
}

pub(super) fn comparison(
    games: &[Game],
    baselines: &BaselineMap,
    rank: Option<Rank>,
    game: &Game,
    compact: bool,
) -> Div {
    let prior = previous(games, game);
    let noun = if prior.len() == 1 { "game" } else { "games" };
    let scope = format!(
        "{}  ·  {}  ·  {} earlier scored {noun}",
        hero_name(game.me.hero),
        game.game_mode().label(),
        prior.len()
    );
    let view = column()
        .w_full()
        .flex_none()
        .gap(dp(10.))
        .child(title("Personal comparison", scope, compact))
        .child(performance_panel(baselines, rank, game, compact).mt(dp(4.)));
    if prior.is_empty() {
        return view.child(body(
            "No earlier scored games loaded for this hero and mode.",
            13.,
            MUTED,
        ));
    }
    let metrics = [
        (Metric::Kills, "Kills"),
        (Metric::Deaths, "Deaths"),
        (Metric::Assists, "Assists"),
        (Metric::SoulsPerMinute, "Souls/min"),
        (Metric::LastHitsPerMinute, "Last hits/min"),
        (Metric::DamagePerMinute, "Damage/min"),
        (Metric::HealingPerMinute, "Healing/min"),
    ];
    let averages = metrics.map(|(metric, _)| metric.average(&prior));
    let sparse = averages.iter().any(|&(_, count)| count != prior.len());
    let size = if compact { 13. } else { 14. };
    let labels = column()
        .gap(dp(6.))
        .w(dp(80.))
        .flex_none()
        .child(div().h(line_height_for(12.)))
        .child(text("This game", size, TEXT))
        .child(text("Earlier avg", size, MUTED))
        .child(text("Difference", size, TEXT_SECONDARY))
        .when(sparse, |c| c.child(label("Games used")));
    let columns = metrics
        .into_iter()
        .zip(averages)
        .map(|((metric, name), (average, count))| {
            let current = metric.value(game);
            let value = match metric {
                Metric::Kills | Metric::Deaths | Metric::Assists => current.map(whole),
                _ => current.map(decimal),
            };
            let mean = average.map_or_else(|| "—".into(), decimal);
            column()
                .flex_1()
                .min_w_0()
                .items_end()
                .gap(dp(6.))
                .child(label(name))
                .child(
                    text(value.unwrap_or_else(|| "—".into()), size, TEXT)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(text(mean, size, MUTED))
                .child(difference(metric, current, average, size))
                .when(sparse, |c| c.child(label(count.to_string())))
        });
    view.child(
        panel()
            .p(dp(if compact { 12. } else { 16. }))
            .child(row().child(labels).children(columns)),
    )
}
