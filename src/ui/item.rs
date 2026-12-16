use super::*;
use crate::{
    model::{ItemKind, upgrade},
    shop::{Catalog, Effect},
};
use std::rc::Rc;

pub(super) const GAP: f32 = 10.;

pub(super) fn grid_columns(space: f32) -> usize {
    ((space + GAP) / (92. + GAP)).floor().max(1.) as usize
}

pub(super) fn card_width(space: f32) -> f32 {
    let columns = grid_columns(space) as f32;
    ((space + GAP) / columns - GAP).floor().min(108.)
}

struct Palette {
    corner: u32,
    plates: [u32; 4],
    ink: u32,
    header: u32,
    surface: u32,
}

fn palette(kind: ItemKind) -> Palette {
    match kind {
        ItemKind::Weapon => Palette {
            corner: 0xf59b10,
            plates: [0xebcf94, 0xcaa46c, 0xb98754, 0x473c36],
            ink: 0xefcca4,
            header: 0xa65519,
            surface: 0x402d21,
        },
        ItemKind::Vitality => Palette {
            corner: 0x8ac31b,
            plates: [0xd2dc9c, 0xa7b27e, 0x8a9a61, 0x404133],
            ink: 0xc8edce,
            header: 0x647d1b,
            surface: 0x343c1e,
        },
        ItemKind::Spirit => Palette {
            corner: 0xd391ff,
            plates: [0xdec3e6, 0xb49fc5, 0xa291c1, 0x433a45],
            ink: 0xebd0ee,
            header: 0x794999,
            surface: 0x392c43,
        },
    }
}

fn shade(color: u32) -> Background {
    let base = rgb(color);
    linear_gradient(
        115.,
        linear_color_stop(base.blend(rgba(0xffffff15)), 0.),
        linear_color_stop(base.blend(rgba(0x00000012)), 1.),
    )
}

fn tier_corner(tier: u8, color: u32) -> Div {
    let label = match tier {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        _ => return div(),
    };
    div()
        .absolute()
        .top_0()
        .right_0()
        .size(dp(35.))
        .rounded_tr(dp(RADIUS_MD))
        .bg(linear_gradient(
            45.,
            linear_color_stop(rgba(color << 8), 0.49),
            linear_color_stop(rgb(color), 0.51),
        ))
        .pr(dp(4.))
        .text_right()
        .child(text(label, 12., BG).font_weight(FontWeight::SEMIBOLD))
}

pub(super) fn card(catalog: &Rc<Catalog>, id: u32, width: f32) -> Stateful<Div> {
    let old = upgrade(id);
    let item = catalog.items.get(&id);
    let active = item.is_some_and(|i| i.effects.iter().any(|e| e.title == "Active"));
    let (mut title, plate, ink, corner) = if let Some(item) = item {
        let colors = palette(item.kind);
        let plate = match item.tier {
            1..=4 => colors.plates[usize::from(item.tier - 1)],
            _ => colors.plates[0],
        };
        let ink = if item.tier == 4 { colors.ink } else { BG };
        (
            item.name.clone(),
            plate,
            ink,
            tier_corner(item.tier, colors.corner),
        )
    } else {
        let name = old.map_or_else(|| format!("#{id}"), |old| old.name.into());
        (name, SURFACE_CONTROL, LOSS, div())
    };
    if let Some(space) = title.rfind(' ') {
        title.replace_range(space..space + 1, "\n");
    }
    let font = match title.lines().map(str::len).max().unwrap_or(0) {
        0..=8 => 16.,
        9..=10 => 15.,
        11 => 14.,
        _ => 13.,
    } + if width >= 102. { 1. } else { 0. };
    column()
        .id(("card", id))
        .w(dp(width))
        .flex_none()
        .rounded(dp(10.))
        .border_2()
        .border_color(rgb(plate))
        .bg(shade(plate))
        .hover(|s| s.border_color(rgb(BRAND)))
        .child(
            row()
                .relative()
                .size(dp(width - 4.))
                .justify_center()
                .map(|image| {
                    if old.is_some() {
                        image.child(
                            artwork(item_asset(id))
                                .size_full()
                                .rounded_t(dp(RADIUS_MD))
                                .when(active, |img| img.rounded_full()),
                        )
                    } else {
                        image.child(heading("?", 28.))
                    }
                })
                .child(corner),
        )
        .child(
            column()
                .h(dp(48.))
                .justify_center()
                .text_center()
                .rounded_b(dp(RADIUS_MD))
                .bg(pattern_slash(rgba(0x2317050c).into(), 1., 2.))
                .child(
                    body(title, font, ink)
                        .line_height(dp(18.))
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        )
        .tooltip(tooltip(catalog, id))
}

pub(super) fn price(cost: u32, size: f32, color: u32) -> Div {
    row()
        .gap(dp(3.))
        .child(icon("souls.svg", size, color))
        .child(text(number(Some(cost)), size, color).font_weight(FontWeight::SEMIBOLD))
}

struct ItemTip {
    id: u32,
    catalog: Rc<Catalog>,
}

impl Render for ItemTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let item = self.catalog.items.get(&self.id);
        let (name, kind, cost) = if let Some(item) = item {
            (item.name.as_str(), item.kind, item.cost)
        } else if let Some(old) = upgrade(self.id) {
            (old.name, old.kind, old.cost)
        } else {
            return body("Unavailable in this shop", 14., LOSS)
                .p(dp(12.))
                .bg(rgb(CHROME));
        };
        let colors = palette(kind);
        let (_, label, _) = build::CATEGORIES
            .into_iter()
            .find(|(k, _, _)| *k == kind)
            .unwrap();
        let panel = column()
            .w(dp(400.))
            .rounded(dp(RADIUS_MD))
            .shadow_lg()
            .font_family("Radiance")
            .bg(shade(colors.surface))
            .child(
                column()
                    .rounded_t(dp(RADIUS_MD))
                    .bg(shade(colors.header))
                    .px(dp(16.))
                    .py(dp(12.))
                    .child(text(name.to_owned(), 24., 0xfff2d7).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        row()
                            .justify_between()
                            .child(price(cost, 18., 0x9fffde))
                            .child(text(label, 14., 0xfff2d7).font_weight(FontWeight::SEMIBOLD)),
                    ),
            );
        let Some(item) = item else { return panel };
        let parts = item
            .components
            .iter()
            .filter_map(|id| self.catalog.items.get(id))
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        panel
            .children(item.effects.iter().map(effect_section))
            .when(!parts.is_empty(), |c| {
                c.child(
                    body(format!("Builds from {}", parts.join(" + ")), 14., SOULS)
                        .px(dp(14.))
                        .pb(dp(10.)),
                )
            })
    }
}

fn effect_section(effect: &Effect) -> Div {
    let innate = effect.title == "Stats";
    column()
        .when(!innate, |c| {
            c.child(
                text(effect.title.clone(), 16., TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .bg(rgba(0x0000004d))
                    .px(dp(14.))
                    .py(dp(3.)),
            )
        })
        .child(
            column()
                .px(dp(14.))
                .py(dp(10.))
                .gap(dp(8.))
                .when(innate, |c| c.bg(rgba(0xffffff0e)))
                .when(!effect.description.is_empty(), |c| {
                    c.child(body(effect.description.clone(), 15., TEXT).line_height(dp(21.)))
                })
                .when(!effect.stats.is_empty(), |c| {
                    c.child(effect_stats(effect, innate))
                }),
        )
}

fn stat_parts(stat: &str) -> (&str, &str) {
    if let Some(pos) = stat.find(" m/s ") {
        return (&stat[..pos + 4], &stat[pos + 5..]);
    }
    stat.split_once(' ').unwrap_or((stat, ""))
}

fn effect_stats(effect: &Effect, innate: bool) -> Div {
    let spotlight = !innate && effect.featured_count == 1 && effect.stats.len() > 1;
    let layout = if innate || spotlight {
        column().justify_center().gap(dp(3.))
    } else {
        row().flex_wrap().gap(dp(5.))
    };
    let stats = effect.stats.iter().enumerate().skip(usize::from(spotlight));
    let list = layout.children(stats.map(|(i, stat)| {
        let (value, _) = stat_parts(stat);
        let emphasis = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            color: Some(rgb(0xfff5dc).into()),
            ..Default::default()
        };
        let accent = !innate && i < effect.featured_count;
        div()
            .max_w_full()
            .text_size(dp(15.))
            .line_height(dp(20.))
            .text_color(rgb(if accent { 0x91f6d9 } else { TEXT_STAT }))
            .when(!innate && !spotlight, |s| {
                s.bg(rgba(0x00000038))
                    .rounded(dp(RADIUS_XS))
                    .px(dp(7.))
                    .py(dp(3.))
            })
            .child(StyledText::new(stat.clone()).with_highlights([(0..value.len(), emphasis)]))
    }));
    if !spotlight {
        return list;
    }
    let (value, name) = stat_parts(&effect.stats[0]);
    div()
        .flex()
        .gap(dp(6.))
        .child(
            column()
                .w(dp(146.))
                .p(dp(7.))
                .justify_center()
                .text_center()
                .bg(rgba(0x00000038))
                .rounded(dp(RADIUS_SM))
                .child(text(value.to_owned(), 18., TEXT).font_weight(FontWeight::SEMIBOLD))
                .child(body(name.to_owned(), 14., 0x69f6ce).font_weight(FontWeight::SEMIBOLD)),
        )
        .child(
            list.flex_1()
                .min_w_0()
                .p(dp(8.))
                .bg(rgba(0x00000038))
                .rounded(dp(RADIUS_SM)),
        )
}

pub(super) fn tooltip(
    catalog: &Rc<Catalog>,
    id: u32,
) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> {
    let catalog = catalog.clone();
    move |_, cx| {
        cx.new(|_| ItemTip {
            id,
            catalog: catalog.clone(),
        })
        .into()
    }
}
