use super::*;
use crate::model::{ItemKind, Player, Upgrade, upgrade};

const CATEGORIES: [(ItemKind, &str, u32); 3] = [
    (ItemKind::Weapon, "Weapon", 0xf3ae58),
    (ItemKind::Spirit, "Spirit", 0xc597ef),
    (ItemKind::Vitality, "Vitality", 0x97d876),
];

struct BuildTip {
    lines: Vec<(String, u32)>,
}

impl Render for BuildTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        column()
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .rounded(dp(RADIUS_SM))
            .px(dp(10.))
            .py(dp(6.))
            .shadow_md()
            .children(
                self.lines
                    .iter()
                    .map(|(s, color)| text(s.clone(), 14., *color)),
            )
    }
}

pub(super) fn values(items: &[u32]) -> [u32; 3] {
    CATEGORIES.map(|(kind, _, _)| {
        items
            .iter()
            .filter_map(|&id| upgrade(id))
            .filter(|item| item.kind == kind)
            .map(|item| item.cost)
            .sum()
    })
}

pub(super) fn bars(player: &Player, peak: u32) -> Div {
    let area = row().w(dp(26.)).flex_none().justify_center();
    let Some(ids) = &player.items else {
        return area;
    };
    let totals = values(ids);
    let data = CATEGORIES.into_iter().zip(totals);
    area.child(
        row()
            .id("investment")
            .gap(dp(2.))
            .children(data.clone().map(|((_, _, color), value)| {
                column()
                    .justify_end()
                    .w(dp(5.))
                    .h(dp(24.))
                    .rounded(dp(1.5))
                    .bg(rgb(BG))
                    .child(
                        div()
                            .w_full()
                            .rounded(dp(1.5))
                            .h(dp(24. * value as f32 / peak as f32))
                            .bg(rgb(color)),
                    )
            }))
            .tooltip(move |_, cx| {
                cx.new(|_| BuildTip {
                    lines: data
                        .clone()
                        .map(|((_, name, color), value)| (format!("{name} · {value} souls"), color))
                        .collect(),
                })
                .into()
            }),
    )
}

fn item_tip(item: &Upgrade) -> BuildTip {
    let (_, category, color) = CATEGORIES
        .iter()
        .find(|(kind, _, _)| *kind == item.kind)
        .unwrap();
    BuildTip {
        lines: vec![
            (item.name.into(), TEXT),
            (format!("{category} · {} souls", item.cost), *color),
        ],
    }
}

pub(super) fn items(player: &Player, width: f32, height: f32, slots: usize) -> Div {
    let area = column()
        .w(dp(width))
        .flex_none()
        .justify_center()
        .gap(dp(2.));
    let Some(ids) = &player.items else {
        return area.child(text("—", 14., MUTED));
    };
    let rows = if slots as f32 * 18. > width { 2 } else { 1 };
    let columns = slots.div_ceil(rows);
    let size = ((width + 2.) / columns as f32 - 2.)
        .min((height - 2.) / rows as f32 - 2.)
        .min(29.)
        .floor();
    area.children(ids.chunks(columns).enumerate().map(|(line, chunk)| {
        row()
            .gap(dp(2.))
            .children(chunk.iter().enumerate().filter_map(move |(index, &id)| {
                let item = upgrade(id)?;
                let slot = line * columns + index;
                Some(
                    div()
                        .id(("item", slot))
                        .size(dp(size))
                        .flex_none()
                        .rounded(dp(2.))
                        .overflow_hidden()
                        .child(artwork(format!("items/{id}.webp")).size_full())
                        .hover(|s| s.opacity(0.8))
                        .tooltip(move |_, cx| cx.new(|_| item_tip(item)).into()),
                )
            }))
    }))
}

#[cfg(test)]
mod tests {
    use super::values;

    #[test]
    fn bars_total_equipped_cost_in_weapon_spirit_vitality_order() {
        assert_eq!(
            values(&[1009965641, 3633614685, 1998374645, 7409189]),
            [800, 2400, 800]
        );
        assert_eq!(values(&[3633614685]), [0, 0, 800]);
        assert_eq!(values(&[1009965641]), [800, 0, 0]);
    }
}
