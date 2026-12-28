use super::*;

pub(super) fn value_label(metric: Metric, value: Option<f64>) -> String {
    value.map_or_else(
        || "—".into(),
        |value| match metric {
            Metric::Kills | Metric::Deaths | Metric::Assists => whole(value),
            _ => decimal(value),
        },
    )
}

pub(super) fn plot(
    metric: Metric,
    name: &'static str,
    prior: &[&Game],
    selected: &Game,
    average: Option<f64>,
) -> Div {
    let games = prior.iter().rev().copied().chain([selected]);
    let values: Vec<_> = games.clone().map(|game| metric.value(game)).collect();
    let mut plot = div().relative().flex_1().min_w_0().h(dp(26.));
    let Some((min, max)) = values
        .iter()
        .flatten()
        .map(|&v| (v, v))
        .reduce(|(lo, hi), (v, _)| (lo.min(v), hi.max(v)))
    else {
        return plot.child(label("—"));
    };
    let y = |value| {
        if min == max {
            0.5
        } else {
            0.84 - 0.68 * ((value - min) / (max - min)) as f32
        }
    };
    let step = 1. / values.len() as f32;
    if let Some(avg) = average {
        plot = plot.child(
            div()
                .absolute()
                .top(relative(y(avg)))
                .w_full()
                .h(dp(1.))
                .bg(rgb(BORDER_STRONG)),
        );
    }
    let heights: Vec<_> = values.iter().map(|value| value.map(y)).collect();
    let line = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mut path = PathBuilder::stroke(dp(1.5).to_pixels(window.rem_size()));
            let mut connected = false;
            for (index, height) in heights.iter().enumerate() {
                let Some(height) = height else {
                    connected = false;
                    continue;
                };
                let target = point(
                    bounds.origin.x + bounds.size.width * ((index as f32 + 0.5) * step),
                    bounds.origin.y + bounds.size.height * *height,
                );
                if connected {
                    path.line_to(target);
                } else {
                    path.move_to(target);
                }
                connected = true;
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(TEXT_SECONDARY));
            }
        },
    )
    .absolute()
    .size_full();
    let points = games.zip(values).enumerate().map(|(index, (game, value))| {
        let current = game.id == selected.id;
        let diameter = if current { 7. } else { 4. };
        div()
            .id((name, game.id))
            .absolute()
            .left(relative(index as f32 * step))
            .w(relative(step))
            .h_full()
            .hover(|style| style.bg(rgba(0xffffff18)))
            .when_some(value, |cell, value| {
                cell.child(
                    div()
                        .absolute()
                        .left(relative(0.5))
                        .top(relative(y(value)))
                        .ml(dp(-diameter / 2.))
                        .mt(dp(-diameter / 2.))
                        .size(dp(diameter))
                        .rounded_full()
                        .bg(rgb(if current { GOLD } else { TEXT_SECONDARY })),
                )
            })
            .tooltip(build::tip(vec![
                (
                    format!("{}  ·  #{}", game.outcome(), game.id).into(),
                    game.tint(),
                ),
                (
                    format!("{}  ·  {}", name, value_label(metric, value)).into(),
                    TEXT,
                ),
            ]))
    });
    plot.child(line).children(points)
}
