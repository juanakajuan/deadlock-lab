use super::*;

impl Tracker {
    pub(super) fn item_store(&self, width: f32, cx: &Context<Self>) -> Div {
        let b = &self.builder;
        let card_width = item::card_width(width - 2. * (1. + 14.));
        let query = b.query.trim().to_lowercase();
        let mut items: Vec<_> = b
            .catalog
            .items
            .iter()
            .filter(|(_, item)| {
                b.kind.is_none_or(|kind| kind == item.kind)
                    && (query.is_empty() || item.name.to_lowercase().contains(&query))
            })
            .collect();
        items.sort_unstable_by_key(|(_, item)| (item.cost, &item.name));
        let (status, color) = match b.source {
            Source::Loading => ("Updating items…", MUTED),
            Source::Offline if b.catalog.items.is_empty() => ("Shop unavailable", LOSS),
            Source::Offline => ("Offline · local stats", GOLD),
            Source::Local => ("Local stats", MUTED),
            Source::Updated(_) => ("Deadlock API · updated", WIN),
        };
        let filters = std::iter::once((None, "All", TEXT))
            .chain(build::CATEGORIES.map(|(kind, name, color)| (Some(kind), name, color)));
        let controls = column()
            .flex_none()
            .gap(dp(12.))
            .p(dp(14.))
            .child(
                row()
                    .gap(dp(8.))
                    .child(heading("Item shop", 20.))
                    .child(text(items.len().to_string(), 14., MUTED))
                    .child(div().flex_1())
                    .child(text(status, 13., color))
                    .child(
                        button("refresh-shop", ButtonKind::Secondary)
                            .h(dp(28.))
                            .px(dp(9.))
                            .child(icon("refresh.svg", 13., TEXT))
                            .child(text("Refresh items", 13., TEXT))
                            .on_click(cx.listener(|v, _, _, cx| v.refresh_items(cx))),
                    ),
            )
            .child(
                row()
                    .gap(dp(10.))
                    .child(self.build_input(Focus::Search, cx))
                    .child(
                        history::segments().children(filters.map(|(kind, name, color)| {
                            history::segment(name, b.kind == kind)
                                .px(dp(9.))
                                .when(kind.is_some(), |s| {
                                    s.gap(dp(5.))
                                        .child(div().size(dp(6.)).bg(rgb(color)).rounded_full())
                                })
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    v.builder.kind = kind;
                                    v.builder.shop_scroll.set_offset(Point::default());
                                    cx.notify();
                                }))
                        })),
                    ),
            );
        let grid = column()
            .id("shop-grid")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&b.shop_scroll)
            .px(dp(14.))
            .pb(dp(14.))
            .when(items.is_empty(), |grid| {
                let message = if !b.catalog.items.is_empty() {
                    "No matches. Clear your search or choose All."
                } else if matches!(b.source, Source::Loading) {
                    "Loading the shop…"
                } else {
                    "No local items yet. Connect to the internet and choose Refresh items."
                };
                grid.child(body(message, 15., MUTED).p(dp(10.)))
            })
            .child(row().flex_none().flex_wrap().gap(dp(item::GAP)).children(
                items.into_iter().map(|(&id, item)| {
                    let added = b.library.draft.items().any(|other| other == id);
                    column()
                        .id(("shop", id))
                        .items_center()
                        .flex_none()
                        .when(!added, |card| {
                            card.cursor_pointer()
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    let b = &mut v.builder;
                                    b.library.draft.add(b.stage, id);
                                    b.plan_scroll.scroll_to_item(b.stage);
                                    b.notice = None;
                                    cx.notify();
                                }))
                        })
                        .child(
                            item::card(&b.catalog, id, card_width)
                                .when(added, |card| card.opacity(0.78).border_color(rgb(GOLD))),
                        )
                        .child(row().h(dp(24.)).justify_center().child(if added {
                            text("In build", 13., GOLD).font_weight(FontWeight::SEMIBOLD)
                        } else {
                            item::price(item.cost, 14., SOULS)
                        }))
                }),
            ));
        panel().flex_1().min_w_0().child(controls).child(grid)
    }
}
