use super::*;

impl Tracker {
    pub(in crate::ui) fn build_plan(&self, width: f32, cx: &Context<Self>) -> Div {
        let b = &self.builder;
        let card_width = item::card_width(width - 2. * (1. + 12. + 1. + 10.));
        let draft = &b.library.draft;
        let loaded = self
            .feed
            .as_ref()
            .map_or(&[][..], |feed| feed.book.games.as_slice());
        let record = draft.record(loaded);
        let record_line = if self.feed.is_some() {
            record_summary(record)
        } else {
            ("Track an account to see saved-build records.".into(), MUTED)
        };
        let record_tooltip = record_tip(record, loaded.len());
        let cost = b
            .catalog
            .core_cost(draft.stages[..STAGES.len() - 1].iter().flatten().copied());
        let heading = column()
            .p(dp(14.))
            .gap(dp(6.))
            .flex_none()
            .child(
                row()
                    .gap(dp(10.))
                    .child(heading("Buy order", 20.))
                    .child(div().flex_1())
                    .child(text(
                        cost.map_or_else(
                            || "Cost unavailable".into(),
                            |cost| format!("{} core souls", grouped(cost)),
                        ),
                        14.,
                        SOULS,
                    )),
            )
            .child(text(
                "Select a stage, then click items in the shop.",
                14.,
                MUTED,
            ))
            .child(
                row()
                    .id("build-record")
                    .gap(dp(8.))
                    .child(label("MATCH RECORD"))
                    .child(
                        ellipsis(record_line.0, 14., record_line.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .when(self.feed.is_some(), |r| r.tooltip(record_tooltip)),
            );
        let stages = column()
            .id("plan")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&b.plan_scroll)
            .px(dp(12.))
            .gap(dp(9.))
            .pb(dp(12.))
            .children(STAGES.into_iter().enumerate().map(|(stage, name)| {
                let selected = stage == b.stage;
                let items = &draft.stages[stage];
                column()
                    .flex_none()
                    .bg(rgb(BG))
                    .rounded(dp(RADIUS_MD))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(if selected { GOLD_BORDER } else { BORDER }))
                    .child(
                        control(row().id(("stage", stage)))
                            .rounded(dp(RADIUS_MD - 1.))
                            .h(dp(38.))
                            .flex_none()
                            .bg(rgb(if selected { GOLD_SURFACE } else { SURFACE }))
                            .hover(|r| {
                                r.bg(rgb(if selected {
                                    GOLD_SURFACE_HOVER
                                } else {
                                    SURFACE_HOVER
                                }))
                            })
                            .px(dp(10.))
                            .gap(dp(8.))
                            .child(
                                text(name.to_uppercase(), 15., if selected { GOLD } else { TEXT })
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(text(items.len().to_string(), 13., MUTED))
                            .child(div().flex_1())
                            .child(text(
                                if selected { "Adding here" } else { "Select" },
                                13.,
                                if selected { GOLD } else { MUTED },
                            ))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.builder.stage = stage;
                                cx.notify();
                            })),
                    )
                    .when(!items.is_empty(), |section| {
                        section.child(row().flex_wrap().p(dp(10.)).gap(dp(item::GAP)).children(
                            items.iter().enumerate().map(|(index, &id)| {
                                self.pick_card(stage, index, id, card_width, cx)
                            }),
                        ))
                    })
            }));
        let (notice, color) = b.notice.unwrap_or_else(|| {
            if b.library.unreadable {
                ("Can't read builds.json. Saving paused.", LOSS)
            } else if b.library.dirty() {
                ("Unsaved changes  ·  Ctrl+S to save", GOLD)
            } else {
                ("Hover for stats. Arrows move items between stages.", MUTED)
            }
        });
        let footer = column()
            .flex_none()
            .gap(dp(8.))
            .border_t_1()
            .border_color(rgb(BORDER))
            .p(dp(12.))
            .child(body(notice, 13., color))
            .child(
                row()
                    .gap(dp(8.))
                    .child(
                        button("save-build", ButtonKind::Secondary)
                            .flex_1()
                            .child(text("Save build", 14., TEXT))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.builder.save(&v.local);
                                cx.notify();
                            })),
                    )
                    .child(
                        button("copy-build", ButtonKind::Primary)
                            .flex_1()
                            .child(icon("copy.svg", 14., GOLD))
                            .child(text("Copy build code", 14., GOLD))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.builder.notice = Some(match v.builder.copy(cx) {
                                    Ok(()) => (
                                        "Copied! In Deadlock, open Builds and choose Paste Build.",
                                        WIN,
                                    ),
                                    Err(error) => (error, LOSS),
                                });
                                cx.notify();
                            })),
                    ),
            );
        panel()
            .size_full()
            .child(heading)
            .child(stages)
            .child(footer)
    }

    fn pick_card(
        &self,
        stage: usize,
        index: usize,
        id: u32,
        width: f32,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let b = &self.builder;
        let last = b.library.draft.stages[stage].len() - 1;
        column()
            .id(("pick", id))
            .group("pick")
            .flex_none()
            .child(item::card(&b.catalog, id, width))
            .when(!b.catalog.items.contains_key(&id), |c| {
                c.child(text("Unavailable", 12., LOSS).text_center())
            })
            .child(
                row()
                    .h(dp(26.))
                    .justify_between()
                    .opacity(0.62)
                    .group_hover("pick", |s| s.opacity(1.))
                    .children(
                        [
                            (
                                "up",
                                arrow(
                                    if index == 0 { Arrow::Up } else { Arrow::Left },
                                    15.,
                                    TEXT_SECONDARY,
                                ),
                            ),
                            (
                                "down",
                                arrow(
                                    if index == last {
                                        Arrow::Down
                                    } else {
                                        Arrow::Right
                                    },
                                    15.,
                                    TEXT_SECONDARY,
                                ),
                            ),
                            ("remove", icon("close.svg", 15., LOSS)),
                        ]
                        .map(|(action, symbol)| {
                            let disabled = match action {
                                "up" => stage == 0 && index == 0,
                                "down" => stage == STAGES.len() - 1 && index == last,
                                _ => false,
                            };
                            row()
                                .id(action)
                                .flex_1()
                                .h(dp(24.))
                                .justify_center()
                                .rounded(dp(RADIUS_XS))
                                .child(symbol)
                                .when(disabled, |r| r.opacity(0.25))
                                .when(!disabled, |r| {
                                    control(r)
                                        .hover(|s| s.bg(rgb(SURFACE_CONTROL_HOVER)))
                                        .on_click(cx.listener(move |v, _, _, cx| {
                                            let b = &mut v.builder;
                                            if action == "remove" {
                                                b.library.draft.stages[stage].remove(index);
                                            } else {
                                                b.library.draft.move_item(
                                                    stage,
                                                    index,
                                                    action == "down",
                                                );
                                            }
                                            b.notice = None;
                                            cx.notify();
                                        }))
                                })
                        }),
                    ),
            )
    }
}
