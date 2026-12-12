use super::*;
use crate::model::{Award, Player};
use chrono::{DateTime, Local};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stat {
    Kills,
    Deaths,
    Assists,
    Souls,
    Damage,
    Healing,
}

const COLUMNS: [(Stat, &str); 6] = [
    (Stat::Kills, "K"),
    (Stat::Deaths, "D"),
    (Stat::Assists, "A"),
    (Stat::Souls, "Souls"),
    (Stat::Damage, "Damage"),
    (Stat::Healing, "Healing"),
];

impl Stat {
    fn value(self, p: &Player) -> Option<u32> {
        match self {
            Self::Kills => Some(p.kills),
            Self::Deaths => Some(p.deaths),
            Self::Assists => Some(p.assists),
            Self::Souls => Some(p.souls),
            Self::Damage => p.damage,
            Self::Healing => p.healing,
        }
    }

    fn cell(self, compact: bool) -> Div {
        let width = match self {
            Self::Kills | Self::Deaths | Self::Assists => {
                if compact {
                    34.
                } else {
                    48.
                }
            }
            Self::Souls => {
                if compact {
                    74.
                } else {
                    100.
                }
            }
            Self::Damage => {
                if compact {
                    90.
                } else {
                    142.
                }
            }
            Self::Healing => {
                if compact {
                    70.
                } else {
                    96.
                }
            }
        };
        row().justify_end().flex_none().w(px(width))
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

fn badge(label: &'static str) -> Div {
    text(label, 10., GOLD)
        .font_weight(FontWeight::SEMIBOLD)
        .px(px(5.))
        .py(px(1.))
        .bg(rgb(0x494132))
        .rounded(px(4.))
        .flex_none()
}

fn number(value: Option<u32>) -> String {
    match value {
        None => "—".into(),
        Some(n) if n < 1000 => n.to_string(),
        Some(n) => format!("{},{:03}", n / 1000, n % 1000),
    }
}

fn metric(symbol: &'static str, title: &'static str, value: String, compact: bool) -> Div {
    column()
        .gap(px(5.))
        .child(
            row()
                .gap(px(6.))
                .child(icon(symbol, 14., GOLD))
                .child(label(title).text_color(rgb(0xbebcb6))),
        )
        .child(text(value, if compact { 19. } else { 23. }, TEXT).font_weight(FontWeight::SEMIBOLD))
}

impl Tracker {
    fn banner(&self, game: &Game, compact: bool, cx: &mut Context<Self>) -> Div {
        let id = game.id;
        let copied = self.copied.is_some();
        let when = DateTime::from_timestamp(game.start, 0)
            .map(|ts| {
                ts.with_timezone(&Local)
                    .format("%b %-d, %Y  ·  %-I:%M %p")
                    .to_string()
            })
            .unwrap_or_default();
        let mode = match game.mode {
            1 => "Standard",
            4 => "Street Brawl",
            _ => "Deadlock",
        };
        let width = if compact { 164. } else { 200. };
        let pad = if compact { 18. } else { 26. };
        let me = &game.me;
        let meta = row()
            .gap(px(10.))
            .child(text(mode, 14., 0xcac7be).font_weight(FontWeight::SEMIBOLD))
            .child(divider().h(px(12.)))
            .child(
                row()
                    .gap(px(5.))
                    .child(icon("clock.svg", 15., MUTED))
                    .child(text(duration(game.duration), 14., TEXT)),
            )
            .child(divider().h(px(12.)))
            .child(text(when, 14., MUTED));
        let copy = row()
            .id("copy")
            .gap(px(6.))
            .cursor_pointer()
            .py(px(2.))
            .rounded(px(3.))
            .hover(|s| s.bg(rgb(0x393939)))
            .child(
                label(if copied {
                    "MATCH ID COPIED".into()
                } else {
                    format!("MATCH #{id}")
                })
                .text_color(rgb(GOLD)),
            )
            .child(icon("copy.svg", 13., GOLD))
            .on_click(cx.listener(move |v, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(id.to_string()));
                v.copied = Some(Instant::now());
                cx.notify();
            }));
        let metrics = row()
            .gap(px(if compact { 13. } else { 23. }))
            .child(metric("kill.svg", "K / D / A", game.kda(), compact))
            .child(divider().h(px(34.)).bg(rgb(0x41403e)))
            .child(metric(
                "souls.svg",
                "SOULS",
                number(Some(me.souls)),
                compact,
            ))
            .child(divider().h(px(34.)).bg(rgb(0x41403e)))
            .child(metric(
                "playerdmg.svg",
                "DAMAGE",
                number(me.damage),
                compact,
            ))
            .child(divider().h(px(34.)).bg(rgb(0x41403e)))
            .child(metric("heart.svg", "HEALING", number(me.healing), compact));
        column()
            .relative()
            .w_full()
            .h(px(192.))
            .flex_none()
            .overflow_hidden()
            .rounded(px(11.))
            .bg(rgb(0x1c1c1c))
            .border_1()
            .border_color(rgb(0x363533))
            .child(
                artwork("city.webp")
                    .object_fit(ObjectFit::Fill)
                    .absolute()
                    .right_0()
                    .top_0()
                    .w(px(if compact { 490. } else { 625. }))
                    .h(px(192.)),
            )
            .child(
                portrait(me.hero, false)
                    .absolute()
                    .right(px(if compact { 36. } else { 55. }))
                    .top(px(if compact { 0. } else { -4. }))
                    .w(px(width))
                    .h(px(width * 380. / 280.)),
            )
            .child(
                column()
                    .size_full()
                    .px(px(pad))
                    .py(px(19.))
                    .justify_between()
                    .items_start()
                    .child(copy)
                    .child(
                        row()
                            .gap(px(16.))
                            .child(heading(game.outcome(), 41.).text_color(rgb(game.tint())))
                            .child(divider().h(px(28.)).bg(rgb(0x4b4841)))
                            .child(heading(hero_name(me.hero), 25.)),
                    )
                    .child(meta)
                    .child(div().h(px(7.)))
                    .child(metrics),
            )
    }

    fn team_header(&self, team: Team, winner: bool, compact: bool, cx: &mut Context<Self>) -> Div {
        let (badge, name, color, bg) = match team {
            Team::Amber => ("amber.png", "Amber Hand", AMBER, 0x29241e),
            Team::Sapphire => ("sapphire.png", "Sapphire Flame", SAPPHIRE, 0x20252b),
        };
        row()
            .w_full()
            .flex_none()
            .h(px(40.))
            .bg(rgb(bg))
            .px(px(if compact { 13. } else { 21. }))
            .child(
                row()
                    .flex_1()
                    .gap(px(10.))
                    .child(artwork(badge).size(px(23.)).object_fit(ObjectFit::Contain))
                    .child(heading(name, 17.).text_color(rgb(color)))
                    .when(winner, |r| r.child(icon("crown.svg", 18., GOLD))),
            )
            .children(COLUMNS.map(|(stat, name)| {
                let active = stat == self.sort.stat;
                let color = if active { TEXT } else { 0xbdbcb9 };
                stat.cell(compact)
                    .id((name, team as usize))
                    .h_full()
                    .cursor_pointer()
                    .gap(px(3.))
                    .hover(|s| s.bg(rgba(0xffffff0b)))
                    .when(active, |r| {
                        r.child(text(
                            if self.sort.descending { "↓" } else { "↑" },
                            13.,
                            GOLD,
                        ))
                    })
                    .child(text(name, 14., color).font_weight(FontWeight::SEMIBOLD))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.sort.toggle(stat);
                        cx.notify();
                    }))
            }))
    }

    fn scoreboard(
        &self,
        feed: &Feed,
        game: &Game,
        team: Team,
        compact: bool,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let players = self.sort.team(game, team);
        let max_damage = game
            .players()
            .iter()
            .filter_map(|p| p.damage)
            .max()
            .unwrap_or(1)
            .max(1);
        let tint = if team == Team::Amber { AMBER } else { SAPPHIRE };
        let rows = players.into_iter().map(|p| {
            let mine = p.account == feed.account;
            let name = feed
                .book
                .names
                .get(&p.account)
                .cloned()
                .unwrap_or_else(|| format!("#{}", p.account));
            let player = row()
                .pr(px(10.))
                .flex_1()
                .min_w_0()
                .gap(px(if compact { 6. } else { 10. }))
                .child(portrait(p.hero, true).size(px((height - 4.).min(38.))))
                .child(
                    text(name, 16., if mine { GOLD } else { TEXT })
                        .font_weight(FontWeight::SEMIBOLD)
                        .min_w_0()
                        .truncate(),
                )
                .when(mine || p.award.is_some(), |r| {
                    let badges = if compact {
                        column().items_center().gap(px(1.))
                    } else {
                        row().gap(px(6.))
                    };
                    r.child(
                        badges
                            .flex_none()
                            .when(mine, |b| b.child(badge("YOU")))
                            .when_some(p.award, |b, award| {
                                b.child(badge(match award {
                                    Award::Mvp => "MVP",
                                    Award::KeyPlayer => "Key Player",
                                }))
                            }),
                    )
                });
            row()
                .relative()
                .w_full()
                .flex_none()
                .h(px(height))
                .border_t_1()
                .border_color(rgb(0x262626))
                .px(px(if compact { 13. } else { 21. }))
                .hover(|s| s.bg(rgb(0x252525)))
                .when(mine, |r| {
                    r.bg(rgb(0x302c24)).child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(px(3.))
                            .bg(rgb(GOLD)),
                    )
                })
                .child(player)
                .child(
                    text(hero_name(p.hero), 14., MUTED)
                        .w(px(if compact { 98. } else { 122. }))
                        .truncate()
                        .flex_none(),
                )
                .children(COLUMNS.map(|(stat, _)| {
                    let color = if mine {
                        GOLD
                    } else if stat == Stat::Souls {
                        0xa0d9cc
                    } else {
                        0xe0dfda
                    };
                    let value = stat.value(p);
                    let mut cell = stat.cell(compact);
                    if stat == Stat::Damage
                        && let Some(n) = value
                    {
                        cell = cell.child(
                            div()
                                .w(px(if compact { 26. } else { 64. }))
                                .h(px(4.))
                                .bg(rgb(0x363636))
                                .rounded_full()
                                .child(
                                    div()
                                        .w(relative(n as f32 / max_damage as f32))
                                        .h_full()
                                        .bg(rgb(tint))
                                        .rounded_full(),
                                ),
                        );
                    }
                    cell.child(
                        text(number(value), 15., color)
                            .text_right()
                            .when(stat == Stat::Damage, |v| v.w(px(57.)))
                            .when(mine || stat == self.sort.stat, |v| {
                                v.font_weight(FontWeight::SEMIBOLD)
                            }),
                    )
                }))
        });
        column()
            .w_full()
            .flex_none()
            .bg(rgb(PANEL))
            .rounded(px(9.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(BORDER))
            .child(self.team_header(team, team == game.winner, compact, cx))
            .children(rows)
    }

    pub(super) fn details(
        &self,
        feed: &Feed,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let compact = viewport.width < px(COMPACT_WIDTH);
        let pane = column()
            .id("details")
            .track_scroll(&self.details_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(if compact { 16. } else { 24. }))
            .py(px(21.));
        let Some(game) = feed.game() else {
            let (title, hint) = if feed.refreshing {
                ("Loading match history", "Requesting your recent games…")
            } else if feed.offline {
                (
                    "History unavailable",
                    "Check your connection or try Refresh.",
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
                .gap(px(16.))
                .child(artwork("eye.png").size(px(55.)).opacity(0.65))
                .child(heading(title, 25.))
                .child(text(hint, 16., MUTED));
        };
        let pane = pane.child(self.banner(game, compact, cx));
        if game.roster.is_none() {
            let loading = feed.loading.contains(&game.id);
            return pane.child(
                column()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .gap(px(12.))
                    .child(heading(
                        if loading {
                            "Loading scoreboard…"
                        } else {
                            "Scoreboard not available yet"
                        },
                        22.,
                    ))
                    .when(!loading, |c| {
                        c.child(text(
                            "Personal stats are available. The tracker will retry automatically.",
                            15.,
                            MUTED,
                        ))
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
        let height = ((f32::from(viewport.height) - 461.) / 12.)
            .clamp(35., 54.)
            .floor();
        pane.child(
            row()
                .w_full()
                .justify_between()
                .h(px(60.))
                .flex_none()
                .child(heading("Scoreboard", 23.))
                .child(
                    row()
                        .gap(px(9.))
                        .child(label("TEAM KILLS").mr(px(4.)))
                        .child(
                            artwork("amber.png")
                                .size(px(18.))
                                .object_fit(ObjectFit::Contain),
                        )
                        .child(heading(kills(Team::Amber).to_string(), 19.).text_color(rgb(AMBER)))
                        .child(text(":", 16., MUTED))
                        .child(
                            heading(kills(Team::Sapphire).to_string(), 19.)
                                .text_color(rgb(SAPPHIRE)),
                        )
                        .child(
                            artwork("sapphire.png")
                                .size(px(18.))
                                .object_fit(ObjectFit::Contain),
                        ),
                ),
        )
        .child(self.scoreboard(feed, game, Team::Amber, compact, height, cx))
        .child(div().flex_none().h(px(13.)))
        .child(self.scoreboard(feed, game, Team::Sapphire, compact, height, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{Award, Game, Player, Sort, Stat, Team};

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
            roster: Some(vec![mvp, me.clone()]),
            awards_checked: true,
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
