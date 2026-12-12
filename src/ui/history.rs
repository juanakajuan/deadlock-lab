use super::*;
use chrono::Local;
use std::ops::Range;

const ROW_HEIGHT: Pixels = px(74.);
const ROW_GAP: Pixels = px(7.);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    All,
    Wins,
    Losses,
}

impl Filter {
    fn includes(self, g: &Game) -> bool {
        match self {
            Self::All => true,
            Self::Wins => g.won(),
            Self::Losses => !g.won(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HistorySort {
    NewestFirst,
    GameMode,
}

pub(super) fn visible_indices(games: &[Game], filter: Filter, sort: HistorySort) -> Vec<usize> {
    let mut indices: Vec<_> = (0..games.len())
        .filter(|&i| filter.includes(&games[i]))
        .collect();
    if sort == HistorySort::GameMode {
        indices.sort_by_key(|&i| (games[i].mode_label(), games[i].mode));
    }
    indices
}

fn ago(game: &Game, now: i64) -> String {
    let minutes = (now - game.start - i64::from(game.duration)) / 60;
    match minutes {
        ..=0 => "Just now".into(),
        1..60 => format!("{minutes}m ago"),
        60..1440 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
    }
}

fn form(games: &[Game]) -> Div {
    let n = games.len();
    let wins = games.iter().filter(|g| g.won()).count();
    let rate = 100. * wins as f32 / n as f32;
    column()
        .gap(px(10.))
        .child(
            row()
                .gap(px(7.))
                .child(text(format!("Last {n}"), 14., MUTED))
                .child(text(format!("{wins}W"), 14., WIN).font_weight(FontWeight::SEMIBOLD))
                .child(text(format!("{}L", n - wins), 14., LOSS).font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1())
                .child(text(format!("{rate:.0}% win rate"), 14., TEXT)),
        )
        .child(
            row().gap(px(4.)).children(
                games
                    .iter()
                    .rev()
                    .map(|g| div().flex_1().rounded(px(2.)).h(px(6.)).bg(rgb(g.tint()))),
            ),
        )
}

fn segments() -> Div {
    row().bg(rgb(BG)).rounded(px(6.)).p(px(3.)).gap(px(1.))
}

fn segment(title: &'static str, active: bool) -> Stateful<Div> {
    row()
        .id(title)
        .justify_center()
        .h(px(23.))
        .rounded(px(4.))
        .cursor_pointer()
        .when(active, |r| r.bg(rgb(0x393939)))
        .when(!active, |r| r.hover(|s| s.bg(rgb(0x252525))))
        .child(
            text(title, 13., if active { TEXT } else { MUTED }).font_weight(FontWeight::SEMIBOLD),
        )
}

impl Tracker {
    pub(super) fn scroll_history_to_top(&mut self) {
        self.history_glide = None;
        self.history_scroll
            .scroll_to_item_strict(0, ScrollStrategy::Top);
    }

    pub(super) fn history(&self, feed: &Feed, compact: bool, cx: &mut Context<Self>) -> Div {
        let games = &feed.book.games;
        let now = Local::now().timestamp();
        let pad = if compact { 14. } else { 20. };
        let filter = segments().children(
            [
                (Filter::All, "All"),
                (Filter::Wins, "W"),
                (Filter::Losses, "L"),
            ]
            .into_iter()
            .map(|(filter, title)| {
                segment(title, filter == self.filter)
                    .w(px(if filter == Filter::All { 33. } else { 27. }))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.filter = filter;
                        v.scroll_history_to_top();
                        cx.notify();
                    }))
            }),
        );
        let sort = segments().children(
            [
                (HistorySort::NewestFirst, "Newest first"),
                (HistorySort::GameMode, "Game mode"),
            ]
            .into_iter()
            .map(|(sort, title)| {
                segment(title, sort == self.history_sort)
                    .flex_1()
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.history_sort = sort;
                        v.scroll_history_to_top();
                        cx.notify();
                    }))
            }),
        );
        let indices = visible_indices(games, self.filter, self.history_sort);
        let empty = indices.is_empty() && !games.is_empty();
        let list = uniform_list(
            "matches",
            indices.len(),
            cx.processor(move |view, range: Range<usize>, _, cx| {
                let feed = view.feed.as_ref().unwrap();
                range
                    .map(|i| {
                        Self::history_row(&feed.book.games[indices[i]], feed.selected, now, cx)
                    })
                    .collect()
            }),
        )
        .track_scroll(self.history_scroll.clone())
        .flex_1()
        .min_h_0()
        .px(px(pad - 6.))
        .pb(px(16.) - ROW_GAP);

        column()
            .flex_none()
            .w(px(if compact { 302. } else { 350. }))
            .h_full()
            .bg(rgb(0x161616))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                column()
                    .gap(px(17.))
                    .px(px(pad))
                    .py(px(21.))
                    .flex_none()
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Match history", 22.))
                            .child(filter),
                    )
                    .child(sort)
                    .when(!games.is_empty(), |c| {
                        c.child(form(&games[..games.len().min(20)]))
                    }),
            )
            .when(empty, |c| {
                c.child(text("No matches in this filter.", 15., MUTED).mx_auto())
            })
            .child(list)
    }

    pub(super) fn reveal_history_row(&self, index: usize) {
        let top = (ROW_HEIGHT + ROW_GAP) * index;
        let scroll = self.history_scroll.0.borrow();
        let handle = &scroll.base_handle;
        let mut offset = handle.offset();
        let height = handle.bounds().size.height;
        if top < -offset.y {
            offset.y = -top;
        } else if top + ROW_HEIGHT > height - offset.y {
            offset.y = height - top - ROW_HEIGHT;
        }
        handle.set_offset(offset);
    }

    fn history_row(game: &Game, selected: Option<u64>, now: i64, cx: &Context<Self>) -> Div {
        let id = game.id;
        let selected = selected == Some(id);
        let mode = match game.mode_name() {
            Some(name) => SharedString::from(name),
            None => format!("Deadlock #{}", game.mode).into(),
        };
        let card = row()
            .id(("game", id))
            .relative()
            .w_full()
            .flex_none()
            .overflow_hidden()
            .h(ROW_HEIGHT)
            .cursor_pointer()
            .rounded(px(8.))
            .gap(px(13.))
            .bg(rgb(if selected { 0x2e2c28 } else { 0x202020 }))
            .border_1()
            .border_color(rgb(if selected { 0x938267 } else { 0x292929 }))
            .when(!selected, |r| r.hover(|s| s.bg(rgb(0x2a2a2a))))
            .child(
                div()
                    .relative()
                    .w(px(62.))
                    .h_full()
                    .flex_none()
                    .overflow_hidden()
                    .bg(rgb(if game.won() { 0x283730 } else { 0x3c2c2b }))
                    .child(
                        portrait(game.me.hero, false)
                            .absolute()
                            .w(px(64.))
                            .h(px(87.))
                            .top(px(2.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(px(3.))
                            .bg(rgb(game.tint())),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        text(hero_name(game.me.hero), 17., TEXT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                    .child(
                        row()
                            .gap(px(7.))
                            .child(text(game.outcome(), 14., game.tint()))
                            .child(text(duration(game.duration), 13., MUTED)),
                    )
                    .child(text(mode, 12., MUTED).truncate()),
            )
            .child(
                column()
                    .items_end()
                    .pr(px(13.))
                    .gap(px(5.))
                    .child(text(game.kda(), 16., TEXT).font_weight(FontWeight::SEMIBOLD))
                    .child(text(ago(game, now), 13., MUTED)),
            )
            .on_click(cx.listener(move |v, _, _, cx| {
                v.feed.as_mut().unwrap().select(id);
                v.copied = None;
                v.details_glide = None;
                v.details_scroll.set_offset(Point::default());
                cx.notify();
            }));
        div().w_full().pb(ROW_GAP).child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, HistorySort, visible_indices};
    use crate::model::{Game, Player, Team};

    fn game(mode: u32, winner: Team) -> Game {
        Game {
            id: 1,
            start: 0,
            duration: 0,
            mode,
            winner,
            me: Player {
                account: 1,
                hero: 1,
                team: Team::Amber,
                kills: 0,
                deaths: 0,
                assists: 0,
                souls: 0,
                last_hits: 0,
                damage: None,
                healing: None,
            },
            roster: None,
        }
    }

    #[test]
    fn mode_order_groups_unknown_ids_and_keeps_book_order_within_each_mode() {
        let games = [4, 12, 1, 2, 4, 12, 1].map(|mode| game(mode, Team::Amber));
        assert_eq!(
            visible_indices(&games, Filter::All, HistorySort::GameMode),
            [3, 1, 5, 2, 6, 0, 4]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, HistorySort::NewestFirst),
            [0, 1, 2, 3, 4, 5, 6]
        );
    }

    #[test]
    fn both_orders_respect_the_result_filter() {
        let games = [
            game(4, Team::Amber),
            game(4, Team::Sapphire),
            game(1, Team::Sapphire),
            game(1, Team::Amber),
        ];
        assert_eq!(
            visible_indices(&games, Filter::Wins, HistorySort::GameMode),
            [3, 0]
        );
        assert_eq!(
            visible_indices(&games, Filter::Wins, HistorySort::NewestFirst),
            [0, 3]
        );
        assert_eq!(
            visible_indices(&games, Filter::Losses, HistorySort::GameMode),
            [2, 1]
        );
        assert_eq!(
            visible_indices(&games, Filter::Losses, HistorySort::NewestFirst),
            [1, 2]
        );
    }
}
