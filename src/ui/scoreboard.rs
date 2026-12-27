use super::*;
use crate::model::Player;
use crate::performance;
use chrono::{DateTime, Local};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stat {
    Kills,
    Deaths,
    Assists,
    Souls,
    Damage,
    Healing,
    Level,
    LastHits,
    Denies,
    DamageTaken,
    BossDamage,
}

const COMBAT: [(Stat, &str); 7] = [
    (Stat::Souls, "Souls"),
    (Stat::Kills, "K"),
    (Stat::Deaths, "D"),
    (Stat::Assists, "A"),
    (Stat::Damage, "Dmg"),
    (Stat::BossDamage, "Obj"),
    (Stat::Healing, "Healing"),
];

const MORE: [(Stat, &str); 4] = [
    (Stat::Level, "Level"),
    (Stat::LastHits, "Last hits"),
    (Stat::Denies, "Denies"),
    (Stat::DamageTaken, "Taken"),
];

#[derive(Clone, Copy)]
struct BoardLayout {
    compact: bool,
    height: f32,
    items: f32,
    slots: usize,
    peak: u32,
}

impl BoardLayout {
    fn new(viewport: Size<Pixels>, players: &[Player]) -> Self {
        let width = f32::from(viewport.width);
        let compact = width < COMPACT_WIDTH;
        let items = if compact {
            (120. + (width - f32::from(crate::MIN_SIZE.width)) * 0.2).min(168.)
        } else {
            (144. + (width - COMPACT_WIDTH) * 0.25).min(240.)
        };
        let inventories = players.iter().filter_map(|p| p.items.as_deref());
        let slots = inventories
            .clone()
            .map(<[u32]>::len)
            .max()
            .unwrap_or(0)
            .max(1);
        let peak = inventories
            .flat_map(build::values)
            .max()
            .unwrap_or(0)
            .max(1);
        Self {
            slots,
            peak,
            compact,
            height: if compact { 44. } else { 48. },
            items: items.floor(),
        }
    }

    fn padding(self) -> Rems {
        dp(if self.compact { 10. } else { 16. })
    }

    fn column_gap(self) -> Rems {
        dp(if self.compact { 1. } else { 2. })
    }

    fn items_gap(self) -> Rems {
        dp(if self.compact { 6. } else { 10. })
    }

    fn header_font(self) -> f32 {
        if self.compact { 11. } else { 12. }
    }
}

impl Stat {
    fn value(self, p: &Player) -> Option<u32> {
        match self {
            Self::Kills => Some(p.kills),
            Self::Deaths => Some(p.deaths),
            Self::Assists => Some(p.assists),
            Self::Souls => Some(p.souls),
            Self::Damage => p.damage,
            Self::Healing => p.healing,
            Self::Level => p.level,
            Self::LastHits => Some(p.last_hits),
            Self::Denies => p.denies,
            Self::DamageTaken => p.damage_taken,
            Self::BossDamage => p.boss_damage,
        }
    }

    fn leader_value(self, players: &[Player]) -> Option<u32> {
        matches!(
            self,
            Self::Kills
                | Self::Assists
                | Self::Souls
                | Self::Damage
                | Self::BossDamage
                | Self::Healing
        )
        .then(|| players.iter().filter_map(|p| self.value(p)).max())
        .flatten()
        .filter(|&n| n > 0)
    }

    #[cfg(test)]
    fn leads(self, value: Option<u32>, players: &[Player]) -> bool {
        value.is_some() && value == self.leader_value(players)
    }

    fn width(self, compact: bool) -> f32 {
        let (small, wide) = match self {
            Self::Kills | Self::Assists => (28., 34.),
            Self::Deaths => (24., 30.),
            Self::Level | Self::LastHits | Self::Denies | Self::DamageTaken => (72., 92.),
            _ => (52., 68.),
        };
        if compact { small } else { wide }
    }

    fn cell(self, compact: bool) -> Div {
        row()
            .relative()
            .justify_center()
            .flex_none()
            .w(dp(self.width(compact)))
    }
}

pub(super) struct Sort {
    stat: Stat,
    descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            stat: Stat::Kills,
            descending: true,
        }
    }
}

impl Sort {
    fn columns(&self) -> &'static [(Stat, &'static str)] {
        if MORE.iter().any(|(stat, _)| self.stat == *stat) {
            &MORE
        } else {
            &COMBAT
        }
    }

    fn toggle(&mut self, stat: Stat) {
        self.descending = self.stat != stat || !self.descending;
        self.stat = stat;
    }

    fn team<'a>(&self, game: &'a Game, team: Team) -> Vec<&'a Player> {
        let mut players = game
            .players()
            .iter()
            .filter(|p| p.team == team)
            .collect::<Vec<_>>();
        players.sort_by_key(|player| {
            let value = self.stat.value(player);
            (
                value.is_none(),
                value.map(|n| if self.descending { u32::MAX - n } else { n }),
            )
        });
        players
    }
}

fn metric(
    symbol: &'static str,
    icon_size: f32,
    title: &'static str,
    value: String,
    compact: bool,
) -> Div {
    column()
        .gap(dp(4.))
        .child(
            row()
                .gap(dp(5.))
                .child(
                    div()
                        .size(dp(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .child(icon(symbol, icon_size, GOLD)),
                )
                .child(label(title).text_color(rgb(TEXT_SECONDARY))),
        )
        .child(text(value, if compact { 18. } else { 22. }, TEXT).font_weight(FontWeight::SEMIBOLD))
}

impl Tracker {
    fn banner(&self, feed: &Feed, game: &Game, compact: bool, cx: &mut Context<Self>) -> Div {
        let id = game.id;
        let copied = self.copied.is_some();
        let copy_color = if copied { WIN } else { GOLD };
        let score = performance::score_for(
            feed.averages.baselines(),
            game,
            feed.book.ranks.get(&feed.account).copied(),
        )
        .map(|(_, _, score)| format!("{:.0}", score.score))
        .unwrap_or_else(|| "—".into());
        let when = DateTime::from_timestamp(game.start, 0)
            .map(|ts| {
                ts.with_timezone(&Local)
                    .format("%b %-d, %Y  ·  %-I:%M %p")
                    .to_string()
            })
            .unwrap_or_default();
        let width = if compact { 148. } else { 196. };
        let pad = if compact { 18. } else { 24. };
        let me = &game.me;
        let meta = row()
            .w_full()
            .min_w_0()
            .gap(dp(10.))
            .child(
                text(mode_label(game.game_mode()), 14., TEXT_SECONDARY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_none(),
            )
            .child(divider().h(dp(12.)))
            .child(
                row()
                    .flex_none()
                    .gap(dp(5.))
                    .child(icon("clock.svg", 14., MUTED))
                    .child(text(duration(game.duration), 14., TEXT)),
            )
            .child(divider().h(dp(12.)))
            .child(ellipsis(when, 14., MUTED));
        let copy = control(row().id("copy"))
            .gap(dp(6.))
            .px(dp(6.))
            .ml(dp(-6.))
            .py(dp(3.))
            .rounded(dp(RADIUS_XS))
            .hover(|s| s.bg(rgb(SURFACE_CONTROL_HOVER)))
            .child(
                label(if copied {
                    "MATCH ID COPIED".into()
                } else {
                    format!("MATCH #{id}")
                })
                .text_color(rgb(copy_color)),
            )
            .child(icon("copy.svg", 13., copy_color))
            .on_click(cx.listener(move |v, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(id.to_string()));
                v.copied = Some(Instant::now());
                cx.notify();
            }));
        let metrics = row()
            .gap(dp(if compact { 12. } else { 22. }))
            .child(metric("kill.svg", 14., "K / D / A", game.kda(), compact))
            .child(divider().h(dp(32.)).bg(rgb(BORDER_STRONG)))
            .child(metric(
                "souls.svg",
                13.,
                "SOULS",
                number(Some(me.souls)),
                compact,
            ))
            .child(divider().h(dp(32.)).bg(rgb(BORDER_STRONG)))
            .child(metric(
                "playerdmg.svg",
                15.,
                "DAMAGE",
                number(me.damage),
                compact,
            ))
            .child(divider().h(dp(32.)).bg(rgb(BORDER_STRONG)))
            .child(metric(
                "heart.svg",
                15.,
                "HEALING",
                number(me.healing),
                compact,
            ))
            .child(divider().h(dp(32.)).bg(rgb(BORDER_STRONG)))
            .child(metric("leader.svg", 14., "SCORE", score, compact));
        column()
            .relative()
            .w_full()
            .h(dp(192.))
            .flex_none()
            .overflow_hidden()
            .rounded(dp(RADIUS_MD))
            .bg(rgb(BANNER_BG))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                artwork("city.webp")
                    .object_fit(ObjectFit::Fill)
                    .absolute()
                    .right_0()
                    .top_0()
                    .w(dp(626.))
                    .h(dp(192.)),
            )
            .child(
                portrait(me.hero, false)
                    .absolute()
                    .right(dp(if compact { 16. } else { 48. }))
                    .top(dp(if compact { 4. } else { -4. }))
                    .w(dp(width))
                    .h(dp(width * 380. / 280.)),
            )
            .child(
                column()
                    .size_full()
                    .px(dp(pad))
                    .py(dp(16.))
                    .items_start()
                    .child(
                        column()
                            .w_full()
                            .pr(dp(if compact { 164. } else { 248. }))
                            .gap(dp(6.))
                            .child(
                                row()
                                    .gap(dp(10.))
                                    .child(copy)
                                    .when_some(me.award, |r, award| r.child(award_badge(award)))
                                    .child(self.bookmark_controls(game, cx)),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .min_w_0()
                                    .items_end()
                                    .gap(dp(14.))
                                    .child(
                                        heading(game.outcome(), 36.).text_color(rgb(game.tint())),
                                    )
                                    .child(divider().h(dp(24.)).mb(dp(4.)).bg(rgb(BORDER_STRONG)))
                                    .child(
                                        ellipsis(hero_name(me.hero), 24., TEXT)
                                            .line_height(dp(28.))
                                            .h(dp(28.))
                                            .mb(dp(3.))
                                            .font_family("Reaver")
                                            .font_weight(FontWeight::BOLD),
                                    ),
                            )
                            .child(meta),
                    )
                    .child(div().flex_1())
                    .child(metrics),
            )
    }

    fn team_header(
        &self,
        team: Team,
        winner: bool,
        souls: u32,
        layout: BoardLayout,
        cx: &Context<Self>,
    ) -> Div {
        let compact = layout.compact;
        let (badge, name, color, bg) = match team {
            Team::Amber => (
                "amber.png",
                if compact { "Amber" } else { "Amber Hand" },
                AMBER,
                AMBER_BG,
            ),
            Team::Sapphire => (
                "sapphire.png",
                if compact {
                    "Sapphire"
                } else {
                    "Sapphire Flame"
                },
                SAPPHIRE,
                SAPPHIRE_BG,
            ),
        };
        row()
            .w_full()
            .flex_none()
            .py(dp(if compact { 6. } else { 8. }))
            .bg(rgb(bg))
            .border_b_1()
            .border_color(rgb(BORDER))
            .px(layout.padding())
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(8.))
                    .child(
                        artwork(badge)
                            .size(dp(if compact { 22. } else { 25. }))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        column()
                            .gap(dp(1.))
                            .child(
                                row()
                                    .gap(dp(6.))
                                    .child(
                                        heading(name, if compact { 15. } else { 17. })
                                            .text_color(rgb(color)),
                                    )
                                    .when(winner, |r| r.child(icon("crown.svg", 15., GOLD))),
                            )
                            .child(
                                row()
                                    .gap(dp(4.))
                                    .child(icon("souls.svg", 12., SOULS))
                                    .child(
                                        text(number(Some(souls)), 12., SOULS).line_height(dp(14.)),
                                    ),
                            ),
                    ),
            )
            .child(row().flex_none().gap(layout.column_gap()).children(
                self.sort.columns().iter().map(|&(stat, name)| {
                    let active = stat == self.sort.stat;
                    let color = if active { TEXT } else { TEXT_SECONDARY };
                    stat.cell(compact).child(
                        control(row().id((name, team as usize)))
                            .h(dp(28.))
                            .w_full()
                            .justify_center()
                            .rounded(dp(RADIUS_XS))
                            .gap(dp(3.))
                            .when(active, |r| r.bg(rgba(0xffffff0c)))
                            .hover(|s| s.bg(rgba(0xffffff14)))
                            .when(active, |r| {
                                r.child(arrow(
                                    if self.sort.descending {
                                        Arrow::Down
                                    } else {
                                        Arrow::Up
                                    },
                                    11.,
                                    GOLD,
                                ))
                            })
                            .child(
                                text(
                                    match stat {
                                        Stat::Damage if !compact => "PLYR DMG",
                                        Stat::BossDamage if !compact => "OBJ DMG",
                                        _ => name,
                                    }
                                    .to_ascii_uppercase(),
                                    layout.header_font(),
                                    color,
                                )
                                .font_weight(FontWeight::BOLD),
                            )
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.sort.toggle(stat);
                                cx.notify();
                            })),
                    )
                }),
            ))
            .child(
                text("ITEMS", layout.header_font(), TEXT_SECONDARY)
                    .font_weight(FontWeight::BOLD)
                    .ml(layout.items_gap())
                    .w(dp(layout.items))
                    .flex_none(),
            )
    }

    fn scoreboard(
        &self,
        feed: &Feed,
        game: &Game,
        team: Team,
        layout: BoardLayout,
        cx: &mut Context<Self>,
    ) -> Div {
        let BoardLayout {
            compact, height, ..
        } = layout;
        let players = self.sort.team(game, team);
        let souls = players.iter().map(|p| p.souls).sum();
        let tint = if team == Team::Amber { AMBER } else { SAPPHIRE };
        let columns = self.sort.columns();
        let leaders: Vec<Option<u32>> = columns
            .iter()
            .map(|&(stat, _)| stat.leader_value(game.players()))
            .collect();
        let rows = players.into_iter().enumerate().map(|(index, p)| {
            let account = p.account;
            let mine = account == feed.account;
            let show_you = mine && self.visits.is_empty();
            let rank = feed.book.ranks.get(&p.account).copied();
            let name = feed
                .book
                .names
                .get(&p.account)
                .cloned()
                .unwrap_or_else(|| format!("#{}", p.account));
            let subtitle: SharedString = match rank {
                Some(rank) => format!("{} · {}", hero_name(p.hero), rank.label()).into(),
                None => hero_name(p.hero),
            };
            let player = row()
                .pr(dp(if compact { 6. } else { 8. }))
                .flex_1()
                .min_w_0()
                .gap(dp(if compact { 7. } else { 10. }))
                .child(
                    portrait(p.hero, true)
                        .size(dp(if compact { 32. } else { 36. }))
                        .rounded(dp(RADIUS_XS))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(dp(1.))
                        .child(
                            ellipsis(
                                name,
                                if compact { 14. } else { 15. },
                                if mine { GOLD } else { TEXT },
                            )
                            .h(dp(if compact { 17. } else { 19. }))
                            .line_height(dp(if compact { 17. } else { 19. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .map(|name| {
                                if mine || account == 0 {
                                    name.into_any_element()
                                } else {
                                    name.id(("player", u64::from(account)))
                                        .cursor_pointer()
                                        .tab_index(0)
                                        .focus(|s| s.text_color(rgb(GOLD)).underline())
                                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                                            window.prevent_default();
                                        })
                                        .hover(|s| s.text_color(rgb(GOLD)).underline())
                                        .on_click(
                                            cx.listener(move |v, _, _, cx| v.visit(account, cx)),
                                        )
                                        .into_any_element()
                                }
                            }),
                        )
                        .child(
                            ellipsis(subtitle, if compact { 12. } else { 13. }, MUTED)
                                .h(dp(if compact { 14. } else { 15. }))
                                .line_height(dp(if compact { 14. } else { 15. })),
                        ),
                )
                .when(show_you || p.award.is_some() || rank.is_some(), |r| {
                    r.child(
                        row()
                            .gap(dp(5.))
                            .flex_none()
                            .when(show_you, |b| {
                                b.child(styled_badge("YOU", BadgeTone::Identity))
                            })
                            .when_some(p.award, |b, award| {
                                b.child(if (compact || show_you) && award == Award::KeyPlayer {
                                    styled_badge("KEY", BadgeTone::KeyPlayer)
                                } else {
                                    award_badge(award)
                                })
                            })
                            .when_some(rank, |b, rank| {
                                b.child(rank_icon(rank, if compact { 26. } else { 30. }))
                            }),
                    )
                });
            row()
                .id((
                    if team == Team::Amber {
                        "amber-row"
                    } else {
                        "sapphire-row"
                    },
                    index,
                ))
                .relative()
                .w_full()
                .flex_none()
                .h(dp(height))
                .when(index > 0, |r| {
                    r.border_t_1().border_color(rgb(BORDER_SUBTLE))
                })
                .px(layout.padding())
                .when(!mine, |r| {
                    r.bg(rgba((tint << 8) | if index % 2 == 0 { 13 } else { 5 }))
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                })
                .when(mine, |r| {
                    r.bg(rgb(GOLD_SURFACE))
                        .hover(|s| s.bg(rgb(GOLD_SURFACE_HOVER)))
                })
                .child(player)
                .child(build::bars(p, layout.peak).mr(dp(if compact { 4. } else { 6. })))
                .child(row().flex_none().gap(layout.column_gap()).children(
                    columns.iter().enumerate().map(|(col, &(stat, _))| {
                        let value = stat.value(p);
                        let leader = value.is_some() && value == leaders[col];
                        let color = if value.is_none() || stat == Stat::Deaths {
                            MUTED
                        } else if leader {
                            match stat {
                                Stat::Souls => SOULS,
                                Stat::Healing => WIN,
                                Stat::Kills => LOSS,
                                Stat::Assists => SAPPHIRE,
                                Stat::Damage => AMBER,
                                Stat::BossDamage => GOLD,
                                _ => TEXT,
                            }
                        } else if mine {
                            GOLD
                        } else if stat == Stat::Souls {
                            SOULS
                        } else {
                            TEXT_STAT
                        };
                        stat.cell(compact).child(
                            text(number(value), if compact { 13. } else { 15. }, color)
                                .when(leader || mine || stat == self.sort.stat, |v| {
                                    v.font_weight(FontWeight::BOLD)
                                })
                                .when(leader, |v| {
                                    v.relative().child(
                                        icon("leader.svg", if compact { 9. } else { 11. }, color)
                                            .absolute()
                                            .top(dp(-4.))
                                            .right(dp(if compact { -6. } else { -9. })),
                                    )
                                }),
                        )
                    }),
                ))
                .child(
                    build::items(p, layout.items, height, layout.slots, &self.builder.catalog)
                        .ml(layout.items_gap()),
                )
        });
        column()
            .w_full()
            .flex_none()
            .bg(rgb(PANEL))
            .rounded(dp(RADIUS_MD))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(BORDER))
            .child(self.team_header(
                team,
                team == game.winner && game.duration > 0,
                souls,
                layout,
                cx,
            ))
            .children(rows)
    }

    pub(super) fn details(
        &self,
        feed: &Feed,
        game: Option<&Game>,
        viewport: Size<Pixels>,
        analytics: &mut Option<analytics::DashboardCache>,
        cx: &mut Context<Self>,
    ) -> Div {
        let tabs = [
            (Detail::Scoreboard, "Scoreboard"),
            (Detail::Compare, "Compare"),
            (Detail::Timeline, "Timeline"),
            (Detail::Heroes, "Hero stats"),
            (Detail::Rank, "Rank"),
        ];
        let controls = history::segments().children(
            tabs.into_iter()
                .filter(|(tab, _)| {
                    self.view == View::History || !matches!(tab, Detail::Heroes | Detail::Rank)
                })
                .map(|(tab, name)| {
                    history::segment(name, self.detail == tab)
                        .px(dp(14.))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.detail = tab;
                            v.filters.focus = search::Focus::None;
                            v.reset_details(cx);
                            cx.notify();
                        }))
                }),
        );
        column()
            .size_full()
            .child(
                row()
                    .h(dp(48.))
                    .flex_none()
                    .px(dp(if viewport.width < px(COMPACT_WIDTH) {
                        16.
                    } else {
                        24.
                    }))
                    .child(controls),
            )
            .child(self.detail_content(feed, game, viewport, analytics, cx))
    }

    fn detail_content(
        &self,
        feed: &Feed,
        game: Option<&Game>,
        viewport: Size<Pixels>,
        analytics: &mut Option<analytics::DashboardCache>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let compact = viewport.width < px(COMPACT_WIDTH);
        let pane = column()
            .id("details")
            .track_scroll(&self.details_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .px(dp(if compact { 16. } else { 24. }))
            .pb(dp(22.));
        if self.detail == Detail::Heroes {
            return pane.child(analytics::dashboard(
                &feed.book.games,
                self.filters.mode,
                compact,
                analytics,
            ));
        }
        if self.detail == Detail::Rank {
            return pane.child(analytics::rank_view(
                &feed.book.games,
                feed.book.ranks.get(&feed.account).copied(),
                compact,
            ));
        }
        let Some(game) = game else {
            let offline = !feed.refreshing && feed.offline;
            let (title, hint) = if feed.refreshing {
                ("Loading match history", "Requesting recent games…")
            } else if offline {
                (
                    "History unavailable",
                    "Check your connection or try Refresh.",
                )
            } else if !self.visits.is_empty() {
                (
                    "No matches available",
                    "No recent matches were found for this player.",
                )
            } else {
                (
                    "No matches yet",
                    "Check your Steam account or finish a game with the tracker open.",
                )
            };
            return pane
                .items_center()
                .justify_center()
                .gap(dp(14.))
                .child(artwork("eye.png").size(dp(55.)).opacity(0.65))
                .child(heading(title, 22.).text_color(rgb(if offline { LOSS } else { TEXT })))
                .child(body(hint, 14., MUTED).max_w(dp(420.)).text_center())
                .when(offline, |c| {
                    c.child(
                        button("retry-history", ButtonKind::Secondary)
                            .child(text("Refresh", 14., TEXT).font_weight(FontWeight::SEMIBOLD))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.feed.as_mut().unwrap().refresh();
                                cx.notify();
                            })),
                    )
                });
        };
        let pane = pane.child(self.banner(feed, game, compact, cx));
        match self.detail {
            Detail::Compare => {
                return pane.child(
                    analytics::comparison(
                        &feed.book.games,
                        feed.averages.baselines(),
                        feed.book.ranks.get(&feed.account).copied(),
                        game,
                        compact,
                    )
                    .mt(dp(18.)),
                );
            }
            Detail::Timeline => {
                if game.timeline.is_none() && feed.loading.contains(&game.id) {
                    return pane.child(body("Loading timeline…", 14., MUTED).mt(dp(20.)));
                }
                return pane.child(timeline::timeline(game, compact).mt(dp(18.)));
            }
            _ => {}
        }
        if game.roster.is_none() {
            if self.view == View::Saved && !feed.loading.contains(&game.id) {
                return pane.child(
                    body(
                        "This match was saved before the full scoreboard was available.",
                        14.,
                        MUTED,
                    )
                    .mt(dp(20.)),
                );
            }
            let loading = feed.loading.contains(&game.id);
            let offline = !loading && feed.offline;
            let (title, hint) = if loading {
                ("Loading scoreboard…", None)
            } else if offline {
                (
                    "Scoreboard unavailable offline",
                    Some(
                        "Personal stats are loaded. Reconnect and retry to fetch the full roster.",
                    ),
                )
            } else {
                (
                    "Scoreboard not available yet",
                    Some("Personal stats are available. The tracker will retry automatically."),
                )
            };
            return pane.child(
                column()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .gap(dp(12.))
                    .child(heading(title, 22.).text_color(rgb(if offline { LOSS } else { TEXT })))
                    .when_some(hint, |c, hint| {
                        c.child(body(hint, 14., MUTED).max_w(dp(420.)).text_center())
                    })
                    .when(offline, |c| {
                        c.child(
                            button("retry-scoreboard", ButtonKind::Secondary)
                                .child(text("Retry", 14., TEXT).font_weight(FontWeight::SEMIBOLD))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.feed.as_mut().unwrap().refresh();
                                    cx.notify();
                                })),
                        )
                    }),
            );
        }
        let kills = |team| {
            game.players()
                .iter()
                .filter(|p| p.team == team)
                .map(|p| p.kills)
                .sum::<u32>()
        };
        let layout = BoardLayout::new(viewport, game.players());
        pane.child(
            row()
                .w_full()
                .justify_between()
                .mt(dp(4.))
                .h(dp(48.))
                .flex_none()
                .child(
                    row().gap(dp(14.)).child(heading("Scoreboard", 22.)).child(
                        history::segments().children(
                            [
                                ("Combat", COMBAT.as_slice()),
                                ("More stats", MORE.as_slice()),
                            ]
                            .map(|(label, columns)| {
                                let active = self.sort.columns() == columns;
                                history::segment(label, active)
                                    .px(dp(10.))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        if !active {
                                            v.sort.toggle(columns[0].0);
                                            cx.notify();
                                        }
                                    }))
                            }),
                        ),
                    ),
                )
                .child(
                    row()
                        .gap(dp(10.))
                        .child(label("TEAM KILLS").mr(dp(4.)))
                        .child(
                            row()
                                .gap(dp(6.))
                                .child(
                                    artwork("amber.png")
                                        .size(dp(18.))
                                        .object_fit(ObjectFit::Contain),
                                )
                                .child(
                                    heading(kills(Team::Amber).to_string(), 19.)
                                        .text_color(rgb(AMBER)),
                                ),
                        )
                        .child(heading(":", 17.).text_color(rgb(MUTED)))
                        .child(
                            row()
                                .gap(dp(6.))
                                .child(
                                    heading(kills(Team::Sapphire).to_string(), 19.)
                                        .text_color(rgb(SAPPHIRE)),
                                )
                                .child(
                                    artwork("sapphire.png")
                                        .size(dp(18.))
                                        .object_fit(ObjectFit::Contain),
                                ),
                        ),
                ),
        )
        .child(self.scoreboard(feed, game, Team::Amber, layout, cx))
        .child(div().flex_none().h(dp(16.)))
        .child(self.scoreboard(feed, game, Team::Sapphire, layout, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{Game, Player, Sort, Stat, Team, number};
    use crate::model::Award;

    #[test]
    fn match_leaders_include_ties_and_exclude_deaths_and_empty_stats() {
        let player = |team, kills, healing| -> Player {
            serde_json::from_value(serde_json::json!({
                "account": 1, "hero": 1, "team": team, "kills": kills, "deaths": 2,
                "assists": 0, "souls": 2500, "last_hits": 0, "healing": healing
            }))
            .unwrap()
        };
        let players = [player("Amber", 3, Some(100)), player("Sapphire", 5, None)];
        for p in &players {
            assert!(Stat::Souls.leads(Some(p.souls), &players));
            assert!(!Stat::Deaths.leads(Some(p.deaths), &players));
            assert!(!Stat::Assists.leads(Some(p.assists), &players));
            assert!(!Stat::Damage.leads(p.damage, &players));
        }
        assert!(Stat::Kills.leads(Some(5), &players));
        assert!(!Stat::Kills.leads(Some(3), &players));
        assert!(Stat::Healing.leads(Some(100), &players));
        assert!(!Stat::Healing.leads(None, &players));
    }

    #[test]
    fn formats_stat_numbers_across_scales() {
        assert_eq!(number(None), "—");
        assert_eq!(number(Some(0)), "0");
        assert_eq!(number(Some(999)), "999");
        assert_eq!(number(Some(1_000)), "1,000");
        assert_eq!(number(Some(58_420)), "58,420");
        assert_eq!(number(Some(1_234_567)), "1,234,567");
    }

    #[test]
    fn objective_damage_keeps_missing_values_last_in_both_directions() {
        let player = |account, damage| {
            serde_json::from_value(serde_json::json!({
                "account": account, "hero": 1, "team": "Amber", "kills": 0, "deaths": 0,
                "assists": 0, "souls": 0, "last_hits": 0, "boss_damage": damage
            }))
            .unwrap()
        };
        let game = Game {
            id: 1,
            start: 0,
            duration: 60,
            winner: Team::Amber,
            mode: 1,
            match_mode: None,
            me: player(1, None),
            timeline: None,
            roster: Some(vec![
                player(1, None),
                player(2, Some(0)),
                player(3, Some(500)),
            ]),
            details_checked: true,
            ranked_badge: None,
            ranked_delta: None,
        };
        let mut sort = Sort::default();
        for expected in [[3, 2, 1], [2, 3, 1]] {
            sort.toggle(Stat::BossDamage);
            let order: Vec<_> = sort
                .team(&game, Team::Amber)
                .iter()
                .map(|p| p.account)
                .collect();
            assert_eq!(order, expected);
        }
    }

    #[test]
    fn reversing_kills_keeps_awards_with_accounts() {
        let me: Player = serde_json::from_value(serde_json::json!({
            "account": 1, "hero": 6, "team": "Amber", "kills": 8, "deaths": 1,
            "assists": 4, "souls": 32000, "last_hits": 5
        }))
        .unwrap();
        assert_eq!(me.award, None);
        let mvp = Player {
            account: 2,
            kills: 3,
            award: Some(Award::Mvp),
            ..me.clone()
        };
        let game = Game {
            id: 2,
            start: 200,
            duration: 123,
            winner: Team::Amber,
            mode: 1,
            match_mode: None,
            roster: Some(vec![mvp, me.clone()]),
            timeline: None,
            details_checked: true,
            ranked_badge: None,
            ranked_delta: None,
            me,
        };
        let rows = |sort: &Sort| {
            sort.team(&game, Team::Amber)
                .into_iter()
                .map(|p| (p.account, p.award))
                .collect::<Vec<_>>()
        };
        let mut sort = Sort::default();
        assert_eq!(rows(&sort), [(1, None), (2, Some(Award::Mvp))]);
        sort.toggle(Stat::Kills);
        assert_eq!(rows(&sort), [(2, Some(Award::Mvp)), (1, None)]);
    }
}
