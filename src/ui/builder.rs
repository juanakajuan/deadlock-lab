mod plan;
mod store;

use super::*;
use crate::{
    builds::{Library, MIN_GAMES, NAME_BYTES, Record, STAGES},
    model::ItemKind,
    shop::Catalog,
};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Open(Option<usize>),
    Delete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    None,
    Name,
    Search,
    Heroes,
    Library,
    Confirm(Change),
}

enum Source {
    Local,
    Loading,
    Updated(Instant),
    Offline,
}

pub(super) struct Builder {
    library: Library,
    pub(super) catalog: Rc<Catalog>,
    source: Source,
    stage: usize,
    focus: Focus,
    query: String,
    kind: Option<ItemKind>,
    pub(super) shop_scroll: UniformListScrollHandle,
    pub(super) plan_scroll: ScrollHandle,
    notice: Option<(&'static str, u32)>,
}

impl Builder {
    pub(super) fn new(local: &Local) -> Self {
        Self {
            library: Library::load(local),
            catalog: Rc::new(Catalog::load(local)),
            source: Source::Local,
            stage: 0,
            focus: Focus::None,
            query: String::new(),
            kind: None,
            shop_scroll: UniformListScrollHandle::new(),
            plan_scroll: ScrollHandle::new(),
            notice: None,
        }
    }

    pub(super) fn menu_open(&self) -> bool {
        matches!(
            self.focus,
            Focus::Heroes | Focus::Library | Focus::Confirm(_)
        )
    }

    pub(super) fn confirming(&self) -> bool {
        matches!(self.focus, Focus::Confirm(_))
    }

    pub(super) fn close_menu(&mut self) {
        self.focus = Focus::None;
    }

    pub(super) fn set_hero(&mut self, hero: u32) {
        self.library.draft.hero = hero;
        self.notice = None;
        self.focus = Focus::None;
    }

    pub(super) fn open_saved(&mut self, index: usize, local: &Local) {
        self.change(Change::Open(Some(index)), local);
    }

    pub(super) fn menu_entries(&self, games: &[Game]) -> Option<Vec<menu::Entry>> {
        match self.focus {
            Focus::Heroes => {
                let mut heroes: Vec<_> = HEROES
                    .iter()
                    .map(|(&id, name)| menu::Entry {
                        choice: menu::Choice::BuildHero(id),
                        hero: Some(id),
                        title: name.clone(),
                        selected: id == self.library.draft.hero,
                        detail: None,
                    })
                    .collect();
                heroes.sort_by(|a, b| a.title.cmp(&b.title));
                Some(heroes)
            }
            Focus::Library => Some(
                self.library
                    .entries
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(index, entry)| {
                        let (summary, color) = record_summary(entry.record(games));
                        menu::Entry {
                            choice: menu::Choice::OpenBuild(index),
                            hero: Some(entry.hero),
                            title: format!("{}  ·  {}", hero_name(entry.hero), entry.name).into(),
                            selected: self.library.selected == Some(index),
                            detail: Some((summary.into(), color)),
                        }
                    })
                    .collect(),
            ),
            _ => None,
        }
    }

    pub(super) fn shop_scroll_handle(&self) -> ScrollHandle {
        self.shop_scroll.0.borrow().base_handle.clone()
    }

    pub(super) fn reset_shop_scroll(&self) {
        self.shop_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(Point::default());
    }

    pub(super) fn plan_width(viewport: Size<Pixels>) -> f32 {
        (f32::from(viewport.width) * 0.42).clamp(370., 730.)
    }

    pub(super) fn shop_width(viewport: Size<Pixels>) -> f32 {
        f32::from(viewport.width) - Self::plan_width(viewport) - 2. * 16. - 14.
    }

    fn change(&mut self, change: Change, local: &Local) {
        if self.focus != Focus::Confirm(change)
            && (change == Change::Delete || self.library.dirty())
        {
            self.focus = Focus::Confirm(change);
            return;
        }
        self.focus = Focus::None;
        self.notice = None;
        match change {
            Change::Open(index) => self.library.open(index),
            Change::Delete => {
                if let Err(error) = self.library.delete(local) {
                    self.notice = Some((error, LOSS));
                    return;
                }
                self.notice = Some(("Build deleted", WIN));
            }
        }
        self.stage = 0;
        self.query.clear();
        self.kind = None;
        self.reset_shop_scroll();
        self.plan_scroll.set_offset(Point::default());
    }

    fn save(&mut self, local: &Local) {
        self.focus = Focus::None;
        self.notice = Some(match self.library.save(local) {
            Ok(()) => ("Saved on this device", WIN),
            Err(message) => (message, LOSS),
        });
    }

    fn copy(&self, cx: &mut App) -> Result<(), &'static str> {
        let draft = &self.library.draft;
        if !HEROES.contains_key(&draft.hero)
            || draft
                .items()
                .any(|id| !self.catalog.items.contains_key(&id))
        {
            return Err("Check the hero and remove unavailable items first.");
        }
        cx.write_to_clipboard(ClipboardItem::new_string(draft.code()?));
        Ok(())
    }
}

pub(super) fn record_summary(record: Record) -> (String, u32) {
    if record.games == 0 {
        return ("No matching games".into(), MUTED);
    }
    let noun = if record.games == 1 { "game" } else { "games" };
    let base = format!(
        "{}W {}L  ·  {} {noun}",
        record.wins,
        record.losses(),
        record.games
    );
    match record.win_rate() {
        Some(rate) => {
            let color = if rate >= 50. { WIN } else { LOSS };
            (format!("{base}  ·  {rate:.0}% win rate"), color)
        }
        None => (format!("{base}  ·  win rate at {MIN_GAMES} games"), MUTED),
    }
}

pub(super) fn record_tip(
    record: Record,
    loaded: usize,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let noun = if loaded == 1 { "game" } else { "games" };
    let mut lines = vec![
        (
            "Loaded matches with this hero whose final items include every core item.".into(),
            TEXT,
        ),
        (
            format!("All modes  ·  {loaded} {noun} loaded").into(),
            MUTED,
        ),
    ];
    if record.games > 0 && record.win_rate().is_none() {
        let left = MIN_GAMES - record.games;
        lines.push((
            format!(
                "Win rate shown after {left} more matching {}.",
                if left == 1 { "game" } else { "games" }
            )
            .into(),
            MUTED,
        ));
    }
    build::tip(lines)
}

impl Tracker {
    pub(super) fn open_builds(&mut self, cx: &mut Context<Self>) {
        self.account = None;
        self.view = View::Builds;
        self.builder.focus = Focus::None;
        self.filters.focus = search::Focus::None;
        self.clear_scroll_state(cx);
        if !matches!(self.builder.source, Source::Updated(time) if time.elapsed() < Duration::from_secs(3600))
        {
            self.refresh_items(cx);
        }
        cx.notify();
    }

    fn refresh_items(&mut self, cx: &mut Context<Self>) {
        if matches!(self.builder.source, Source::Loading) {
            return;
        }
        self.builder.source = Source::Loading;
        let local = self.local.clone();
        let known = self.builder.catalog.validator.clone();
        let refresh = cx.background_spawn(async move { Catalog::refresh(&local, known.as_ref()) });
        cx.spawn(async move |this, cx| {
            let result = refresh.await;
            let _ = this.update(cx, |v, cx| {
                v.builder.source = match result {
                    Ok(changed) => {
                        if let Some(catalog) = changed {
                            v.builder.catalog = Rc::new(catalog);
                        }
                        Source::Updated(Instant::now())
                    }
                    Err(error) => {
                        eprintln!("Could not update shop: {error:#}");
                        Source::Offline
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn build_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let b = &mut self.builder;
        let modified = key.modifiers.control || key.modifiers.platform;
        match key.key.as_str() {
            "escape" => {
                let clear = b.focus == Focus::Search;
                if clear {
                    b.query.clear();
                    b.reset_shop_scroll();
                }
                b.focus = Focus::None;
                if clear {
                    self.clear_glide(scroll::Pane::Shop, cx);
                }
                return;
            }
            _ if matches!(b.focus, Focus::Confirm(_)) => return,
            "s" if modified => return b.save(&self.local),
            "f" if modified => {
                b.focus = Focus::Search;
                return;
            }
            "enter" => {
                b.focus = Focus::None;
                return;
            }
            _ => {}
        }
        let input = match b.focus {
            Focus::Search => &mut b.query,
            Focus::Name => &mut b.library.draft.name,
            _ => return,
        };
        match key.key.as_str() {
            "a" if modified => input.clear(),
            "v" if modified => {
                let Some(value) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                    return;
                };
                let value = value.trim().replace(char::is_control, "");
                *input = value[..value.floor_char_boundary(NAME_BYTES)].to_owned();
            }
            "backspace" => {
                input.pop();
            }
            _ if modified || key.modifiers.alt => return,
            _ => {
                let value = key.key_char.as_deref().unwrap_or(&key.key);
                let value = if value == "space" { " " } else { value };
                if value.chars().count() == 1
                    && !value.contains(char::is_control)
                    && input.len() + value.len() <= NAME_BYTES
                {
                    input.push_str(value);
                }
            }
        }
        if b.focus == Focus::Search {
            b.reset_shop_scroll();
            self.clear_glide(scroll::Pane::Shop, cx);
        } else {
            b.notice = None;
        }
    }

    fn build_input(&self, field: Focus, cx: &Context<Self>) -> Stateful<Div> {
        let (id, value, placeholder) = if field == Focus::Name {
            (
                "build-name",
                &self.builder.library.draft.name,
                "Name your build",
            )
        } else {
            ("item-search", &self.builder.query, "Search items")
        };
        let active = self.builder.focus == field;
        control(row().id(id))
            .h(dp(34.))
            .min_w_0()
            .flex_1()
            .px(dp(10.))
            .gap(dp(4.))
            .cursor_text()
            .bg(rgb(BG))
            .rounded(dp(RADIUS_SM))
            .border_color(rgb(if active { GOLD } else { BORDER_FIELD }))
            .on_click(cx.listener(move |v, _, _, cx| {
                v.builder.focus = field;
                cx.notify();
            }))
            .when(active, |r| {
                r.on_mouse_down_out(cx.listener(|v, _, _, cx| {
                    v.builder.focus = Focus::None;
                    cx.notify();
                }))
            })
            .when(!value.is_empty(), |r| {
                r.child(ellipsis(value.clone(), 15., TEXT))
            })
            .when(active, |r| {
                r.child(div().w(dp(1.)).h(dp(16.)).bg(rgb(GOLD)).flex_none())
            })
            .when(value.is_empty(), |r| {
                r.child(ellipsis(placeholder, 14., MUTED))
            })
            .when(field == Focus::Search, |r| {
                r.child(div().flex_1()).map(|r| {
                    if value.is_empty() {
                        r.child(text("Ctrl+F", 12., MUTED))
                    } else {
                        r.child(
                            control(row().id("clear-item-search"))
                                .px(dp(4.))
                                .h_full()
                                .rounded(dp(RADIUS_XS))
                                .child(icon("close.svg", 14., MUTED))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    cx.stop_propagation();
                                    v.builder.query.clear();
                                    v.builder.reset_shop_scroll();
                                    v.clear_glide(scroll::Pane::Shop, cx);
                                    cx.notify();
                                })),
                        )
                    }
                })
            })
    }

    fn build_header(&self, cx: &Context<Self>) -> Div {
        let b = &self.builder;
        let hero = b.library.draft.hero;
        row()
            .flex_none()
            .gap(dp(10.))
            .child(heading("Builds", 25.).mr(dp(6.)))
            .child(
                row()
                    .relative()
                    .child(
                        button("build-hero", ButtonKind::Secondary)
                            .w(dp(174.))
                            .px(dp(8.))
                            .child(
                                portrait(hero, true)
                                    .size(dp(27.))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .child(ellipsis(hero_name(hero), 14., TEXT).flex_1())
                            .child(icon("chevron.svg", 12., MUTED))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.builder.focus = Focus::Heroes;
                                v.menu_opened(cx);
                            })),
                    )
                    .when(b.focus == Focus::Heroes, |r| {
                        r.child(deferred(self.menu_panel(210., cx).top(dp(42.)).left_0()))
                    }),
            )
            .child(self.build_input(Focus::Name, cx))
            .when(b.library.selected.is_some(), |r| {
                r.child(
                    button("delete-build", ButtonKind::Secondary)
                        .child(text("Delete", 14., LOSS))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.builder.change(Change::Delete, &v.local);
                            cx.notify();
                        })),
                )
            })
            .child(
                button("new-build", ButtonKind::Secondary)
                    .child(text("New build", 14., TEXT))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.builder.change(Change::Open(None), &v.local);
                        cx.notify();
                    })),
            )
            .child(
                row()
                    .relative()
                    .child(
                        button("my-builds", ButtonKind::Secondary)
                            .child(text(
                                format!("My builds ({})", b.library.entries.len()),
                                14.,
                                TEXT,
                            ))
                            .child(icon("chevron.svg", 12., MUTED))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.builder.focus = Focus::Library;
                                v.menu_opened(cx);
                            })),
                    )
                    .when(b.focus == Focus::Library, |r| {
                        r.child(deferred(self.menu_panel(320., cx).top(dp(42.)).right_0()))
                    }),
            )
    }

    pub(super) fn confirm_dialog(&self, cx: &Context<Self>) -> Option<Div> {
        let Focus::Confirm(change) = self.builder.focus else {
            return None;
        };
        let (title, detail, action) = match change {
            Change::Delete => (
                "Delete build?",
                "This deletes the saved build and its unsaved edits.",
                "Delete",
            ),
            Change::Open(_) => (
                "Discard changes?",
                "Your edits to this build are not saved.",
                "Discard",
            ),
        };
        Some(
            scrim().child(
                self.dialog(440.)
                    .child(heading(title, 22.))
                    .child(body(detail, 15., TEXT_SECONDARY))
                    .child(
                        row()
                            .gap(dp(8.))
                            .justify_end()
                            .child(
                                button("cancel-change", ButtonKind::Secondary)
                                    .child(text("Cancel", 14., TEXT))
                                    .on_click(cx.listener(|v, _, _, cx| {
                                        v.builder.focus = Focus::None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                button("confirm-change", ButtonKind::Danger)
                                    .child(
                                        text(action, 14., LOSS).font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        v.builder.change(change, &v.local);
                                        cx.notify();
                                    })),
                            ),
                    ),
            ),
        )
    }

    pub(super) fn builds_view(&self, viewport: Size<Pixels>, cx: &Context<Self>) -> Div {
        let plan_width = Builder::plan_width(viewport);
        column()
            .flex_1()
            .min_h_0()
            .p(dp(16.))
            .gap(dp(14.))
            .child(self.build_header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(dp(14.))
                    .child(self.panes.shop_cached())
                    .child(self.panes.plan_cached(plan_width)),
            )
    }
}

fn panel() -> Div {
    column()
        .min_h_0()
        .bg(rgb(PANEL))
        .rounded(dp(RADIUS_LG))
        .border_1()
        .border_color(rgb(BORDER))
        .overflow_hidden()
}
