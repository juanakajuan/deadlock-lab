use super::*;

#[derive(Clone, Copy)]
pub(super) enum Choice {
    FilterHero(Option<u32>),
    BuildHero(u32),
    OpenBuild(usize),
}

pub(super) struct Entry {
    pub(super) choice: Choice,
    pub(super) hero: Option<u32>,
    pub(super) title: SharedString,
    pub(super) selected: bool,
    pub(super) detail: Option<(SharedString, u32)>,
}

#[derive(Default)]
pub(super) struct Menu {
    active: usize,
    scroll: ScrollHandle,
}

impl Menu {
    fn activate(&mut self, index: usize) {
        self.active = index;
        self.scroll.scroll_to_item(index);
    }
}

impl Tracker {
    fn menu_entries(&self) -> Option<Vec<Entry>> {
        match self.view {
            View::History => self.hero_filter_entries(),
            View::Builds => self.builder.menu_entries(
                self.feed
                    .as_ref()
                    .map_or(&[][..], |feed| feed.book.games.as_slice()),
            ),
            View::Saved => None,
        }
    }

    pub(super) fn menu_opened(&mut self, cx: &mut Context<Self>) {
        let selected = self
            .menu_entries()
            .and_then(|entries| entries.iter().position(|entry| entry.selected));
        self.menu.activate(selected.unwrap_or(0));
        cx.notify();
    }

    fn choose(&mut self, choice: Choice, cx: &mut Context<Self>) {
        match choice {
            Choice::FilterHero(hero) => {
                self.filters.focus = search::Focus::None;
                self.filters.hero = hero;
                self.filters_changed(cx);
            }
            Choice::BuildHero(hero) => self.builder.set_hero(hero),
            Choice::OpenBuild(index) => self.builder.open_saved(index, &self.local),
        }
        cx.notify();
    }

    pub(super) fn menu_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(entries) = self.menu_entries() else {
            return false;
        };
        let last = entries.len().saturating_sub(1);
        match key.key.as_str() {
            "up" => self.menu.activate(self.menu.active.saturating_sub(1)),
            "down" => self.menu.activate((self.menu.active + 1).min(last)),
            "home" => self.menu.activate(0),
            "end" => self.menu.activate(last),
            "enter" => {
                if let Some(entry) = entries.get(self.menu.active) {
                    self.choose(entry.choice, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn menu_panel(&self, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let entries = self.menu_entries().unwrap_or_default();
        column()
            .id("menu")
            .absolute()
            .w(dp(width))
            .max_h(dp(348.))
            .p(dp(4.))
            .font_family("Radiance")
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .rounded(dp(RADIUS_MD))
            .shadow_lg()
            .occlude()
            .overflow_y_scroll()
            .track_scroll(&self.menu.scroll)
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.filters.focus = search::Focus::None;
                v.builder.close_menu();
                cx.notify();
            }))
            .when(entries.is_empty(), |menu| {
                menu.child(body("Save a build to see it here.", 14., MUTED).p(dp(10.)))
            })
            .children(entries.into_iter().enumerate().map(|(index, entry)| {
                let active = index == self.menu.active;
                let Entry {
                    choice,
                    hero,
                    title,
                    selected,
                    detail,
                } = entry;
                row()
                    .id(("menu-entry", index))
                    .h(dp(if detail.is_some() { 46. } else { 34. }))
                    .flex_none()
                    .px(dp(7.))
                    .gap(dp(8.))
                    .cursor_pointer()
                    .rounded(dp(RADIUS_XS))
                    .border_1()
                    .border_color(if active {
                        rgb(GOLD_BORDER)
                    } else {
                        rgba(0x00000000)
                    })
                    .when(selected, |r| r.bg(rgb(GOLD_SURFACE)))
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                    .when_some(hero, |r, hero| {
                        r.child(
                            portrait(hero, true)
                                .size(dp(24.))
                                .object_fit(ObjectFit::Contain),
                        )
                    })
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(ellipsis(title, 14., TEXT))
                            .when_some(detail, |c, (detail, color)| {
                                c.child(ellipsis(detail, 12., color))
                            }),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| v.choose(choice, cx)))
            }))
    }
}
