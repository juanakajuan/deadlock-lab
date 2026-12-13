mod stats;
#[cfg(test)]
mod tests;

use super::*;
use stats::{HeroStats, Metric, heroes, highlights, previous, scored};
use std::cmp::Ordering;

fn panel() -> Div {
    column()
        .min_w_0()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(PANEL))
        .overflow_hidden()
}

fn title(name: &'static str, context: String, compact: bool) -> Div {
    row()
        .gap(px(12.))
        .justify_between()
        .child(heading(name, if compact { 20. } else { 22. }).flex_none())
        .child(ellipsis(context, 13., MUTED))
}

fn whole(value: f64) -> String {
    let mut number = format!("{value:.0}");
    for pos in (1..number.len()).rev().skip(2).step_by(3) {
        number.insert(pos, ',');
    }
    number
}

fn record_card(
    games: &[&Game],
    metric: Metric,
    icon_name: &'static str,
    name: &'static str,
    compact: bool,
) -> Div {
    let record = metric.record(games);
    let reported = games
        .iter()
        .filter(|game| metric.value(game).is_some())
        .count();
    let size = if compact { 21. } else { 25. };
    panel()
        .flex_1()
        .p(px(if compact { 11. } else { 15. }))
        .gap(px(5.))
        .child(
            row()
                .gap(px(6.))
                .child(icon(icon_name, 14., GOLD))
                .child(label(name))
                .when(reported < games.len(), |r| {
                    r.child(div().flex_1()).child(text(
                        format!("{reported}/{}", games.len()),
                        12.,
                        MUTED,
                    ))
                }),
        )
        .child(
            ellipsis(
                record.map_or_else(|| "—".into(), |(value, _)| whole(value)),
                size,
                TEXT,
            )
            .font_weight(FontWeight::SEMIBOLD),
        )
        .when_some(record, |card, (_, game)| {
            card.child(
                row()
                    .gap(px(6.))
                    .child(
                        portrait(game.me.hero, true)
                            .size(px(24.))
                            .rounded(px(RADIUS_XS)),
                    )
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(ellipsis(hero_name(game.me.hero), 13., TEXT_SECONDARY))
                            .child(ellipsis(format!("#{}", game.id), 12., MUTED)),
                    ),
            )
        })
        .when(record.is_none(), |card| {
            card.child(text("No data", 13., MUTED))
        })
}

fn hero_line(cells: [Div; 7], compact: bool) -> Div {
    let widths = [0.27, 0.075, 0.085, 0.195, 0.115, 0.115, 0.145];
    row()
        .w_full()
        .px(px(if compact { 10. } else { 14. }))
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

fn hero_row(hero: &HeroStats, highlight: Option<&'static str>, compact: bool) -> Div {
    let n = hero.games.len();
    let rate = hero.win_rate();
    let color = if rate >= 50. { WIN } else { LOSS };
    let size = if compact { 13. } else { 14. };
    let kda = [Metric::Kills, Metric::Deaths, Metric::Assists]
        .map(|metric| format!("{:.1}", metric.average(&hero.games).0.unwrap()))
        .join(" / ");
    let souls = Metric::SoulsPerMinute.average(&hero.games).0;
    let name = row()
        .flex_1()
        .min_w_0()
        .gap(px(7.))
        .child(
            portrait(hero.hero, true)
                .size(px(if compact { 30. } else { 34. }))
                .rounded(px(RADIUS_XS)),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(ellipsis(hero_name(hero.hero), size, TEXT).font_weight(FontWeight::SEMIBOLD))
                .child(
                    row()
                        .gap(px(6.))
                        .child(text(
                            format!("{}W {}L", hero.wins, n - hero.wins),
                            12.,
                            MUTED,
                        ))
                        .when_some(highlight, |r, title| {
                            r.child(text(title, 12., GOLD).font_weight(FontWeight::SEMIBOLD))
                        }),
                ),
        );
    let form = row().gap(px(2.)).children(hero.recent().map(|win| {
        let (letter, fg, bg) = if win {
            ("W", WIN, WIN_BG)
        } else {
            ("L", LOSS, LOSS_BG)
        };
        text(letter, 10., fg)
            .font_weight(FontWeight::SEMIBOLD)
            .w(px(if compact { 13. } else { 14. }))
            .text_center()
            .bg(rgb(bg))
            .rounded(px(3.))
    }));
    hero_line(
        [
            name,
            text(n.to_string(), size, TEXT_STAT),
            text(format!("{rate:.0}%"), size, color).font_weight(FontWeight::SEMIBOLD),
            ellipsis(kda, size, TEXT_STAT),
            ellipsis(souls.map_or_else(|| "—".into(), whole), size, SOULS),
            text(hero.award_rate(), size, GOLD),
            form,
        ],
        compact,
    )
    .py(px(8.))
    .border_t_1()
    .border_color(rgb(BORDER_SUBTLE))
}

pub(super) fn dashboard(games: &[Game], mode: Option<GameMode>, compact: bool) -> Div {
    let games: Vec<_> = scored(games, mode).collect();
    let scope = mode.map_or_else(|| "All modes".into(), mode_label);
    let noun = if games.len() == 1 { "game" } else { "games" };
    let view = column().w_full().flex_none().gap(px(12.)).child(title(
        "Personal records",
        format!("{scope}  ·  {} scored {noun} loaded", games.len()),
        compact,
    ));
    if games.is_empty() {
        return view.child(panel().p(px(18.)).child(body(
            "No scored games loaded. Records and hero statistics appear after a win or loss.",
            14.,
            MUTED,
        )));
    }
    let records = [
        (Metric::Kills, "kill.svg", "Kills"),
        (Metric::Damage, "playerdmg.svg", "Damage"),
        (Metric::Healing, "heart.svg", "Healing"),
        (Metric::SoulsPerMinute, "souls.svg", "Souls/min"),
    ];
    let heroes = heroes(&games);
    let ranks = highlights(&heroes);
    let cards =
        records.map(|(metric, icon, name)| record_card(&games, metric, icon, name, compact));
    let header = [
        "Hero",
        "Games",
        "Win %",
        "Avg K / D / A",
        "Souls/min",
        "MVP/Key",
        "Last 5",
    ];
    let rows = heroes
        .iter()
        .map(|hero| hero_row(hero, ranks.get(&hero.hero).copied(), compact));
    let ranking = if ranks.is_empty() {
        "Best and worst need different win rates with 5+ games each"
    } else {
        "Best and worst by win rate  ·  5+ games per hero"
    };
    let note = "Latest game on the right. MVP/Key counts either award. ≥ marks a minimum when award data is incomplete.";
    view.child(div().flex().gap(px(9.)).children(cards))
        .child(title("Hero statistics", ranking.into(), compact).mt(px(6.)))
        .child(
            panel()
                .child(
                    hero_line(header.map(label), compact)
                        .py(px(9.))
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

pub(super) fn comparison(games: &[Game], game: &Game, compact: bool) -> Div {
    let prior = previous(games, game);
    let noun = if prior.len() == 1 { "game" } else { "games" };
    let scope = format!(
        "{}  ·  {}  ·  {} earlier scored {noun}",
        hero_name(game.me.hero),
        game.game_mode().label(),
        prior.len()
    );
    let view = column().w_full().flex_none().gap(px(10.)).child(title(
        "Personal comparison",
        scope,
        compact,
    ));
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
        .gap(px(6.))
        .w(px(80.))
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
                _ => current.map(|v| format!("{v:.1}")),
            };
            let mean = average.map_or_else(|| "—".into(), |v| format!("{v:.1}"));
            column()
                .flex_1()
                .min_w_0()
                .items_end()
                .gap(px(6.))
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
            .p(px(if compact { 12. } else { 16. }))
            .child(row().child(labels).children(columns)),
    )
}
