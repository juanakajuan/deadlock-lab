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
    pub(super) fn includes(self, g: &Game) -> bool {
        match self {
            Self::All => true,
            Self::Wins => g.won(),
            Self::Losses => !g.won(),
        }
    }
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

impl Tracker {
    pub(super) fn history(&self, feed: &Feed, compact: bool, cx: &mut Context<Self>) -> Div {
        let games = &feed.book.games;
        let now = Local::now().timestamp();
        let pad = if compact { 14. } else { 20. };
        let filter = row()
            .bg(rgb(BG))
            .rounded(px(6.))
            .p(px(3.))
            .gap(px(1.))
            .children(
                [
                    (Filter::All, "All"),
                    (Filter::Wins, "W"),
                    (Filter::Losses, "L"),
                ]
                .into_iter()
                .map(|(filter, title)| {
                    let active = filter == self.filter;
                    row()
                        .id(title)
                        .justify_center()
                        .h(px(23.))
                        .w(px(if filter == Filter::All { 33. } else { 27. }))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .when(active, |r| r.bg(rgb(0x393939)))
                        .when(!active, |r| r.hover(|s| s.bg(rgb(0x252525))))
                        .child(
                            text(title, 13., if active { TEXT } else { MUTED })
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.filter = filter;
                            v.history_glide = None;
                            v.history_scroll
                                .scroll_to_item_strict(0, ScrollStrategy::Top);
                            cx.notify();
                        }))
                }),
            );
        let indices = games
            .iter()
            .enumerate()
            .filter_map(|(i, game)| self.filter.includes(game).then_some(i))
            .collect::<Vec<_>>();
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
                    .gap(px(5.))
                    .child(
                        row()
                            .min_w_0()
                            .gap(px(6.))
                            .child(
                                text(hero_name(game.me.hero), 17., TEXT)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .min_w_0()
                                    .truncate(),
                            )
                            .when_some(game.me.award, |r, award| r.child(badge(award.label()))),
                    )
                    .child(
                        row()
                            .gap(px(7.))
                            .child(text(game.outcome(), 14., game.tint()))
                            .child(text(duration(game.duration), 13., MUTED)),
                    ),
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
