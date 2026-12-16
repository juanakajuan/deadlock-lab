mod plan;
mod store;

use super::*;
use crate::{
    builds::{Library, NAME_BYTES, STAGES},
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
        let refresh = cx.background_spawn(async move { Catalog::refresh(&local) });
        cx.spawn(async move |this, cx| {
            let result = refresh.await;
            let _ = this.update(cx, |v, cx| {
                v.builder.source = match result {
                    Ok(catalog) => {
                        v.builder.catalog = Rc::new(catalog);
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
        row()
            .id(id)
            .h(dp(34.))
            .min_w_0()
            .flex_1()
            .px(dp(10.))
            .gap(dp(4.))
            .cursor_text()
            .bg(rgb(BG))
            .rounded(dp(RADIUS_SM))
            .border_1()
            .border_color(rgb(if active { GOLD_BORDER } else { BORDER_STRONG }))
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
                            row()
                                .id("clear-item-search")
                                .px(dp(4.))
                                .h_full()
                                .cursor_pointer()
                                .child(text("×", 18., TEXT))
                                .on_click(cx.listener(|v, _, _, cx| {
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

    fn build_menu(&self, library: bool, cx: &Context<Self>) -> Stateful<Div> {
        let entries = &self.builder.library.entries;
        let mut menu = column()
            .id("build-menu")
            .absolute()
            .top(dp(42.))
            .w(dp(if library { 320. } else { 210. }))
            .max_h(dp(348.))
            .when(library, |m| m.right_0())
            .when(!library, |m| m.left_0())
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .shadow_lg()
            .rounded(dp(RADIUS_MD))
            .p(dp(5.))
            .occlude()
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.builder.focus = Focus::None;
                cx.notify();
            }));
        let mut rows = Vec::new();
        if library {
            if entries.is_empty() {
                menu = menu.child(body("Save a build to see it here.", 14., MUTED).p(dp(10.)));
            }
            for (i, entry) in entries.iter().enumerate().rev() {
                rows.push((
                    i,
                    entry.hero,
                    SharedString::from(format!("{}  ·  {}", hero_name(entry.hero), entry.name)),
                ));
            }
        } else {
            for (&id, name) in HEROES.iter() {
                rows.push((id as usize, id, name.clone()));
            }
            rows.sort_by(|a, b| a.2.cmp(&b.2));
        }
        menu.children(rows.into_iter().map(|(i, hero, title)| {
            row()
                .id(("choice", i))
                .gap(dp(8.))
                .h(dp(35.))
                .flex_none()
                .px(dp(7.))
                .cursor_pointer()
                .rounded(dp(RADIUS_XS))
                .hover(|r| r.bg(rgb(SURFACE_HOVER)))
                .child(
                    portrait(hero, true)
                        .size(dp(26.))
                        .object_fit(ObjectFit::Contain),
                )
                .child(ellipsis(title, 14., TEXT))
                .on_click(cx.listener(move |v, _, _, cx| {
                    if library {
                        v.builder.change(Change::Open(Some(i)), &v.local);
                    } else {
                        v.builder.library.draft.hero = hero;
                        v.builder.notice = None;
                        v.builder.focus = Focus::None;
                    }
                    cx.notify();
                }))
        }))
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
                                cx.notify();
                            })),
                    )
                    .when(b.focus == Focus::Heroes, |r| {
                        r.child(deferred(self.build_menu(false, cx)))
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
                    .child(text("+ New", 14., TEXT))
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
                                cx.notify();
                            })),
                    )
                    .when(b.focus == Focus::Library, |r| {
                        r.child(deferred(self.build_menu(true, cx)))
                    }),
            )
    }

    fn confirm_change(&self, change: Change, cx: &Context<Self>) -> Div {
        let (question, action) = match change {
            Change::Delete => ("Delete this saved build and its edits?", "Delete"),
            Change::Open(_) => ("Discard your unsaved changes?", "Discard"),
        };
        row()
            .absolute()
            .inset_0()
            .justify_center()
            .occlude()
            .bg(rgba(SCRIM))
            .child(
                column()
                    .p(dp(22.))
                    .gap(dp(20.))
                    .bg(rgb(PANEL))
                    .rounded(dp(RADIUS_MD))
                    .child(text(question, 17., TEXT))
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
                                button("confirm-change", ButtonKind::Secondary)
                                    .child(text(action, 14., LOSS))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        v.builder.change(change, &v.local);
                                        cx.notify();
                                    })),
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
            .map(|view| match self.builder.focus {
                Focus::Confirm(change) => view.child(self.confirm_change(change, cx)),
                _ => view,
            })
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
