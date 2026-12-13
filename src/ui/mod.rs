mod analytics;
mod history;
mod saved;
mod scoreboard;
mod scroll;
mod search;
mod timeline;

use scroll::Glide;

use std::{
    collections::HashMap,
    sync::LazyLock,
    time::{Duration, Instant},
};

use gpui::{prelude::*, *};

use crate::{
    feed::{Feed, SyncSource},
    local::{Local, account_id},
    model::{Award, Game, GameMode, Outcome, Team},
};

use history::HistoryFilters;
use scoreboard::Sort;

const COMPACT_WIDTH: f32 = 1280.;

const BG: u32 = 0x101010;
const CHROME: u32 = 0x161616;
const PANEL: u32 = 0x191919;
const BANNER_BG: u32 = 0x1c1c1c;
const SURFACE: u32 = 0x202020;
const SURFACE_CONTROL: u32 = 0x242424;
const SURFACE_HOVER: u32 = 0x2a2a2a;
const SURFACE_CONTROL_HOVER: u32 = 0x323232;
const SURFACE_ACTIVE: u32 = 0x393939;

const BORDER_SUBTLE: u32 = 0x262626;
const BORDER: u32 = 0x303030;
const BORDER_STRONG: u32 = 0x414141;

const TEXT: u32 = 0xeeede8;
const BRAND: u32 = 0xf2e6cf;
const TEXT_SECONDARY: u32 = 0xc8c6bf;
const TEXT_STAT: u32 = 0xe2e1dc;
const MUTED: u32 = 0xa5a5a3;

const GOLD: u32 = 0xe8d4ab;
const GOLD_PRIMARY_BG: u32 = 0x362f22;
const GOLD_PRIMARY_HOVER: u32 = 0x453b2b;
const GOLD_PRIMARY_BORDER: u32 = 0x5a4f3c;
const GOLD_SURFACE: u32 = 0x302b22;
const GOLD_SURFACE_HOVER: u32 = 0x3a3429;
const GOLD_BORDER: u32 = 0x8f7e62;
const WIN: u32 = 0x86d8af;
const WIN_BG: u32 = 0x283730;
const LOSS: u32 = 0xf18c82;
const LOSS_BG: u32 = 0x3c2c2b;
const AMBER: u32 = 0xefb561;
const AMBER_BG: u32 = 0x29241e;
const SAPPHIRE: u32 = 0x94c2fb;
const SAPPHIRE_BG: u32 = 0x20252b;
const SOULS: u32 = 0xa0d9cc;
const SCRIM: u32 = 0x050505cc;

const RADIUS_XS: f32 = 4.;
const RADIUS_SM: f32 = 6.;
const RADIUS_MD: f32 = 8.;
const RADIUS_LG: f32 = 12.;

static HEROES: LazyLock<HashMap<u32, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/heroes.json")).expect("bundled hero names")
});

fn hero_name(id: u32) -> String {
    HEROES
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Hero {id}"))
}

fn artwork(path: impl Into<SharedString>) -> Img {
    img(ImageSource::Resource(Resource::Embedded(path.into())))
}

fn portrait(id: u32, small: bool) -> Img {
    let path = if HEROES.contains_key(&id) {
        if small {
            format!("{id}-small.webp")
        } else {
            format!("{id}.webp")
        }
    } else {
        "eye.png".into()
    };
    artwork(path).flex_none()
}

fn row() -> Div {
    div().flex().flex_row().items_center()
}

fn column() -> Div {
    div().flex().flex_col()
}

fn line_height_for(size: f32) -> Pixels {
    px((size * 1.35).ceil().max(size + 5.))
}

fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(line_height_for(size))
        .text_color(rgb(color))
        .whitespace_nowrap()
        .child(s.into())
}

fn body(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.45).ceil()))
        .text_color(rgb(color))
        .whitespace_normal()
        .child(s.into())
}

fn ellipsis(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    let lh = line_height_for(size);
    div()
        .text_size(px(size))
        .line_height(lh)
        .h(lh)
        .text_color(rgb(color))
        .overflow_hidden()
        .text_ellipsis()
        .min_w_0()
        .child(s.into())
}

fn heading(s: impl Into<SharedString>, size: f32) -> Div {
    text(s, size, TEXT)
        .line_height(px(size + 4.))
        .font_family("Reaver")
        .font_weight(FontWeight::BOLD)
}

fn label(s: impl Into<SharedString>) -> Div {
    text(s, 12., MUTED).font_weight(FontWeight::SEMIBOLD)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BadgeTone {
    Identity,
    Mvp,
    KeyPlayer,
}

fn styled_badge(label: impl Into<SharedString>, tone: BadgeTone) -> Div {
    let (fg, bg, border) = match tone {
        BadgeTone::Identity => (0xd6d4ce, 0x292929, 0x444444),
        BadgeTone::Mvp => (GOLD, 0x4a3f29, 0x8a7449),
        BadgeTone::KeyPlayer => (0xd8c5a3, 0x322d26, 0x594e3d),
    };
    text(label, 10., fg)
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .px(px(5.))
        .py(px(1.5))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .rounded(px(RADIUS_XS))
        .flex_none()
}

fn award_badge(award: Award) -> Div {
    let tone = match award {
        Award::Mvp => BadgeTone::Mvp,
        Award::KeyPlayer => BadgeTone::KeyPlayer,
    };
    styled_badge(award.label().to_ascii_uppercase(), tone)
}

fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(size))
        .text_color(rgb(color))
        .flex_none()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
}

fn button(id: &'static str, kind: ButtonKind) -> Stateful<Div> {
    let base = row()
        .id(id)
        .cursor_pointer()
        .justify_center()
        .gap(px(8.))
        .px(px(13.))
        .h(px(34.))
        .border_1()
        .rounded(px(RADIUS_SM));
    match kind {
        ButtonKind::Primary => base
            .bg(rgb(GOLD_PRIMARY_BG))
            .border_color(rgb(GOLD_PRIMARY_BORDER))
            .text_color(rgb(GOLD))
            .hover(|s| s.bg(rgb(GOLD_PRIMARY_HOVER)).border_color(rgb(GOLD_BORDER))),
        ButtonKind::Secondary => base
            .bg(rgb(SURFACE_CONTROL))
            .border_color(rgb(BORDER_STRONG))
            .text_color(rgb(TEXT))
            .hover(|s| s.bg(rgb(SURFACE_CONTROL_HOVER))),
    }
}

fn divider() -> Div {
    div().w(px(1.)).h(px(22.)).bg(rgb(BORDER)).flex_none()
}

fn duration(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn mode_label(mode: GameMode) -> SharedString {
    match mode.label() {
        std::borrow::Cow::Borrowed(name) => name.into(),
        std::borrow::Cow::Owned(name) => name.into(),
    }
}

impl Game {
    fn tint(&self) -> u32 {
        match self.result() {
            Outcome::Win => WIN,
            Outcome::Loss => LOSS,
            _ => MUTED,
        }
    }
    fn outcome(&self) -> &'static str {
        match self.result() {
            Outcome::Win => "Victory",
            Outcome::Loss => "Defeat",
            Outcome::Penalized => "Penalized",
            Outcome::PartyPenalty => "Party penalty",
            Outcome::NotScored => "Not scored",
        }
    }
    fn kda(&self) -> String {
        format!(
            "{} / {} / {}",
            self.me.kills, self.me.deaths, self.me.assists
        )
    }
}

#[derive(Default)]
struct AccountEntry {
    input: String,
    invalid: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    History,
    Saved,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Detail {
    Scoreboard,
    Compare,
    Timeline,
    Heroes,
}

pub struct Tracker {
    detail: Detail,
    local: Local,
    view: View,
    saved: saved::Saved,
    feed: Option<Feed>,
    subscription: Option<Task<()>>,
    focus: FocusHandle,
    account: Option<AccountEntry>,
    account_save_error: bool,
    filters: HistoryFilters,
    sort: Sort,
    history_scroll: UniformListScrollHandle,
    details_scroll: ScrollHandle,
    history_glide: Option<Glide>,
    details_glide: Option<Glide>,
    scrollbar_drag: Option<scroll::ScrollbarDrag>,
    hovered_scrollbar: Option<scroll::Pane>,
    copied: Option<Instant>,
}

impl Tracker {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let local = Local::discover();
        let focus = cx.focus_handle();
        window.focus(&focus);
        let mut tracker = Self {
            focus,
            local,
            view: View::History,
            detail: Detail::Scoreboard,
            saved: saved::Saved::default(),
            feed: None,
            subscription: None,
            account: None,
            account_save_error: false,
            filters: HistoryFilters::default(),
            sort: Sort::default(),
            copied: None,
            history_scroll: UniformListScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            history_glide: None,
            details_glide: None,
            scrollbar_drag: None,
            hovered_scrollbar: None,
        };
        if let Some(id) = tracker.local.account() {
            tracker.connect(id, cx);
        } else {
            tracker.account = Some(AccountEntry::default());
        }
        tracker
    }

    fn connect(&mut self, id: u32, cx: &mut Context<Self>) {
        let (feed, rx) = Feed::connect(id, &self.local);
        self.view = View::History;
        self.saved = saved::Saved::load(&self.local, id);
        self.saved.complete(&self.local, &feed.book.games);
        self.feed = Some(feed);
        self.account = None;
        self.reset_account();
        self.subscription = Some(cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |view, cx| {
                        let feed = view.feed.as_mut().unwrap();
                        let old = feed.selected;
                        let changed = feed.apply(event, &view.local);
                        if changed {
                            view.saved.complete(&view.local, &feed.book.games);
                            if view.view == View::History {
                                view.align_selection();
                            }
                        }
                        if view.view == View::History && old != view.feed.as_ref().unwrap().selected
                        {
                            view.reset_details();
                        }
                        let expired = view
                            .copied
                            .is_some_and(|t| t.elapsed() >= Duration::from_secs(2));
                        if expired {
                            view.copied = None;
                        }
                        if changed || expired {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn reset_account(&mut self) {
        self.detail = Detail::Scoreboard;
        self.filters = HistoryFilters::default();
        self.scrollbar_drag = None;
        self.hovered_scrollbar = None;
        self.scroll_history_to_top();
        self.reset_details();
    }

    fn reset_details(&mut self) {
        self.details_glide = None;
        self.details_scroll.set_offset(Point::default());
        self.copied = None;
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = &mut self.account {
            let value = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap_or_default();
            let value = value.trim();
            entry.input = if value.len() <= 512 {
                value.to_owned()
            } else {
                String::new()
            };
            entry.invalid = account_id(&entry.input).is_none();
        }
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = &mut self.account {
            if let Some(id) = account_id(&entry.input) {
                self.account_save_error = self.local.save("account", &id).is_err();
                self.connect(id, cx);
            } else {
                entry.invalid = true;
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let modified = key.modifiers.control || key.modifiers.platform;
        if let Some(entry) = &mut self.account {
            match key.key.as_str() {
                "escape" if self.feed.is_some() => self.account = None,
                "enter" => self.submit(cx),
                "v" if modified => self.paste(cx),
                "a" if modified => *entry = AccountEntry::default(),
                "backspace" => {
                    if entry.input.pop().is_some() {
                        entry.invalid = false;
                    }
                }
                n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && entry.input.len() < 20 => {
                    entry.input.push_str(n);
                    entry.invalid = false;
                }
                _ => return,
            }
        } else if self.saved.dialog_open() {
            self.note_key(key, cx);
        } else if let Some(feed) = &mut self.feed {
            match key.key.as_str() {
                "r" if modified => feed.refresh(),
                "up" | "down" if self.view == View::Saved && !key.modifiers.modified() => {
                    self.saved.step(key.key == "down");
                    self.reset_details();
                }
                "up" | "down" if self.view == View::History && !key.modifiers.modified() => {
                    let games = &feed.book.games;
                    let indices: Vec<_> = self.filters.visible_indices(games).collect();
                    if indices.is_empty() {
                        return;
                    }
                    let pos = indices
                        .iter()
                        .position(|&i| Some(games[i].id) == feed.selected);
                    let index = match (key.key.as_str(), pos) {
                        ("up", Some(i)) => i.saturating_sub(1),
                        ("up", None) => indices.len() - 1,
                        (_, Some(i)) => i + 1,
                        (_, None) => 0,
                    };
                    if let Some(&i) = indices.get(index) {
                        feed.select(games[i].id);
                        if self.detail == Detail::Heroes {
                            self.detail = Detail::Scoreboard;
                        }
                        self.history_glide = None;
                        self.reveal_history_row(index);
                        self.reset_details();
                    }
                }
                _ if self.view == View::History => return self.search_key(key, cx),
                _ => return,
            }
        }
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        row()
            .w_full()
            .h(px(64.))
            .flex_none()
            .px(px(20.))
            .bg(rgb(CHROME))
            .border_b_1()
            .border_color(rgb(BORDER))
            .gap(px(12.))
            .child(artwork("eye.png").size(px(32.)))
            .child(heading("Deadlock Lab", 24.).text_color(rgb(BRAND)))
            .when(self.feed.is_some(), |bar| {
                bar.child(history::segments().children(
                    [(View::History, "History"), (View::Saved, "Saved")].map(|(view, name)| {
                        history::segment(name, self.view == view)
                            .px(px(12.))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.view = view;
                                v.detail = Detail::Scoreboard;
                                v.filters.focus = search::Focus::None;
                                if view == View::History {
                                    v.align_selection();
                                }
                                v.reset_details();
                                cx.notify();
                            }))
                    }),
                ))
            })
            .child(div().flex_1())
            .when_some(self.feed.as_ref(), |bar, feed| {
                let (color, status) = if self.account_save_error {
                    (LOSS, "Account not saved".into())
                } else if feed.cache_unreadable {
                    (LOSS, "Cache unreadable · Saving paused".into())
                } else if feed.save_error {
                    (LOSS, "Could not save locally".into())
                } else if feed.offline {
                    (LOSS, "History offline · Retrying".into())
                } else if let Some(id) = feed.pending() {
                    (GOLD, format!("#{id} · Waiting for stats"))
                } else {
                    match feed.source {
                        SyncSource::Console => (WIN, "Game log active".into()),
                        SyncSource::Ingest => (GOLD, "Log idle · Using ingest helper".into()),
                        SyncSource::History => (MUTED, "Checking every minute".into()),
                    }
                };
                let name = feed
                    .book
                    .names
                    .get(&feed.account)
                    .cloned()
                    .unwrap_or_else(|| feed.account.to_string());
                let initial = name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
                bar.when_some(feed.new_match, |bar, id| {
                    bar.child(
                        button("new-match", ButtonKind::Primary)
                            .flex_none()
                            .child(text(format!("Open new match #{id}"), 14., GOLD))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.view = View::History;
                                v.reset_account();
                                v.feed.as_mut().unwrap().select(id);
                                cx.notify();
                            })),
                    )
                })
                .child(
                    row()
                        .min_w_0()
                        .gap(px(8.))
                        .mr(px(4.))
                        .child(div().size(px(8.)).flex_none().rounded_full().bg(rgb(color)))
                        .child(ellipsis(status, 13., MUTED)),
                )
                .child(
                    button("sync", ButtonKind::Secondary)
                        .min_w(px(108.))
                        .when(feed.refreshing, |b| b.opacity(0.7))
                        .child(icon("refresh.svg", 14., TEXT))
                        .child(
                            text(
                                if feed.refreshing {
                                    "Syncing…"
                                } else {
                                    "Refresh"
                                },
                                14.,
                                TEXT,
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.feed.as_mut().unwrap().refresh();
                            cx.notify();
                        })),
                )
                .child(divider().h(px(20.)).mx(px(4.)))
                .child(
                    row()
                        .id("profile")
                        .cursor_pointer()
                        .gap(px(8.))
                        .h(px(34.))
                        .px(px(8.))
                        .rounded(px(RADIUS_SM))
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .child(
                            div()
                                .size(px(26.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(rgb(GOLD_SURFACE))
                                .border_1()
                                .border_color(rgb(GOLD_BORDER))
                                .child(heading(initial, 14.).text_color(rgb(GOLD))),
                        )
                        .child(
                            ellipsis(name, 14., TEXT)
                                .max_w(px(148.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(icon("chevron.svg", 14., MUTED))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.scrollbar_drag = None;
                            v.hovered_scrollbar = None;
                            v.account = Some(AccountEntry::default());
                            cx.notify();
                        })),
                )
            })
    }

    fn account_dialog(&self, entry: &AccountEntry, cx: &mut Context<Self>) -> Div {
        let message: SharedString = match self.feed.as_ref() {
            None => "Track your finished matches".into(),
            Some(f) => match f.book.names.get(&f.account) {
                Some(name) => format!("Tracking {name} ({})", f.account).into(),
                None => format!("Tracking account {}", f.account).into(),
            },
        };
        let input_content = if entry.input.is_empty() {
            row()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(
                    div()
                        .w(px(1.))
                        .h(px(16.))
                        .bg(rgba(0xe8d4ab99))
                        .mr(px(4.))
                        .flex_none(),
                )
                .child(ellipsis("Friend code or SteamID64", 15., MUTED))
        } else {
            row()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(ellipsis(entry.input.clone(), 16., TEXT))
        };
        row()
            .absolute()
            .inset_0()
            .justify_center()
            .bg(rgba(SCRIM))
            .occlude()
            .when(self.feed.is_some(), |r| {
                r.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|v, _, _, cx| {
                        v.account = None;
                        cx.notify();
                    }),
                )
            })
            .child(
                column()
                    .w(px(460.))
                    .p(px(24.))
                    .gap(px(18.))
                    .rounded(px(RADIUS_LG))
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        column()
                            .gap(px(6.))
                            .child(
                                row()
                                    .gap(px(12.))
                                    .child(artwork("eye.png").size(px(32.)))
                                    .child(heading("Steam account", 24.)),
                            )
                            .child(text(message, 14., MUTED)),
                    )
                    .child(
                        column()
                            .gap(px(6.))
                            .child(
                                row()
                                    .h(px(48.))
                                    .gap(px(8.))
                                    .bg(rgb(BG))
                                    .pl(px(10.))
                                    .pr(px(8.))
                                    .rounded(px(RADIUS_SM))
                                    .border_1()
                                    .border_color(rgb(if entry.invalid { LOSS } else { GOLD }))
                                    .child(input_content)
                                    .child(
                                        button("paste", ButtonKind::Secondary)
                                            .h(px(32.))
                                            .px(px(12.))
                                            .rounded(px(RADIUS_XS))
                                            .child(
                                                text("Paste", 13., TEXT)
                                                    .font_weight(FontWeight::SEMIBOLD),
                                            )
                                            .on_click(cx.listener(|v, _, _, cx| v.paste(cx))),
                                    ),
                            )
                            .when(entry.invalid, |c| {
                                c.child(text(
                                    "Enter a numeric Steam ID or friend code.",
                                    13.,
                                    LOSS,
                                ))
                            }),
                    )
                    .when_some(self.local.detected, |c, id| {
                        c.child(
                            row()
                                .id("use-local")
                                .cursor_pointer()
                                .justify_between()
                                .px(px(12.))
                                .py(px(9.))
                                .rounded(px(RADIUS_SM))
                                .bg(rgb(GOLD_SURFACE))
                                .border_1()
                                .border_color(rgb(GOLD_BORDER))
                                .hover(|s| s.bg(rgb(GOLD_SURFACE_HOVER)))
                                .child(
                                    text(format!("Use local Deadlock account {id}"), 13., GOLD)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(text("Use", 12., GOLD).font_weight(FontWeight::SEMIBOLD))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    v.account.as_mut().unwrap().input = id.to_string();
                                    v.submit(cx);
                                })),
                        )
                    })
                    .child(body(
                        "Deadlock Lab sends account and match IDs to deadlock-api.com. Your console log stays on this computer.",
                        13.,
                        MUTED,
                    ))
                    .child(
                        row()
                            .justify_end()
                            .gap(px(8.))
                            .when(self.feed.is_some(), |r| {
                                r.child(
                                    button("cancel", ButtonKind::Secondary)
                                        .child(
                                            text("Cancel", 14., TEXT)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .on_click(cx.listener(|v, _, _, cx| {
                                            v.account = None;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                button("connect", ButtonKind::Primary)
                                    .child(
                                        text("Track account", 14., GOLD)
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .on_click(cx.listener(|v, _, _, cx| v.submit(cx))),
                            ),
                    ),
            )
    }
}

impl Render for Tracker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Glide::advance(
            &mut self.history_glide,
            &self.history_scroll.0.borrow().base_handle,
            window,
        );
        Glide::advance(&mut self.details_glide, &self.details_scroll, window);
        let viewport = window.viewport_size();
        let compact = viewport.width < px(COMPACT_WIDTH);
        column()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Radiance")
            .text_size(px(15.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.toolbar(cx))
            .when_some(self.feed.as_ref(), |root, feed| {
                root.child(match self.view {
                    View::History => div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.history(feed, compact, viewport.height, cx))
                        .child(self.details(feed, feed.game(), viewport, cx)),
                    View::Saved => self.saved_view(feed, viewport, cx),
                })
            })
            .when(
                self.feed.is_some()
                    && self.account.is_none()
                    && !self.saved.dialog_open()
                    && self.view == View::History,
                |root| root.child(self.scroll_overlay(cx)),
            )
            .when(self.saved.dialog_open(), |root| {
                root.child(self.note_dialog(cx))
            })
            .when_some(self.account.as_ref(), |root, entry| {
                root.child(self.account_dialog(entry, cx))
            })
    }
}
