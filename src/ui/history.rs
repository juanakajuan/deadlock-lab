use super::*;
use chrono::Local;
use std::ops::Range;

const ROW_HEIGHT: Pixels = px(74.);
const ROW_GAP: Pixels = px(7.);
const LIST_TOP_PADDING: Pixels = px(12.);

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
            Self::Wins => g.result() == Outcome::Win,
            Self::Losses => g.result() == Outcome::Loss,
        }
    }
}

pub(super) fn visible_indices(
    games: &[Game],
    filter: Filter,
    mode: Option<GameMode>,
) -> Vec<usize> {
    games
        .iter()
        .enumerate()
        .filter(|(_, game)| filter.includes(game) && mode.is_none_or(|m| game.game_mode() == m))
        .map(|(i, _)| i)
        .collect()
}

fn mode_options(games: &[Game]) -> impl Iterator<Item = Option<GameMode>> {
    let unknown = games
        .iter()
        .map(Game::game_mode)
        .filter(|mode| matches!(mode, GameMode::Other(_)))
        .collect::<std::collections::BTreeSet<_>>();
    std::iter::once(None).chain(GameMode::KNOWN.into_iter().chain(unknown).map(Some))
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HeroSummary {
    hero: u32,
    wins: usize,
    games: usize,
}

impl HeroSummary {
    fn win_rate(self) -> f32 {
        if self.games == 0 {
            0.
        } else {
            100. * self.wins as f32 / self.games as f32
        }
    }
}

fn top_heroes(games: &[Game], mode: Option<GameMode>, limit: usize) -> Vec<HeroSummary> {
    let mut totals: HashMap<u32, (usize, usize)> = HashMap::new();
    for game in games
        .iter()
        .filter(|g| mode.is_none_or(|m| g.game_mode() == m))
    {
        let win = match game.result() {
            Outcome::Win => true,
            Outcome::Loss => false,
            _ => continue,
        };
        let entry = totals.entry(game.me.hero).or_insert((0, 0));
        entry.0 += usize::from(win);
        entry.1 += 1;
    }
    let mut summaries: Vec<HeroSummary> = totals
        .into_iter()
        .map(|(hero, (wins, games))| HeroSummary { hero, wins, games })
        .collect();
    summaries.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| b.wins.cmp(&a.wins))
            .then_with(|| a.hero.cmp(&b.hero))
    });
    summaries.truncate(limit);
    summaries
}

fn top_heroes_panel(heroes: &[HeroSummary]) -> Div {
    column()
        .gap(px(6.))
        .child(label("TOP HEROES"))
        .child(column().gap(px(4.)).children(heroes.iter().map(|&hero| {
            let rate_color = if hero.wins * 2 >= hero.games {
                WIN
            } else {
                LOSS
            };
            row()
                .w_full()
                .min_w_0()
                .h(px(30.))
                .px(px(8.))
                .gap(px(8.))
                .rounded(px(RADIUS_SM))
                .bg(rgb(BG))
                .border_1()
                .border_color(rgb(BORDER_SUBTLE))
                .child(
                    portrait(hero.hero, true)
                        .size(px(22.))
                        .rounded(px(RADIUS_XS))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    ellipsis(hero_name(hero.hero), 13., TEXT)
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1(),
                )
                .child(
                    text(
                        format!("{}–{}", hero.wins, hero.games - hero.wins),
                        12.,
                        MUTED,
                    )
                    .flex_none(),
                )
                .child(
                    text(format!("{:.0}%", hero.win_rate()), 13., rate_color)
                        .font_weight(FontWeight::SEMIBOLD)
                        .w(px(34.))
                        .text_right()
                        .flex_none(),
                )
        })))
}

fn form(games: &[&Game]) -> Div {
    let n = games.len();
    if n == 0 {
        return column();
    }
    let wins = games.iter().filter(|g| g.result() == Outcome::Win).count();
    let rate = 100. * wins as f32 / n as f32;
    column()
        .gap(px(8.))
        .child(
            row()
                .gap(px(7.))
                .child(text(format!("Last {n}"), 13., MUTED))
                .child(text(format!("{wins}W"), 13., WIN).font_weight(FontWeight::SEMIBOLD))
                .child(text(format!("{}L", n - wins), 13., LOSS).font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1())
                .child(text(format!("{rate:.0}% win rate"), 13., TEXT)),
        )
        .child(row().gap(px(3.)).children(games.iter().rev().map(|g| {
            div()
                .flex_1()
                .max_w(px(14.))
                .rounded(px(2.))
                .h(px(5.))
                .bg(rgb(g.tint()))
        })))
}

pub(super) fn segments() -> Div {
    row()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .rounded(px(RADIUS_SM))
        .p(px(2.))
        .gap(px(2.))
}

pub(super) fn segment(title: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    let title = title.into();
    row()
        .id(title.clone())
        .justify_center()
        .h(px(24.))
        .rounded(px(RADIUS_XS))
        .cursor_pointer()
        .when(active, |r| r.bg(rgb(SURFACE_ACTIVE)))
        .when(!active, |r| r.hover(|s| s.bg(rgb(SURFACE_HOVER))))
        .child(
            text(title, 12., if active { TEXT } else { MUTED }).font_weight(FontWeight::SEMIBOLD),
        )
}

impl Tracker {
    pub(super) fn align_selection(&mut self) {
        let Some(feed) = &mut self.feed else { return };
        let visible = visible_indices(&feed.book.games, self.filter, self.mode_filter);
        if let Some(&first) = visible.first()
            && !visible
                .iter()
                .any(|&i| Some(feed.book.games[i].id) == feed.selected)
        {
            feed.select(feed.book.games[first].id);
            self.reset_details();
        }
    }

    pub(super) fn scroll_history_to_top(&mut self) {
        self.history_glide = None;
        self.history_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(Point::default());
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
                    .px(px(if filter == Filter::All { 9. } else { 8. }))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.filter = filter;
                        v.align_selection();
                        v.scroll_history_to_top();
                        cx.notify();
                    }))
            }),
        );
        let mode_list: Vec<Option<GameMode>> = mode_options(games).collect();
        let wraps = mode_list.len() > 4;
        let mode_pad = px(if compact { 5. } else { 7. });
        let modes = segments()
            .when(wraps, |r| r.flex_wrap())
            .children(mode_list.into_iter().map(|mode| {
                let title = mode.map(mode_label).unwrap_or_else(|| "All modes".into());
                segment(title, mode == self.mode_filter)
                    .px(mode_pad)
                    .flex_shrink_0()
                    .when(!wraps, |s| s.flex_grow())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.mode_filter = mode;
                        v.align_selection();
                        v.scroll_history_to_top();
                        cx.notify();
                    }))
            }));
        let mode_games: Vec<&Game> = games
            .iter()
            .filter(|g| self.mode_filter.is_none_or(|m| g.game_mode() == m))
            .filter(|g| matches!(g.result(), Outcome::Win | Outcome::Loss))
            .take(20)
            .collect();
        let heroes = top_heroes(games, self.mode_filter, 3);
        let indices = visible_indices(games, self.filter, self.mode_filter);
        let empty = indices.is_empty() && !games.is_empty();
        let content = if empty {
            column()
                .flex_1()
                .items_center()
                .justify_center()
                .px(px(pad))
                .gap(px(12.))
                .child(text("No matches in this filter.", 14., MUTED))
                .child(
                    button("clear-filters", ButtonKind::Secondary)
                        .h(px(30.))
                        .px(px(12.))
                        .child(text("Clear filters", 13., TEXT).font_weight(FontWeight::SEMIBOLD))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.filter = Filter::All;
                            v.mode_filter = None;
                            v.scroll_history_to_top();
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else {
            uniform_list(
                "matches",
                indices.len(),
                cx.processor(move |view, range: Range<usize>, _, cx| {
                    let feed = view.feed.as_ref().unwrap();
                    range
                        .map(|i| {
                            Self::history_row(
                                &feed.book.games[indices[i]],
                                feed.selected,
                                compact,
                                now,
                                cx,
                            )
                        })
                        .collect()
                }),
            )
            .track_scroll(self.history_scroll.clone())
            .flex_1()
            .min_h_0()
            .pl(px(pad))
            .pr(px(pad))
            .pt(LIST_TOP_PADDING)
            .pb(px(16.) - ROW_GAP)
            .into_any_element()
        };

        column()
            .flex_none()
            .w(px(if compact { 308. } else { 344. }))
            .h_full()
            .bg(rgb(CHROME))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                column()
                    .gap(px(14.))
                    .px(px(pad))
                    .pt(px(20.))
                    .pb(px(14.))
                    .border_b_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex_none()
                    .child(
                        row()
                            .justify_between()
                            .gap(px(8.))
                            .child(heading("Match history", 22.))
                            .child(filter),
                    )
                    .child(modes)
                    .when(!mode_games.is_empty(), |c| c.child(form(&mode_games)))
                    .when(!heroes.is_empty(), |c| c.child(top_heroes_panel(&heroes))),
            )
            .child(content)
    }

    pub(super) fn reveal_history_row(&self, index: usize) {
        let step = ROW_HEIGHT + ROW_GAP;
        let top = step * index;
        let bottom = LIST_TOP_PADDING + top + step;
        let scroll = self.history_scroll.0.borrow();
        let handle = &scroll.base_handle;
        let height = handle.bounds().size.height;
        if height <= px(0.) {
            return;
        }
        let mut offset = handle.offset();
        if top < -offset.y {
            offset.y = -top;
        } else if bottom > height - offset.y {
            offset.y = (height - bottom).min(px(0.));
        }
        handle.set_offset(offset);
    }

    fn history_row(
        game: &Game,
        selected: Option<u64>,
        compact: bool,
        now: i64,
        cx: &Context<Self>,
    ) -> Div {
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
            .rounded(px(RADIUS_MD))
            .gap(px(if compact { 10. } else { 12. }))
            .bg(rgb(if selected { GOLD_SURFACE } else { SURFACE }))
            .border_1()
            .border_color(rgb(if selected { GOLD_BORDER } else { BORDER_SUBTLE }))
            .when(!selected, |r| {
                r.hover(|s| s.bg(rgb(SURFACE_HOVER)).border_color(rgb(BORDER_STRONG)))
            })
            .child(
                portrait(game.me.hero, false)
                    .w(px(if compact { 56. } else { 62. }))
                    .h_full()
                    .rounded_l(px(RADIUS_MD - 1.))
                    .object_fit(ObjectFit::Contain)
                    .bg(rgb(match game.result() {
                        Outcome::Win => WIN_BG,
                        Outcome::Loss => LOSS_BG,
                        _ => SURFACE,
                    })),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        row().min_w_0().child(
                            ellipsis(
                                hero_name(game.me.hero),
                                if compact { 15. } else { 16. },
                                TEXT,
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        ),
                    )
                    .child(
                        row()
                            .min_w_0()
                            .overflow_hidden()
                            .gap(px(6.))
                            .child(
                                text(game.outcome(), 13., game.tint())
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(text(duration(game.duration), 13., MUTED)),
                    )
                    .child(
                        row()
                            .min_w_0()
                            .gap(px(6.))
                            .child(ellipsis(mode_label(game.game_mode()), 12., MUTED))
                            .when_some(game.me.award, |r, award| r.child(award_badge(award))),
                    ),
            )
            .child(
                column()
                    .flex_none()
                    .items_end()
                    .pr(px(if compact { 10. } else { 12. }))
                    .gap(px(4.))
                    .child(
                        text(game.kda(), if compact { 14. } else { 15. }, TEXT)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(text(ago(game, now), 12., MUTED)),
            )
            .on_click(cx.listener(move |v, _, _, cx| {
                v.feed.as_mut().unwrap().select(id);
                v.reset_details();
                cx.notify();
            }));
        div().w_full().pb(ROW_GAP).child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, HeroSummary, mode_options, top_heroes, visible_indices};
    use crate::model::{Game, GameMode, Outcome, Player, Team};

    fn game(mode: u32, match_mode: Option<u32>, winner: Team) -> Game {
        Game {
            id: 1,
            start: 0,
            duration: 0,
            mode,
            match_mode,
            winner,
            me: Player {
                account: 1,
                outcome: None,
                hero: 1,
                team: Team::Amber,
                kills: 0,
                deaths: 0,
                assists: 0,
                souls: 0,
                last_hits: 0,
                damage: None,
                healing: None,
                level: None,
                denies: None,
                damage_taken: None,
                boss_damage: None,
                award: None,
            },
            roster: None,
            details_checked: false,
        }
    }

    #[test]
    fn unscored_players_count_as_neither_wins_nor_losses() {
        let mut unscored = game(1, None, Team::Amber);
        unscored.me.outcome = Some(crate::model::Outcome::NotScored);
        let games = [unscored];
        assert!(visible_indices(&games, Filter::Wins, None).is_empty());
        assert!(visible_indices(&games, Filter::Losses, None).is_empty());
    }

    #[test]
    fn mode_filter_distinguishes_ranked_standard_street_brawl_and_unknown_ids() {
        let games = [
            game(4, None, Team::Amber),
            game(12, None, Team::Amber),
            game(1, Some(1), Team::Amber),
            game(1, Some(4), Team::Amber),
            game(2, Some(4), Team::Amber),
            game(1, None, Team::Amber),
            game(4, Some(4), Team::Amber),
            game(12, None, Team::Amber),
        ];
        assert_eq!(
            mode_options(&games).collect::<Vec<_>>(),
            [
                None,
                Some(GameMode::Standard),
                Some(GameMode::Ranked),
                Some(GameMode::StreetBrawl),
                Some(GameMode::Other(2)),
                Some(GameMode::Other(12)),
            ]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, None),
            [0, 1, 2, 3, 4, 5, 6, 7]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, Some(GameMode::Standard)),
            [2, 5]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, Some(GameMode::Ranked)),
            [3]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, Some(GameMode::StreetBrawl)),
            [0, 6]
        );
        assert_eq!(
            visible_indices(&games, Filter::All, Some(GameMode::Other(12))),
            [1, 7]
        );
    }

    #[test]
    fn result_and_mode_filters_intersect() {
        let games = [
            game(4, None, Team::Amber),
            game(4, Some(4), Team::Sapphire),
            game(1, Some(4), Team::Amber),
            game(1, Some(4), Team::Sapphire),
            game(1, Some(1), Team::Sapphire),
            game(1, None, Team::Amber),
        ];
        assert_eq!(visible_indices(&games, Filter::Wins, None), [0, 2, 5]);
        assert_eq!(visible_indices(&games, Filter::Losses, None), [1, 3, 4]);
        assert_eq!(
            visible_indices(&games, Filter::Wins, Some(GameMode::Ranked)),
            [2]
        );
        assert_eq!(
            visible_indices(&games, Filter::Losses, Some(GameMode::Ranked)),
            [3]
        );
        assert_eq!(
            visible_indices(&games, Filter::Wins, Some(GameMode::Standard)),
            [5]
        );
        assert_eq!(
            visible_indices(&games, Filter::Losses, Some(GameMode::Standard)),
            [4]
        );
        assert_eq!(
            visible_indices(&games, Filter::Losses, Some(GameMode::StreetBrawl)),
            [1]
        );
    }

    #[test]
    fn empty_history_and_empty_intersections_have_no_visible_rows() {
        assert_eq!(
            mode_options(&[]).collect::<Vec<_>>(),
            [
                None,
                Some(GameMode::Standard),
                Some(GameMode::Ranked),
                Some(GameMode::StreetBrawl),
            ]
        );
        assert!(visible_indices(&[], Filter::All, None).is_empty());
        let games = [
            game(4, None, Team::Amber),
            game(1, Some(4), Team::Sapphire),
            game(1, Some(1), Team::Amber),
        ];
        assert!(visible_indices(&games, Filter::Wins, Some(GameMode::Ranked)).is_empty());
    }

    fn hero_game(
        hero: u32,
        mode: u32,
        match_mode: Option<u32>,
        winner: Team,
        outcome: Option<Outcome>,
    ) -> Game {
        let mut g = game(mode, match_mode, winner);
        g.me.hero = hero;
        g.me.outcome = outcome;
        g
    }

    #[test]
    fn top_heroes_ranks_by_games_then_wins_then_hero_id_and_respects_limit() {
        let games = [
            hero_game(10, 1, None, Team::Amber, None),
            hero_game(10, 1, None, Team::Sapphire, None),
            hero_game(10, 1, None, Team::Amber, None),
            hero_game(5, 1, None, Team::Amber, None),
            hero_game(5, 1, None, Team::Amber, None),
            hero_game(2, 1, None, Team::Amber, None),
            hero_game(2, 1, None, Team::Amber, None),
            hero_game(8, 1, None, Team::Amber, None),
            hero_game(8, 1, None, Team::Sapphire, None),
            hero_game(1, 1, None, Team::Amber, None),
        ];
        assert_eq!(
            top_heroes(&games, None, 3),
            vec![
                HeroSummary {
                    hero: 10,
                    wins: 2,
                    games: 3,
                },
                HeroSummary {
                    hero: 2,
                    wins: 2,
                    games: 2,
                },
                HeroSummary {
                    hero: 5,
                    wins: 2,
                    games: 2,
                },
            ]
        );
        let fewer = [
            hero_game(7, 1, None, Team::Amber, None),
            hero_game(3, 1, None, Team::Sapphire, None),
        ];
        assert_eq!(
            top_heroes(&fewer, None, 3),
            vec![
                HeroSummary {
                    hero: 7,
                    wins: 1,
                    games: 1,
                },
                HeroSummary {
                    hero: 3,
                    wins: 0,
                    games: 1,
                },
            ]
        );
        assert!(top_heroes(&[], None, 3).is_empty());
    }

    #[test]
    fn top_heroes_filters_by_mode_and_aggregates_all_loaded_games() {
        let mut games = Vec::new();
        for _ in 0..25 {
            games.push(hero_game(1, 1, Some(1), Team::Amber, None));
        }
        games.push(hero_game(2, 1, Some(4), Team::Amber, None));
        games.push(hero_game(2, 1, Some(4), Team::Sapphire, None));
        games.push(hero_game(3, 1, Some(4), Team::Amber, None));
        games.push(hero_game(4, 4, None, Team::Sapphire, None));
        games.push(hero_game(4, 4, Some(4), Team::Amber, None));

        assert_eq!(
            top_heroes(&games, None, 3),
            vec![
                HeroSummary {
                    hero: 1,
                    wins: 25,
                    games: 25,
                },
                HeroSummary {
                    hero: 2,
                    wins: 1,
                    games: 2,
                },
                HeroSummary {
                    hero: 4,
                    wins: 1,
                    games: 2,
                },
            ]
        );
        assert_eq!(
            top_heroes(&games, Some(GameMode::Standard), 3),
            vec![HeroSummary {
                hero: 1,
                wins: 25,
                games: 25,
            }]
        );
        assert_eq!(
            top_heroes(&games, Some(GameMode::Ranked), 3),
            vec![
                HeroSummary {
                    hero: 2,
                    wins: 1,
                    games: 2,
                },
                HeroSummary {
                    hero: 3,
                    wins: 1,
                    games: 1,
                },
            ]
        );
        assert_eq!(
            top_heroes(&games, Some(GameMode::StreetBrawl), 3),
            vec![HeroSummary {
                hero: 4,
                wins: 1,
                games: 2,
            }]
        );
    }

    #[test]
    fn top_heroes_excludes_unscored_outcomes() {
        let games = [
            hero_game(1, 1, None, Team::Amber, None),
            hero_game(1, 1, None, Team::Amber, Some(Outcome::NotScored)),
            hero_game(1, 1, None, Team::Sapphire, Some(Outcome::Penalized)),
            hero_game(1, 1, None, Team::Amber, Some(Outcome::PartyPenalty)),
            hero_game(2, 1, None, Team::Amber, Some(Outcome::NotScored)),
            hero_game(3, 1, None, Team::Sapphire, Some(Outcome::Penalized)),
            hero_game(4, 1, None, Team::Amber, Some(Outcome::PartyPenalty)),
        ];
        assert_eq!(
            top_heroes(&games, None, 3),
            vec![HeroSummary {
                hero: 1,
                wins: 1,
                games: 1,
            }]
        );
    }

    #[test]
    fn hero_summary_win_rate_handles_zero_and_scored_games() {
        assert_eq!(
            HeroSummary {
                hero: 1,
                wins: 0,
                games: 0,
            }
            .win_rate(),
            0.
        );
        assert_eq!(
            HeroSummary {
                hero: 1,
                wins: 0,
                games: 4,
            }
            .win_rate(),
            0.
        );
        assert_eq!(
            HeroSummary {
                hero: 1,
                wins: 3,
                games: 4,
            }
            .win_rate(),
            75.
        );
        assert_eq!(
            HeroSummary {
                hero: 1,
                wins: 5,
                games: 5,
            }
            .win_rate(),
            100.
        );
    }
}
