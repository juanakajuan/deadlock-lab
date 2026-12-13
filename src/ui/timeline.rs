use super::*;
use crate::model::{MatchEvent, Moment};

fn team_style(team: Team) -> (&'static str, u32) {
    match team {
        Team::Amber => ("Amber", AMBER),
        Team::Sapphire => ("Sapphire", SAPPHIRE),
    }
}

fn leader_style(amber_lead: i64) -> (&'static str, u32) {
    team_style(if amber_lead > 0 {
        Team::Amber
    } else {
        Team::Sapphire
    })
}

fn advantage(moments: &[Moment], seconds: u32, compact: bool) -> Div {
    let mut changes = 0;
    let samples: Vec<_> = moments
        .iter()
        .filter_map(|moment| {
            let MatchEvent::Souls {
                amber_lead,
                changed,
            } = moment.event
            else {
                return None;
            };
            changes += usize::from(changed);
            Some((moment.at, amber_lead))
        })
        .collect();
    let panel = column()
        .w_full()
        .flex_none()
        .p(px(if compact { 14. } else { 20. }))
        .gap(px(12.))
        .rounded(px(RADIUS_MD))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER));
    let title = heading("Souls advantage", 18.);
    let Some(&(peak_at, peak_lead)) = samples.iter().max_by_key(|(_, lead)| lead.unsigned_abs())
    else {
        return panel.child(title).child(text(
            "No team samples available for this match.",
            14.,
            MUTED,
        ));
    };
    let peak = peak_lead.unsigned_abs();
    let peak_label = if peak == 0 {
        "Tied at every sample".into()
    } else {
        let (team, _) = leader_style(peak_lead);
        format!("Largest lead · {team} +{peak} at {}", duration(peak_at))
    };
    let half = if compact { 44. } else { 54. };
    let plot = div()
        .relative()
        .h(px(half * 2.))
        .mx(px(6.))
        .child(
            div()
                .absolute()
                .top(px(half))
                .w_full()
                .h(px(1.))
                .bg(rgb(BORDER_STRONG)),
        )
        .children(samples.iter().map(|&(at, lead)| {
            let height = (half * lead.unsigned_abs() as f32 / peak.max(1) as f32).max(2.);
            let (color, top) = match lead.cmp(&0) {
                std::cmp::Ordering::Greater => (AMBER, half - height),
                std::cmp::Ordering::Less => (SAPPHIRE, half),
                std::cmp::Ordering::Equal => (MUTED, half - 1.),
            };
            div()
                .absolute()
                .left(relative(at as f32 / seconds.max(1) as f32))
                .ml(px(-5.))
                .top(px(top))
                .w(px(10.))
                .h(px(height))
                .rounded(px(2.))
                .bg(rgb(color))
        }));
    let legend = |team| {
        let (name, color) = team_style(team);
        text(name, 14., color).font_weight(FontWeight::SEMIBOLD)
    };
    panel
        .child(
            row()
                .justify_between()
                .child(title)
                .when(samples.len() > 1, |r| {
                    r.child(label(format!(
                        "{changes} observed lead change{}",
                        if changes == 1 { "" } else { "s" }
                    )))
                }),
        )
        .child(
            row()
                .gap(px(16.))
                .child(
                    column()
                        .w(px(64.))
                        .justify_between()
                        .h(px(half * 2.))
                        .child(legend(Team::Amber))
                        .child(legend(Team::Sapphire)),
                )
                .child(column().flex_1().min_w_0().child(plot)),
        )
        .child(
            row()
                .pl(px(80.))
                .justify_between()
                .child(label("0:00"))
                .child(label(peak_label))
                .child(label(duration(seconds))),
        )
}

fn event_row(moment: &Moment, compact: bool) -> Div {
    let (kind, description, color) = match &moment.event {
        MatchEvent::Souls { amber_lead: 0, .. } => ("SOULS", "Teams tied".into(), SOULS),
        MatchEvent::Souls {
            amber_lead,
            changed,
        } => {
            let (team, color) = leader_style(*amber_lead);
            (
                if *changed { "LEAD CHANGE" } else { "SOULS" },
                format!("{team} +{} souls", amber_lead.unsigned_abs()),
                color,
            )
        }
        MatchEvent::Purchase(name) => ("YOU BOUGHT", name.clone(), GOLD),
        MatchEvent::Destroyed { owner, objective } => {
            let (team, color) = team_style(*owner);
            ("DESTROYED", format!("{team} {objective}"), color)
        }
        MatchEvent::MidBoss { killed_by } => {
            let (team, color) = team_style(*killed_by);
            ("MID BOSS", format!("Defeated by {team}"), color)
        }
    };
    row()
        .w_full()
        .flex_none()
        .h(px(if compact { 34. } else { 38. }))
        .px(px(if compact { 14. } else { 20. }))
        .border_t_1()
        .border_color(rgb(BORDER_SUBTLE))
        .when(
            matches!(moment.event, MatchEvent::Souls { changed: true, .. }),
            |r| r.bg(rgb(SURFACE)),
        )
        .child(text(duration(moment.at), 14., TEXT_SECONDARY).w(px(64.)))
        .child(label(kind).text_color(rgb(color)).w(px(120.)))
        .child(ellipsis(description, 15., TEXT))
}

pub(super) fn timeline(game: &Game, compact: bool) -> Div {
    let pane = column().w_full().flex_none().gap(px(14.));
    let Some(moments) = game.timeline.as_deref().filter(|m| !m.is_empty()) else {
        return pane
            .items_center()
            .py(px(48.))
            .child(heading("Timeline unavailable", 20.))
            .child(body(
                "No event data is available for this match.",
                14.,
                MUTED,
            ));
    };
    pane.child(advantage(moments, game.duration, compact))
        .child(
            column()
                .w_full()
                .flex_none()
                .rounded(px(RADIUS_MD))
                .overflow_hidden()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(PANEL))
                .child(
                    row()
                        .px(px(if compact { 14. } else { 20. }))
                        .h(px(42.))
                        .child(heading("Match events", 17.)),
                )
                .children(moments.iter().map(|moment| event_row(moment, compact))),
        )
}
