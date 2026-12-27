use super::*;
use crate::performance;
use chrono::{DateTime, Local, NaiveDate};
use std::{ops::Range, rc::Rc};

const ROW_HEIGHT: f32 = 74.;
const ROW_GAP: f32 = 7.;
const LIST_TOP_PADDING: f32 = 6.;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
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

#[derive(Default)]
pub(super) struct HistoryFilters {
    result: Filter,
    pub(super) mode: Option<GameMode>,
    pub(super) hero: Option<u32>,
    pub(super) query: String,
    pub(super) focus: search::Focus,
}

impl HistoryFilters {
    fn in_scope(&self, game: &Game) -> bool {
        self.mode.is_none_or(|mode| game.game_mode() == mode)
            && self.hero.is_none_or(|hero| game.me.hero == hero)
    }

    pub(super) fn visible_indices(&self, games: &[Game]) -> impl Iterator<Item = usize> {
        let query = self
            .query
            .trim()
            .trim_start_matches('#')
            .trim_start()
            .to_ascii_lowercase();
        let by_id = query.bytes().all(|b| b.is_ascii_digit());
        games.iter().enumerate().filter_map(move |(i, game)| {
            if !self.in_scope(game) || !self.result.includes(game) {
                return None;
            }
            let matches = if query.is_empty() {
                true
            } else if by_id {
                game.id.to_string().contains(&query)
            } else {
                hero_name(game.me.hero)
                    .to_ascii_lowercase()
                    .contains(&query)
            };
            matches.then_some(i)
        })
    }

    fn recent<'a>(&self, games: &'a [Game]) -> Vec<&'a Game> {
        games
            .iter()
            .filter(|game| self.in_scope(game))
            .filter(|game| matches!(game.result(), Outcome::Win | Outcome::Loss))
            .take(20)
            .collect()
    }

    fn toggle_hero(&mut self, hero: u32) {
        self.hero = (self.hero != Some(hero)).then_some(hero);
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Session {
    wins: usize,
    losses: usize,
    seconds: u64,
    mvps: usize,
}

impl Session {
    fn today(games: &[Game], date: NaiveDate) -> Self {
        let mut session = Self::default();
        for game in games {
            let Some(start) = DateTime::from_timestamp(game.start, 0) else {
                continue;
            };
            if start.with_timezone(&Local).date_naive() != date {
                continue;
            }
            session.wins += usize::from(game.result() == Outcome::Win);
            session.losses += usize::from(game.result() == Outcome::Loss);
            session.seconds += u64::from(game.duration);
            session.mvps += usize::from(game.me.award == Some(Award::Mvp));
        }
        session
    }

    fn summary(&self) -> Div {
        let minutes = self.seconds / 60;
        let playtime = if minutes < 60 {
            format!("{minutes}m")
        } else {
            format!("{}h {:02}m", minutes / 60, minutes % 60)
        };
        row()
            .gap(dp(7.))
            .child(text("Today", 13., MUTED))
            .child(text(format!("{}W", self.wins), 13., WIN).font_weight(FontWeight::SEMIBOLD))
            .child(text(format!("{}L", self.losses), 13., LOSS).font_weight(FontWeight::SEMIBOLD))
            .child(div().flex_1())
            .child(text(playtime, 13., TEXT))
            .child(text(format!("{} MVP", self.mvps), 13., GOLD))
    }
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

fn top_heroes_panel(
    heroes: &[HeroSummary],
    selected: Option<u32>,
    compact: bool,
    cx: &Context<Tracker>,
) -> Div {
    column()
        .gap(dp(5.))
        .child(label("TOP HEROES"))
        .child(row().gap(dp(6.)).children(heroes.iter().map(|&hero| {
            let active = selected == Some(hero.hero);
            let rate_color = if hero.wins * 2 >= hero.games {
                WIN
            } else {
                LOSS
            };
            control(column().id(("top-hero", u64::from(hero.hero))))
                .flex_1()
                .min_w_0()
                .px(dp(if compact { 6. } else { 7. }))
                .py(dp(5.))
                .gap(dp(3.))
                .rounded(dp(RADIUS_SM))
                .bg(rgb(if active { GOLD_SURFACE } else { SURFACE }))
                .border_color(rgb(if active { GOLD_BORDER } else { BORDER_SUBTLE }))
                .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.filters.toggle_hero(hero.hero);
                    v.filters_changed(cx);
                }))
                .child(
                    row()
                        .min_w_0()
                        .gap(dp(5.))
                        .child(
                            portrait(hero.hero, true)
                                .size(dp(18.))
                                .rounded(dp(RADIUS_XS))
                                .object_fit(ObjectFit::Contain),
                        )
                        .child(
                            ellipsis(hero_name(hero.hero), 12., TEXT)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1(),
                        ),
                )
                .child(
                    row()
                        .min_w_0()
                        .gap(dp(4.))
                        .child(
                            text(
                                format!("{}–{}", hero.wins, hero.games - hero.wins),
                                12.,
                                MUTED,
                            )
                            .flex_none(),
                        )
                        .child(div().flex_1())
                        .child(
                            text(format!("{:.0}%", hero.win_rate()), 12., rate_color)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_none(),
                        ),
                )
        })))
}

fn match_count_label(visible: usize, total: usize) -> String {
    let noun = if total == 1 { "match" } else { "matches" };
    if visible == total {
        format!("{total} {noun}")
    } else {
        format!("{visible} of {total} {noun}")
    }
}

pub(super) struct SidebarCache {
    now: i64,
    session: Session,
    modes: Vec<Option<GameMode>>,
    recent: Vec<Outcome>,
    heroes: Vec<HeroSummary>,
    indices: Rc<Vec<usize>>,
}

impl SidebarCache {
    fn build(games: &[Game], filters: &HistoryFilters) -> Self {
        let now = Local::now();
        Self {
            session: Session::today(games, now.date_naive()),
            now: now.timestamp(),
            modes: mode_options(games).collect(),
            recent: filters
                .recent(games)
                .into_iter()
                .map(Game::result)
                .collect(),
            heroes: top_heroes(games, filters.mode, 3),
            indices: Rc::new(filters.visible_indices(games).collect()),
        }
    }
}

fn form(outcomes: &[Outcome]) -> Div {
    let n = outcomes.len();
    if n == 0 {
        return column();
    }
    let wins = outcomes.iter().filter(|&&o| o == Outcome::Win).count();
    let rate = 100. * wins as f32 / n as f32;
    column()
        .gap(dp(8.))
        .child(
            row()
                .gap(dp(7.))
                .child(text(format!("Last {n}"), 13., MUTED))
                .child(text(format!("{wins}W"), 13., WIN).font_weight(FontWeight::SEMIBOLD))
                .child(text(format!("{}L", n - wins), 13., LOSS).font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1())
                .child(text(format!("{rate:.0}% win rate"), 13., TEXT)),
        )
        .child(row().gap(dp(3.)).children(outcomes.iter().rev().map(|&o| {
            let tint = match o {
                Outcome::Win => WIN,
                Outcome::Loss => LOSS,
                _ => MUTED,
            };
            div()
                .flex_1()
                .max_w(dp(14.))
                .rounded(dp(2.))
                .h(dp(5.))
                .bg(rgb(tint))
        })))
}

pub(super) fn segments() -> Div {
    row()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .rounded(dp(RADIUS_SM))
        .p(dp(2.))
        .gap(dp(2.))
}

pub(super) fn segment(title: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    let title = title.into();
    control(row().id(title.clone()))
        .justify_center()
        .h(dp(24.))
        .rounded(dp(RADIUS_XS))
        .when(active, |r| r.bg(rgb(SURFACE_ACTIVE)))
        .when(!active, |r| r.hover(|s| s.bg(rgb(SURFACE_HOVER))))
        .child(
            text(title, 12., if active { TEXT } else { MUTED }).font_weight(FontWeight::SEMIBOLD),
        )
}

impl Tracker {
    pub(super) fn align_selection(&mut self, cx: &mut Context<Self>) -> Option<usize> {
        let feed = self.feed.as_mut()?;
        let games = &feed.book.games;
        let visible: Vec<_> = self.filters.visible_indices(games).collect();
        if let Some(index) = visible
            .iter()
            .position(|&i| Some(games[i].id) == feed.selected)
        {
            return Some(index);
        }
        feed.select(games[*visible.first()?].id);
        self.reset_details(cx);
        Some(0)
    }

    pub(super) fn filters_changed(&mut self, cx: &mut Context<Self>) {
        self.scroll_history_to_top(cx);
        if let Some(index) = self.align_selection(cx) {
            self.history_scroll
                .scroll_to_item(index, ScrollStrategy::Center);
        }
        cx.notify();
    }

    pub(super) fn scroll_history_to_top(&mut self, cx: &mut Context<Self>) {
        self.clear_glide(scroll::Pane::History, cx);
        self.history_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(Point::default());
    }

    pub(super) fn history(
        &self,
        feed: &Feed,
        compact: bool,
        height: Pixels,
        cache: &mut Option<SidebarCache>,
        cx: &mut Context<Self>,
    ) -> Div {
        let games = &feed.book.games;
        let data = cache.get_or_insert_with(|| SidebarCache::build(games, &self.filters));
        let now = data.now;
        let short = height < px(760.);
        let pad = if compact { 14. } else { 20. };
        let filter = segments().children(
            [
                (Filter::All, "All"),
                (Filter::Wins, "W"),
                (Filter::Losses, "L"),
            ]
            .into_iter()
            .map(|(filter, title)| {
                segment(title, filter == self.filters.result)
                    .px(dp(if filter == Filter::All { 9. } else { 8. }))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.filters.result = filter;
                        v.filters_changed(cx);
                    }))
            }),
        );
        let wraps = data.modes.len() > 4;
        let mode_pad = dp(if compact { 5. } else { 7. });
        let modes =
            segments()
                .when(wraps, |r| r.flex_wrap())
                .children(data.modes.iter().copied().map(|mode| {
                    let title = mode.map(mode_label).unwrap_or_else(|| "All modes".into());
                    segment(title, mode == self.filters.mode)
                        .px(mode_pad)
                        .flex_shrink_0()
                        .when(!wraps, |s| s.flex_grow())
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.filters.mode = mode;
                            v.filters_changed(cx);
                        }))
                }));
        let indices = Rc::clone(&data.indices);
        let visible_count = indices.len();
        let total_count = games.len();
        let empty = visible_count == 0 && (!games.is_empty() || !self.filters.query.is_empty());
        let content = if empty {
            column()
                .flex_1()
                .items_center()
                .justify_center()
                .px(dp(pad))
                .gap(dp(12.))
                .child(text(
                    if self.filters.query.trim().is_empty() {
                        "No matches for these filters."
                    } else {
                        "No matches for this search."
                    },
                    14.,
                    MUTED,
                ))
                .child(
                    button("clear-filters", ButtonKind::Secondary)
                        .h(dp(30.))
                        .px(dp(12.))
                        .child(text("Clear filters", 13., TEXT).font_weight(FontWeight::SEMIBOLD))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.filters = HistoryFilters::default();
                            v.filters_changed(cx);
                        })),
                )
                .into_any_element()
        } else {
            let count = indices.len();
            uniform_list(
                "matches",
                count,
                cx.processor(move |view, range: Range<usize>, _, cx| {
                    let feed = view.feed.as_ref().unwrap();
                    let rank = feed.book.ranks.get(&feed.account).copied();
                    range
                        .map(|i| {
                            let game = &feed.book.games[indices[i]];
                            let score =
                                performance::score_for(feed.averages.baselines(), game, rank)
                                    .map(|(_, _, score)| score.score);
                            Self::history_row(game, feed.selected, compact, now, score, cx)
                        })
                        .collect()
                }),
            )
            .track_scroll(self.history_scroll.clone())
            .flex_1()
            .min_h_0()
            .pl(dp(pad))
            .pr(dp(pad))
            .pt(dp(LIST_TOP_PADDING))
            .pb(dp(16. - ROW_GAP))
            .into_any_element()
        };

        column()
            .size_full()
            .bg(rgb(CHROME))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                column()
                    .gap(dp(if short { 7. } else { 10. }))
                    .px(dp(pad))
                    .pt(dp(if short { 10. } else { 14. }))
                    .pb(dp(if short { 8. } else { 10. }))
                    .border_b_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex_none()
                    .child(heading("Match history", 22.))
                    .when(!games.is_empty(), |c| {
                        c.child(
                            column()
                                .px(dp(10.))
                                .py(dp(if short { 7. } else { 9. }))
                                .gap(dp(if short { 6. } else { 8. }))
                                .rounded(dp(RADIUS_SM))
                                .bg(rgb(SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE))
                                .child(data.session.summary())
                                .when(!data.recent.is_empty(), |card| {
                                    card.child(div().w_full().h(dp(1.)).bg(rgb(BORDER_SUBTLE)))
                                        .child(form(&data.recent))
                                }),
                        )
                    })
                    .when(!data.heroes.is_empty(), |c| {
                        c.child(top_heroes_panel(
                            &data.heroes,
                            self.filters.hero,
                            compact,
                            cx,
                        ))
                    }),
            )
            .child(
                column()
                    .gap(dp(if short { 6. } else { 7. }))
                    .px(dp(pad))
                    .pt(dp(if short { 8. } else { 10. }))
                    .pb(dp(if short { 8. } else { 10. }))
                    .border_b_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex_none()
                    .child(
                        row()
                            .justify_between()
                            .gap(dp(8.))
                            .child(
                                text(match_count_label(visible_count, total_count), 12., MUTED)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(filter),
                    )
                    .child(modes)
                    .child(self.search_controls(cx)),
            )
            .child(content)
    }

    pub(super) fn reveal_history_row(&self, index: usize, rem: Pixels) {
        let step = dp(ROW_HEIGHT + ROW_GAP).to_pixels(rem);
        let top = step * index;
        let bottom = dp(LIST_TOP_PADDING).to_pixels(rem) + top + step;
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
        score: Option<f64>,
        cx: &Context<Self>,
    ) -> Div {
        let id = game.id;
        let selected = selected == Some(id);
        let score = score.map_or_else(|| "—".into(), |score| format!("{score:.0}"));
        let card = row()
            .id(("game", id))
            .relative()
            .w_full()
            .flex_none()
            .overflow_hidden()
            .h(dp(ROW_HEIGHT))
            .cursor_pointer()
            .rounded(dp(RADIUS_MD))
            .gap(dp(if compact { 10. } else { 12. }))
            .bg(rgb(if selected { GOLD_SURFACE } else { SURFACE }))
            .border_1()
            .border_color(rgb(if selected { GOLD_BORDER } else { BORDER_SUBTLE }))
            .when(!selected, |r| {
                r.hover(|s| s.bg(rgb(SURFACE_HOVER)).border_color(rgb(BORDER_STRONG)))
            })
            .child(
                portrait(game.me.hero, false)
                    .w(dp(if compact { 56. } else { 62. }))
                    .h_full()
                    .rounded_l(dp(RADIUS_MD - 1.))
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
                    .gap(dp(2.))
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
                            .gap(dp(6.))
                            .child(
                                text(game.outcome(), 13., game.tint())
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(text(duration(game.duration), 13., MUTED)),
                    )
                    .child(
                        row()
                            .min_w_0()
                            .gap(dp(6.))
                            .child(ellipsis(mode_label(game.game_mode()), 12., MUTED))
                            .when_some(game.me.award, |r, award| r.child(award_badge(award))),
                    ),
            )
            .child(
                column()
                    .flex_none()
                    .items_end()
                    .pr(dp(if compact { 10. } else { 12. }))
                    .gap(dp(2.))
                    .child(
                        row().gap(dp(4.)).child(label("SCORE")).child(
                            text(score, if compact { 14. } else { 15. }, TEXT)
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                    )
                    .child(text(game.kda(), 13., TEXT_SECONDARY))
                    .child(text(ago(game, now), 12., MUTED)),
            )
            .on_click(cx.listener(move |v, _, _, cx| {
                v.feed.as_mut().unwrap().select(id);
                if v.detail == Detail::Heroes {
                    v.detail = Detail::Scoreboard;
                }
                v.reset_details(cx);
                cx.notify();
            }));
        div().w_full().pb(dp(ROW_GAP)).child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Filter, HeroSummary, HistoryFilters, Session, match_count_label, mode_options, top_heroes,
    };
    use crate::model::{Award, Game, GameMode, Outcome, Player, Team};
    use chrono::{Local, TimeZone};

    fn visible_indices(games: &[Game], result: Filter, mode: Option<GameMode>) -> Vec<usize> {
        HistoryFilters {
            result,
            mode,
            ..Default::default()
        }
        .visible_indices(games)
        .collect()
    }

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
                items: None,
            },
            roster: None,
            timeline: None,
            details_checked: false,
            ranked_badge: None,
            ranked_delta: None,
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
    fn hero_toggle_and_search_narrow_the_same_mode_and_result() {
        let mut games = [
            hero_game(4, 1, Some(4), Team::Amber, None),
            hero_game(4, 1, Some(4), Team::Amber, None),
            hero_game(4, 1, None, Team::Amber, None),
            hero_game(4, 1, Some(4), Team::Sapphire, None),
            hero_game(6, 1, Some(4), Team::Amber, None),
        ];
        games[0].id = 987654;
        let mut filters = HistoryFilters {
            result: Filter::Wins,
            mode: Some(GameMode::Ranked),
            ..Default::default()
        };
        filters.toggle_hero(4);
        assert!(filters.visible_indices(&games).eq([0, 1]));
        filters.query = "  dy GEI  ".into();
        assert!(filters.visible_indices(&games).eq([0, 1]));
        filters.query = "#876".into();
        assert!(filters.visible_indices(&games).eq([0]));
        filters.query = "987654".into();
        assert!(filters.visible_indices(&games).eq([0]));
        filters.query = "abrams".into();
        assert!(filters.visible_indices(&games).next().is_none());
        filters.toggle_hero(4);
        assert!(filters.visible_indices(&games).eq([4]));
        assert!(HistoryFilters::default().visible_indices(&games).eq(0..5));
    }

    #[test]
    fn recent_twenty_uses_mode_and_hero_but_not_result_or_search() {
        let mut games = vec![
            hero_game(4, 1, Some(4), Team::Amber, Some(Outcome::NotScored)),
            hero_game(6, 1, Some(4), Team::Amber, None),
            hero_game(4, 4, None, Team::Amber, None),
            hero_game(4, 1, Some(4), Team::Sapphire, None),
        ];
        games.extend((0..21).map(|_| hero_game(4, 1, Some(4), Team::Amber, None)));
        let filters = HistoryFilters {
            result: Filter::Wins,
            mode: Some(GameMode::Ranked),
            hero: Some(4),
            query: "no matches".into(),
            ..Default::default()
        };
        let recent = filters.recent(&games);
        assert_eq!(recent.len(), 20);
        assert_eq!(recent[0].result(), Outcome::Loss);
        assert!(recent[1..].iter().all(|g| g.result() == Outcome::Win));
    }

    #[test]
    fn today_uses_local_start_date_and_counts_only_scored_results_and_mvp_awards() {
        let midnight = Local
            .with_ymd_and_hms(2025, 2, 12, 0, 0, 0)
            .single()
            .unwrap();
        let mut win = game(1, None, Team::Amber);
        win.start = midnight.timestamp();
        win.duration = 1200;
        win.me.award = Some(Award::Mvp);
        let mut yesterday = win.clone();
        yesterday.start -= 1;
        let mut loss = hero_game(6, 4, None, Team::Sapphire, None);
        loss.start = midnight.timestamp() + 3600;
        loss.duration = 2400;
        loss.me.award = Some(Award::KeyPlayer);
        let mut unscored = game(1, None, Team::Amber);
        unscored.me.outcome = Some(Outcome::Penalized);
        unscored.start = midnight.timestamp() + 7200;
        unscored.duration = 60;
        assert_eq!(
            Session::today(&[win, yesterday, loss, unscored], midnight.date_naive()),
            Session {
                wins: 1,
                losses: 1,
                seconds: 3660,
                mvps: 1
            }
        );
        assert_eq!(
            Session::today(&[], midnight.date_naive()),
            Session::default()
        );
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
    fn match_count_label_formats_filtered_and_singular_counts() {
        assert_eq!(match_count_label(0, 0), "0 matches");
        assert_eq!(match_count_label(1, 1), "1 match");
        assert_eq!(match_count_label(42, 42), "42 matches");
        assert_eq!(match_count_label(5, 42), "5 of 42 matches");
        assert_eq!(match_count_label(0, 1), "0 of 1 match");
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
