mod analytics;
mod build;
mod builder;
mod history;
mod item;
mod saved;
mod scoreboard;
mod scroll;
mod search;
mod settings;
mod timeline;
pub(crate) use settings::Scale;
use settings::dp;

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
    model::{Award, Game, GameMode, Outcome, Rank, Team},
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

fn rank_icon(rank: Rank, size: f32) -> Img {
    artwork(rank.asset_path())
        .size(dp(size))
        .object_fit(ObjectFit::Contain)
        .flex_none()
}

fn rank_badge(rank: Rank, icon_size: f32, font_size: f32) -> Div {
    row()
        .gap(dp(5.))
        .flex_none()
        .child(rank_icon(rank, icon_size))
        .child(text(rank.label(), font_size, TEXT_SECONDARY).font_weight(FontWeight::SEMIBOLD))
}

fn row() -> Div {
    div().flex().flex_row().items_center()
}

fn column() -> Div {
    div().flex().flex_col()
}

fn number(value: Option<u32>) -> String {
    match value {
        None => "—".into(),
        Some(n) if n >= 1_000_000 => {
            format!(
                "{},{:03},{:03}",
                n / 1_000_000,
                (n / 1_000) % 1_000,
                n % 1_000
            )
        }
        Some(n) if n >= 1_000 => format!("{},{:03}", n / 1_000, n % 1_000),
        Some(n) => n.to_string(),
    }
}

fn line_height_for(size: f32) -> Rems {
    dp((size * 1.35).ceil().max(size + 5.))
}

fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(dp(size))
        .line_height(line_height_for(size))
        .text_color(rgb(color))
        .whitespace_nowrap()
        .child(s.into())
}

fn body(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(dp(size))
        .line_height(dp((size * 1.45).ceil()))
        .text_color(rgb(color))
        .whitespace_normal()
        .child(s.into())
}

struct EllipsisText(SharedString);

impl IntoElement for EllipsisText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for EllipsisText {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let text = self.0.clone();
        let layout_id = window.request_measured_layout(
            Style::default(),
            move |known, available, window, cx| {
                if text.is_empty() {
                    return size(px(0.), line_height);
                }
                let mut runs = vec![style.to_run(text.len())];
                let max_width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let display = if let Some(width) = max_width {
                    let mut wrapper = cx.text_system().line_wrapper(style.font(), font_size);
                    wrapper.truncate_line(text.clone(), width, "…", &mut runs)
                } else {
                    text.clone()
                };
                let line = window
                    .text_system()
                    .shape_line(display, font_size, &runs, None);
                size(line.width.ceil(), line_height)
            },
        );
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.0.is_empty() || bounds.size.width <= px(0.) {
            return;
        }
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let mut runs = vec![style.to_run(self.0.len())];
        let mut wrapper = cx.text_system().line_wrapper(style.font(), font_size);
        let display =
            wrapper.truncate_line(self.0.clone(), bounds.size.width + px(0.5), "…", &mut runs);
        let line = window
            .text_system()
            .shape_line(display, font_size, &runs, None);
        let _ = line.paint(bounds.origin, line_height, window, cx);
    }
}

fn ellipsis(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    let lh = line_height_for(size);
    div()
        .text_size(dp(size))
        .line_height(lh)
        .h(lh)
        .text_color(rgb(color))
        .overflow_hidden()
        .min_w_0()
        .child(EllipsisText(s.into()))
}

fn heading(s: impl Into<SharedString>, size: f32) -> Div {
    text(s, size, TEXT)
        .line_height(dp(size + 4.))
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
        .line_height(dp(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .px(dp(5.))
        .py(dp(1.5))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .rounded(dp(RADIUS_XS))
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
        .size(dp(size))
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
        .gap(dp(8.))
        .px(dp(13.))
        .h(dp(34.))
        .border_1()
        .rounded(dp(RADIUS_SM));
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
    div().w(dp(1.)).h(dp(22.)).bg(rgb(BORDER)).flex_none()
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
    Builds,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Detail {
    Scoreboard,
    Compare,
    Timeline,
    Heroes,
}

struct ReturnPoint {
    account: u32,
    selected: Option<u64>,
    view: View,
    saved: saved::Position,
    filters: HistoryFilters,
    sort: Sort,
    history_offset: Point<Pixels>,
    details_offset: Point<Pixels>,
}

pub struct Tracker {
    visits: Vec<ReturnPoint>,
    scale: Scale,
    settings_open: bool,
    scale_save_error: bool,
    detail: Detail,
    local: Local,
    view: View,
    saved: saved::Saved,
    builder: builder::Builder,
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
    pub fn new(local: Local, scale: Scale, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let mut tracker = Self {
            visits: Vec::new(),
            scale,
            settings_open: false,
            scale_save_error: false,
            focus,
            builder: builder::Builder::new(&local),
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
        let (feed, rx) = if self.visits.is_empty() {
            Feed::connect(id, &self.local)
        } else {
            Feed::visit(id, &self.local)
        };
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

    fn visit(&mut self, account: u32, cx: &mut Context<Self>) {
        let Some(feed) = &self.feed else { return };
        self.visits.push(ReturnPoint {
            account: feed.account,
            selected: feed.selected,
            view: self.view,
            saved: self.saved.position(),
            filters: std::mem::take(&mut self.filters),
            sort: std::mem::take(&mut self.sort),
            history_offset: self.history_scroll.0.borrow().base_handle.offset(),
            details_offset: self.details_scroll.offset(),
        });
        self.connect(account, cx);
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        let Some(previous) = self.visits.pop() else {
            return;
        };
        self.connect(previous.account, cx);
        self.view = previous.view;
        self.filters = previous.filters;
        self.sort = previous.sort;
        self.saved.restore(previous.saved);
        if let Some(feed) = &mut self.feed
            && let Some(id) = previous.selected
            && feed.book.games.iter().any(|game| game.id == id)
        {
            feed.select(id);
        }
        if self.view == View::History {
            self.align_selection();
        }
        self.history_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(previous.history_offset);
        self.details_scroll.set_offset(previous.details_offset);
        cx.notify();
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
                self.visits.clear();
                self.connect(id, cx);
            } else {
                entry.invalid = true;
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let modified = key.modifiers.control || key.modifiers.platform;
        if key.key == "f11" && !key.modifiers.modified() {
            if !event.is_held {
                window.toggle_fullscreen();
            }
            return;
        }
        if self.settings_open {
            if key.key == "escape" || key.key == "enter" {
                self.settings_open = false;
                cx.notify();
            }
            return;
        }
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
        } else if self.view == View::Builds {
            self.build_key(key, cx);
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
                        self.reveal_history_row(index, window.rem_size());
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
            .h(dp(64.))
            .flex_none()
            .px(dp(20.))
            .bg(rgb(CHROME))
            .border_b_1()
            .border_color(rgb(BORDER))
            .gap(dp(12.))
            .child(artwork("eye.png").size(dp(32.)))
            .map(|bar| {
                if self.visits.is_empty() {
                    bar.child(heading("Deadlock Lab", 24.).text_color(rgb(BRAND)))
                } else {
                    bar.child(
                        button("back", ButtonKind::Secondary)
                            .flex_none()
                            .child(text("← Back", 14., TEXT))
                            .on_click(cx.listener(|v, _, _, cx| v.back(cx))),
                    )
                }
            })
            .when(self.feed.is_some(), |bar| {
                bar.child(
                    history::segments().children(
                        [
                            (View::History, "History"),
                            (View::Saved, "Saved"),
                            (View::Builds, "Builds"),
                        ]
                        .map(|(view, name)| {
                            history::segment(name, self.view == view)
                                .px(dp(12.))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    if view == View::Builds {
                                        v.open_builds(cx);
                                        return;
                                    }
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
                    ),
                )
            })
            .when(self.feed.is_none() && self.account.is_none(), |bar| {
                bar.child(
                    button("track-account", ButtonKind::Secondary)
                        .child(text("Track account", 14., TEXT))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.account = Some(AccountEntry::default());
                            cx.notify();
                        })),
                )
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
                let rank = feed.book.ranks.get(&feed.account).copied();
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
                        .gap(dp(8.))
                        .mr(dp(4.))
                        .child(div().size(dp(8.)).flex_none().rounded_full().bg(rgb(color)))
                        .child(ellipsis(status, 13., MUTED)),
                )
                .child(
                    button("sync", ButtonKind::Secondary)
                        .min_w(dp(108.))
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
                .child(divider().h(dp(20.)).mx(dp(4.)))
                .child(
                    row()
                        .id("profile")
                        .cursor_pointer()
                        .gap(dp(8.))
                        .h(dp(40.))
                        .px(dp(8.))
                        .rounded(dp(RADIUS_SM))
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .child(
                            div()
                                .size(dp(26.))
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
                                .max_w(dp(148.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .when_some(rank, |r, rank| {
                            r.child(
                                rank_badge(rank, 32., 13.)
                                    .px(dp(8.))
                                    .py(dp(2.))
                                    .rounded(dp(RADIUS_XS))
                                    .bg(rgb(SURFACE_CONTROL))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE)),
                            )
                        })
                        .child(icon("chevron.svg", 14., MUTED))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.scrollbar_drag = None;
                            v.hovered_scrollbar = None;
                            v.account = Some(AccountEntry::default());
                            cx.notify();
                        })),
                )
            })
            .when(self.account.is_none(), |bar| {
                bar.child(self.settings_button(cx))
            })
    }

    fn account_dialog(&self, entry: &AccountEntry, cx: &mut Context<Self>) -> Div {
        let message: SharedString = match self.feed.as_ref() {
            None => "Track your finished matches".into(),
            Some(f) => {
                let base = match f.book.names.get(&f.account) {
                    Some(name) => format!("Viewing {name} ({})", f.account),
                    None => format!("Viewing account {}", f.account),
                };
                match f.book.ranks.get(&f.account).copied() {
                    Some(rank) => format!("{base} · {}", rank.label()).into(),
                    None => base.into(),
                }
            }
        };
        let input_content = if entry.input.is_empty() {
            row()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(
                    div()
                        .w(dp(1.))
                        .h(dp(16.))
                        .bg(rgba(0xe8d4ab99))
                        .mr(dp(4.))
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
                    .w(dp(460.))
                    .p(dp(24.))
                    .gap(dp(18.))
                    .rounded(dp(RADIUS_LG))
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        column()
                            .gap(dp(6.))
                            .child(
                                row()
                                    .gap(dp(12.))
                                    .child(artwork("eye.png").size(dp(32.)))
                                    .child(heading("Steam account", 24.))
                                    .child(div().flex_1())
                                    .child(self.settings_button(cx)),
                            )
                            .child(text(message, 14., MUTED)),
                    )
                    .child(
                        column()
                            .gap(dp(6.))
                            .child(
                                row()
                                    .h(dp(48.))
                                    .gap(dp(8.))
                                    .bg(rgb(BG))
                                    .pl(dp(10.))
                                    .pr(dp(8.))
                                    .rounded(dp(RADIUS_SM))
                                    .border_1()
                                    .border_color(rgb(if entry.invalid { LOSS } else { GOLD }))
                                    .child(input_content)
                                    .child(
                                        button("paste", ButtonKind::Secondary)
                                            .h(dp(32.))
                                            .px(dp(12.))
                                            .rounded(dp(RADIUS_XS))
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
                                .px(dp(12.))
                                .py(dp(9.))
                                .rounded(dp(RADIUS_SM))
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
                            .gap(dp(8.))
                            .when(self.feed.is_none(), |r| {
                                r.child(button("builds", ButtonKind::Secondary)
                                    .child(text("Builds", 14., TEXT))
                                    .on_click(cx.listener(|v, _, _, cx| v.open_builds(cx))))
                            })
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
        let viewport = self.scale.apply(window);
        let compact = viewport.width < px(COMPACT_WIDTH);
        column()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Radiance")
            .text_size(dp(15.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.toolbar(cx))
            .map(|root| {
                let content = match (self.view, self.feed.as_ref()) {
                    (View::Builds, _) => self.builds_view(viewport, cx),
                    (_, None) => return root,
                    (View::History, Some(feed)) => div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.history(feed, compact, viewport.height, cx))
                        .child(self.details(feed, feed.game(), viewport, cx)),
                    (View::Saved, Some(feed)) => self.saved_view(feed, viewport, cx),
                };
                root.child(content)
            })
            .when(
                self.feed.is_some()
                    && self.account.is_none()
                    && !self.settings_open
                    && !self.saved.dialog_open()
                    && self.view == View::History,
                |root| root.child(self.scroll_overlay(cx)),
            )
            .when(self.saved.dialog_open(), |root| {
                root.child(self.note_dialog(cx))
            })
            .map(|root| {
                if self.settings_open {
                    root.child(self.settings_dialog(window, cx))
                } else if let Some(entry) = &self.account {
                    root.child(self.account_dialog(entry, cx))
                } else {
                    root
                }
            })
    }
}
