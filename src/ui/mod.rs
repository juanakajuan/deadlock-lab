mod history;
mod scoreboard;
mod scroll;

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
    model::{Game, GameMode, Team},
};

use history::{Filter, visible_indices};
use scoreboard::Sort;

const COMPACT_WIDTH: f32 = 1240.;
const BG: u32 = 0x101010;
const PANEL: u32 = 0x191919;
const BORDER: u32 = 0x303030;
const TEXT: u32 = 0xeeede8;
const MUTED: u32 = 0xa5a5a3;
const GOLD: u32 = 0xe8d4ab;
const WIN: u32 = 0x86d8af;
const LOSS: u32 = 0xf18c82;
const AMBER: u32 = 0xefb561;
const SAPPHIRE: u32 = 0x94c2fb;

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

fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size + 4.))
        .text_color(rgb(color))
        .whitespace_nowrap()
        .child(s.into())
}

fn heading(s: impl Into<SharedString>, size: f32) -> Div {
    text(s, size, TEXT)
        .font_family("Reaver")
        .font_weight(FontWeight::BOLD)
}

fn label(s: impl Into<SharedString>) -> Div {
    text(s, 12., MUTED).font_weight(FontWeight::SEMIBOLD)
}

fn badge(label: &'static str) -> Div {
    text(label, 10., GOLD)
        .font_weight(FontWeight::SEMIBOLD)
        .px(px(5.))
        .py(px(1.))
        .bg(rgb(0x494132))
        .rounded(px(4.))
        .flex_none()
}

fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(size))
        .text_color(rgb(color))
        .flex_none()
}

fn button(id: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .justify_center()
        .gap(px(8.))
        .px(px(13.))
        .h(px(34.))
        .border_1()
        .border_color(rgb(0x393939))
        .bg(rgb(0x242424))
        .rounded(px(7.))
        .hover(|s| s.bg(rgb(0x363636)))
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
    fn won(&self) -> bool {
        self.winner == self.me.team
    }
    fn tint(&self) -> u32 {
        if self.won() { WIN } else { LOSS }
    }
    fn outcome(&self) -> &'static str {
        if self.won() { "Victory" } else { "Defeat" }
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

pub struct Tracker {
    local: Local,
    feed: Option<Feed>,
    subscription: Option<Task<()>>,
    focus: FocusHandle,
    account: Option<AccountEntry>,
    filter: Filter,
    mode_filter: Option<GameMode>,
    sort: Sort,
    history_scroll: UniformListScrollHandle,
    details_scroll: ScrollHandle,
    history_glide: Option<Glide>,
    details_glide: Option<Glide>,
    scrollbar_drag: Option<scroll::ScrollbarDrag>,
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
            feed: None,
            subscription: None,
            account: None,
            filter: Filter::All,
            mode_filter: None,
            sort: Sort::default(),
            copied: None,
            history_scroll: UniformListScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            history_glide: None,
            details_glide: None,
            scrollbar_drag: None,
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
        self.feed = Some(feed);
        self.account = None;
        self.reset_selection();
        self.subscription = Some(cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |view, cx| {
                        let feed = view.feed.as_mut().unwrap();
                        let old = feed.selected;
                        let changed = feed.apply(event, &view.local);
                        if old != feed.selected {
                            view.reset_selection();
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

    fn reset_selection(&mut self) {
        self.filter = Filter::All;
        self.mode_filter = None;
        self.scrollbar_drag = None;
        self.scroll_history_to_top();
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
            entry.input = value.trim().chars().take(100).collect();
            entry.invalid = account_id(&entry.input).is_none();
        }
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = &mut self.account {
            if let Some(id) = account_id(&entry.input) {
                let save_error = self.local.save("account", &id).is_err();
                self.connect(id, cx);
                self.feed.as_mut().unwrap().save_error = save_error;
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
            entry.invalid = false;
            match key.key.as_str() {
                "escape" if self.feed.is_some() => self.account = None,
                "enter" => self.submit(cx),
                "v" if modified => self.paste(cx),
                "a" if modified => entry.input.clear(),
                "backspace" => {
                    entry.input.pop();
                }
                n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && entry.input.len() < 20 => {
                    entry.input.push_str(n)
                }
                _ => return,
            }
        } else if let Some(feed) = &mut self.feed {
            match key.key.as_str() {
                "r" if modified => feed.refresh(),
                "up" | "down" => {
                    let games = &feed.book.games;
                    let indices = visible_indices(games, self.filter, self.mode_filter);
                    let pos = indices
                        .iter()
                        .position(|&i| Some(games[i].id) == feed.selected);
                    let index = match (key.key.as_str(), pos) {
                        ("up", Some(i)) => i.saturating_sub(1),
                        (_, Some(i)) => i + 1,
                        _ => 0,
                    };
                    if let Some(&i) = indices.get(index) {
                        feed.select(games[i].id);
                        self.copied = None;
                        self.history_glide = None;
                        self.details_glide = None;
                        self.reveal_history_row(index);
                        self.details_scroll.set_offset(Point::default());
                    }
                }
                _ => return,
            }
        }
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        row()
            .w_full()
            .h(px(68.))
            .flex_none()
            .px(px(26.))
            .bg(rgb(0x161616))
            .border_b_1()
            .border_color(rgb(BORDER))
            .gap(px(13.))
            .child(artwork("eye.png").size(px(35.)))
            .child(heading("Deadlock Lab", 26.).text_color(rgb(0xf2e6cf)))
            .child(div().flex_1())
            .when_some(self.feed.as_ref(), |bar, feed| {
                let (color, status) = if feed.save_error {
                    (LOSS, "Could not save locally".into())
                } else if feed.offline {
                    (LOSS, "History offline · Retrying".into())
                } else if let Some(id) = feed.pending() {
                    (GOLD, format!("#{id} · Waiting for stats"))
                } else {
                    match feed.source {
                        SyncSource::Console => (WIN, "Game log active".into()),
                        SyncSource::Ingest => (GOLD, "Log idle · Using ingest helper".into()),
                        SyncSource::History => (GOLD, "Checking every minute".into()),
                    }
                };
                let name = feed
                    .book
                    .names
                    .get(&feed.account)
                    .cloned()
                    .unwrap_or_else(|| feed.account.to_string());
                bar.child(
                    row()
                        .gap(px(9.))
                        .mr(px(8.))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                        .child(text(status, 14., MUTED)),
                )
                .child(
                    button("sync")
                        .child(icon("refresh.svg", 15., TEXT))
                        .child(text(
                            if feed.refreshing {
                                "Syncing..."
                            } else {
                                "Refresh"
                            },
                            14.,
                            TEXT,
                        ))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.feed.as_mut().unwrap().refresh();
                            cx.notify();
                        })),
                )
                .child(divider().mx(px(7.)))
                .child(
                    row()
                        .id("profile")
                        .cursor_pointer()
                        .gap(px(10.))
                        .h(px(38.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .hover(|s| s.bg(rgb(0x272727)))
                        .child(
                            div()
                                .size(px(30.))
                                .rounded_full()
                                .bg(rgb(0x38342d))
                                .text_center()
                                .child(
                                    heading(
                                        name.chars()
                                            .next()
                                            .unwrap_or('?')
                                            .to_uppercase()
                                            .to_string(),
                                        17.,
                                    )
                                    .text_color(rgb(GOLD))
                                    .line_height(px(30.)),
                                ),
                        )
                        .child(
                            text(name, 16., TEXT)
                                .max_w(px(142.))
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(icon("chevron.svg", 16., MUTED))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.scrollbar_drag = None;
                            v.account = Some(AccountEntry::default());
                            cx.notify();
                        })),
                )
            })
    }

    fn account_dialog(&self, entry: &AccountEntry, cx: &mut Context<Self>) -> Div {
        let message = self
            .feed
            .as_ref()
            .map_or("Track your finished matches".into(), |f| {
                format!("Tracking account {}", f.account)
            });
        row().absolute().inset_0().justify_center().bg(rgba(0x050505cd)).occlude()
            .child(column().w(px(464.)).p(px(28.)).gap(px(17.)).rounded(px(14.))
                .bg(rgb(PANEL)).border_1().border_color(rgb(0x414141))
                .child(row().gap(px(12.)).child(artwork("eye.png").size(px(32.))).child(heading("Steam account", 26.)))
                .child(text(message, 16., MUTED))
                .child(row().h(px(48.)).gap(px(6.)).bg(rgb(BG)).px(px(10.)).rounded(px(6.)).border_1().border_color(rgb(GOLD))
                    .child(if entry.input.is_empty() { text("Friend code or SteamID64", 16., MUTED) }
                        else { text(entry.input.clone(), 16., TEXT) }.truncate().flex_1())
                    .child(button("paste").child("Paste").on_click(cx.listener(|v, _, _, cx| v.paste(cx)))))
                .when(entry.invalid, |c| c.child(text("Enter a numeric Steam ID or friend code.", 15., LOSS)))
                .when_some(self.local.detected, |c, id| c.child(
                    row().id("use-local").cursor_pointer().child(text(format!("Use local Deadlock account {id}"), 15., GOLD))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.account.as_mut().unwrap().input = id.to_string();
                            v.submit(cx);
                        }))))
                .child(div().text_size(px(14.)).text_color(rgb(MUTED))
                    .child("Deadlock Lab sends account and match IDs to deadlock-api.com. Your console log stays on this computer."))
                .child(row().justify_end().gap(px(10.))
                    .when(self.feed.is_some(), |r| r.child(button("cancel").child("Cancel")
                        .on_click(cx.listener(|v, _, _, cx| {v.account = None; cx.notify();}))))
                    .child(button("connect").child("Track account").text_color(rgb(GOLD))
                        .on_click(cx.listener(|v, _, _, cx| v.submit(cx))))))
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
                root.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.history(feed, compact, cx))
                        .child(self.details(feed, viewport, cx)),
                )
            })
            .when(self.feed.is_some() && self.account.is_none(), |root| {
                root.child(self.scroll_overlay(cx))
            })
            .when_some(self.account.as_ref(), |root, entry| {
                root.child(self.account_dialog(entry, cx))
            })
    }
}
