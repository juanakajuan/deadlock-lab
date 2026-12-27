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

    pub(super) fn search_controls(&self, cx: &Context<Self>) -> Div {
        let editing = self.filters.focus == Focus::Query;
        let open = self.filters.focus == Focus::Heroes;
        let hero = self.filters.hero;
        let query = &self.filters.query;
        let field = control(row().id("history-search"))
            .flex_1()
            .min_w_0()
            .h(dp(30.))
            .px(dp(8.))
            .gap(dp(5.))
            .rounded(dp(RADIUS_SM))
            .cursor_text()
            .bg(rgb(BG))
            .border_color(rgb(if editing { GOLD } else { BORDER_FIELD }))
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
                        field.child(div().w(dp(1.)).h(dp(15.)).bg(rgb(GOLD)))
                    })
                    .child(ellipsis("ID or hero", 13., MUTED).flex_1())
                    .child(text("Ctrl+F", 12., MUTED))
            })
            .when(!query.is_empty(), |field| {
                field
                    .child(ellipsis(query.clone(), 13., TEXT).flex_1())
                    .child(
                        control(row().id("clear-search"))
                            .h_full()
                            .px(dp(3.))
                            .child(icon("close.svg", 13., MUTED))
                            .on_click(cx.listener(|v, _, _, cx| {
                                cx.stop_propagation();
                                v.filters.query.clear();
                                v.filters_changed(cx);
                            })),
                    )
            });
        let picker = button("hero-filter", ButtonKind::Secondary)
            .h(dp(30.))
            .px(dp(8.))
            .w(dp(112.))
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
                v.menu_opened(cx);
            }));
        row()
            .relative()
            .gap(dp(6.))
            .child(field)
            .child(picker)
            .when(open, |controls| {
                controls.child(deferred(self.menu_panel(190., cx).top(dp(34.)).right_0()))
            })
    }

    pub(super) fn hero_filter_entries(&self) -> Option<Vec<menu::Entry>> {
        if self.filters.focus != Focus::Heroes {
            return None;
        }
        let games = &self.feed.as_ref()?.book.games;
        let mut heroes: Vec<_> = games.iter().map(|game| game.me.hero).collect();
        heroes.sort_unstable();
        heroes.dedup();
        heroes.sort_by_cached_key(|&id| hero_name(id));
        Some(
            std::iter::once(None)
                .chain(heroes.into_iter().map(Some))
                .map(|hero| menu::Entry {
                    choice: menu::Choice::FilterHero(hero),
                    hero,
                    title: hero.map(hero_name).unwrap_or_else(|| "All heroes".into()),
                    selected: hero == self.filters.hero,
                    detail: None,
                })
                .collect(),
        )
    }
}
