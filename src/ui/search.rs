use super::*;

const QUERY_LIMIT: usize = 64;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Focus {
    #[default]
    None,
    Query,
    Heroes,
}

impl Tracker {
    pub(super) fn search_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let modified = key.modifiers.control || key.modifiers.platform;
        let filters = &mut self.filters;
        let editing = filters.focus == Focus::Query;
        let focus = match key.key.as_str() {
            "f" if modified => Some(Focus::Query),
            "escape" if filters.focus == Focus::Heroes => Some(Focus::None),
            "enter" if editing => Some(Focus::None),
            _ => None,
        };
        if let Some(focus) = focus {
            filters.focus = focus;
            cx.notify();
            return;
        }
        match key.key.as_str() {
            "escape" if editing || !filters.query.is_empty() => {
                filters.focus = Focus::None;
                filters.query.clear();
            }
            _ if !editing => return,
            "v" if modified => {
                let Some(value) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                    return;
                };
                filters.query = value
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(QUERY_LIMIT)
                    .collect();
            }
            "a" if modified => filters.query.clear(),
            "backspace" => {
                filters.query.pop();
            }
            _ if modified || key.modifiers.alt => return,
            _ => {
                let value = key.key_char.as_deref().unwrap_or(&key.key);
                let value = if value == "space" { " " } else { value };
                if value.chars().count() != 1
                    || value.contains(char::is_control)
                    || filters.query.chars().count() >= QUERY_LIMIT
                {
                    return;
                }
                filters.query.push_str(value);
            }
        }
        self.filters_changed(cx);
    }

    pub(super) fn search_controls(&self, games: &[Game], cx: &Context<Self>) -> Div {
        let editing = self.filters.focus == Focus::Query;
        let open = self.filters.focus == Focus::Heroes;
        let hero = self.filters.hero;
        let query = &self.filters.query;
        let field = row()
            .id("history-search")
            .flex_1()
            .min_w_0()
            .h(px(30.))
            .px(px(8.))
            .gap(px(5.))
            .rounded(px(RADIUS_SM))
            .cursor_text()
            .bg(rgb(BG))
            .border_1()
            .border_color(rgb(if editing { GOLD_BORDER } else { BORDER_STRONG }))
            .on_click(cx.listener(|v, _, _, cx| {
                v.filters.focus = Focus::Query;
                cx.notify();
            }))
            .when(editing, |field| {
                field.on_mouse_down_out(cx.listener(|v, _, _, cx| {
                    v.filters.focus = Focus::None;
                    cx.notify();
                }))
            })
            .when(query.is_empty(), |field| {
                field
                    .when(editing, |field| {
                        field.child(div().w(px(1.)).h(px(15.)).bg(rgb(GOLD)))
                    })
                    .child(ellipsis("ID or hero", 13., MUTED).flex_1())
                    .child(text("Ctrl+F", 12., MUTED))
            })
            .when(!query.is_empty(), |field| {
                field
                    .child(ellipsis(query.clone(), 13., TEXT).flex_1())
                    .child(
                        row()
                            .id("clear-search")
                            .cursor_pointer()
                            .h_full()
                            .px(px(3.))
                            .child(text("×", 16., MUTED))
                            .on_click(cx.listener(|v, _, _, cx| {
                                cx.stop_propagation();
                                v.filters.query.clear();
                                v.filters_changed(cx);
                            })),
                    )
            });
        let picker = button("hero-filter", ButtonKind::Secondary)
            .h(px(30.))
            .px(px(8.))
            .w(px(112.))
            .when(hero.is_some() || open, |b| {
                b.bg(rgb(GOLD_SURFACE)).border_color(rgb(GOLD_BORDER))
            })
            .child(
                ellipsis(
                    hero.map(hero_name).unwrap_or_else(|| "All heroes".into()),
                    13.,
                    TEXT,
                )
                .flex_1(),
            )
            .child(icon("chevron.svg", 12., MUTED))
            .on_click(cx.listener(move |v, _, _, cx| {
                v.filters.focus = if open { Focus::None } else { Focus::Heroes };
                cx.notify();
            }));
        row()
            .relative()
            .gap(px(6.))
            .child(field)
            .child(picker)
            .when(open, |controls| {
                controls.child(deferred(self.hero_menu(games, cx)))
            })
    }

    fn hero_menu(&self, games: &[Game], cx: &Context<Self>) -> Stateful<Div> {
        let mut heroes: Vec<_> = games.iter().map(|game| game.me.hero).collect();
        heroes.sort_unstable();
        heroes.dedup();
        heroes.sort_by_cached_key(|&id| hero_name(id));
        column()
            .id("hero-options")
            .absolute()
            .top(px(34.))
            .right_0()
            .w(px(172.))
            .max_h(px(240.))
            .p(px(4.))
            .rounded(px(RADIUS_SM))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .shadow_lg()
            .occlude()
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.filters.focus = Focus::None;
                cx.notify();
            }))
            .children(
                std::iter::once(None)
                    .chain(heroes.into_iter().map(Some))
                    .map(|hero| {
                        let name = hero.map(hero_name).unwrap_or_else(|| "All heroes".into());
                        row()
                            .id(("hero-option", hero.map_or(0, |id| u64::from(id) + 1)))
                            .h(px(30.))
                            .flex_none()
                            .px(px(7.))
                            .gap(px(7.))
                            .cursor_pointer()
                            .rounded(px(RADIUS_XS))
                            .when(hero == self.filters.hero, |r| r.bg(rgb(GOLD_SURFACE)))
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .when_some(hero, |r, id| {
                                r.child(
                                    portrait(id, true)
                                        .size(px(22.))
                                        .object_fit(ObjectFit::Contain),
                                )
                            })
                            .child(ellipsis(name, 13., TEXT))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.filters.focus = Focus::None;
                                v.filters.hero = hero;
                                v.filters_changed(cx);
                            }))
                    }),
            )
    }
}
