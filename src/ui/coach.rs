mod review;

use super::*;
use review::{Focus, assessment, window};
use serde::{Deserialize, Serialize};

#[derive(Default)]
pub(super) struct Coach {
    ids: Vec<u64>,
    moment: Option<String>,
    task: Option<Task<()>>,
    goal: Option<Goal>,
    error: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Goal {
    hero: u32,
    mode: GameMode,
    after: i64,
    focus: Focus,
    target: f64,
}

impl Coach {
    pub(super) fn load(local: &Local, account: u32) -> Self {
        let goal = local.load::<Option<Goal>>(&format!("practice-{account}.json"));
        Self {
            error: goal.is_err(),
            goal: goal.ok().flatten().flatten(),
            ..Self::default()
        }
    }

    pub(super) fn ids_changed(&mut self, id: u64) -> bool {
        if self.ids.contains(&id) {
            self.ids.clear();
            return true;
        }
        false
    }
}

impl Tracker {
    pub(super) fn prepare_coach(&mut self, cx: &mut Context<Self>) {
        if self.detail != Detail::Coach {
            return;
        }
        let Some(feed) = self.feed.as_ref() else {
            return;
        };
        let Some(game) = (if self.view == View::Saved {
            self.saved.selected_game()
        } else {
            feed.game()
        }) else {
            return;
        };
        let mut ids = vec![game.id];
        ids.extend(
            analytics::previous(&feed.book.games, game)
                .iter()
                .map(|g| g.id),
        );
        if ids == self.coach.ids {
            return;
        }
        self.coach.ids = ids.clone();
        self.coach.moment = None;
        let account = feed.account;
        let root = self.local.collection_dir(account);
        let work = cx.background_spawn(async move { window(&root, account, &ids) });
        self.coach.task = Some(cx.spawn(async move |this, cx| {
            let moment = work.await;
            let _ = this.update(cx, |v, cx| {
                v.coach.moment = Some(moment);
                cx.notify();
            });
        }));
    }

    fn set_goal(&mut self, goal: Option<Goal>, cx: &mut Context<Self>) {
        let Some(feed) = &self.feed else { return };
        self.coach.error = self
            .local
            .save(&format!("practice-{}.json", feed.account), &goal)
            .is_err();
        if !self.coach.error {
            self.coach.goal = goal;
        }
        cx.notify();
    }

    pub(super) fn coaching(&self, feed: &Feed, game: &Game, cx: &Context<Self>) -> Div {
        let prior = analytics::previous(&feed.book.games, game);
        let mut view = column().flex_none().gap(dp(12.)).mt(dp(16.));
        if self.coach.error {
            view = view.child(body("Could not access the saved practice goal.", 14., LOSS));
        }
        if let Some(goal) = &self.coach.goal {
            view = view.child(goal.progress(&feed.book.games, cx));
        }
        if !matches!(game.result(), Outcome::Win | Outcome::Loss) || game.duration == 0 {
            return view.child(body(
                "Choose a scored win or loss for coaching.",
                15.,
                MUTED,
            ));
        }
        let report = assessment(game, &prior);
        let mut focus = card();
        if let Some(primary) = report.first() {
            let metric = primary.focus;
            let target = primary.median;
            let hero = game.me.hero;
            let mode = game.game_mode();
            let count = primary.recent;
            focus = focus
                .child(
                    label(if primary.gap > 0.1 {
                        "NEXT GAME"
                    } else {
                        "KEEP IT UP"
                    })
                    .text_color(rgb(GOLD)),
                )
                .child(heading(metric.title(), 22.))
                .child(body(metric.drill(), 16., TEXT))
                .child(body(
                    format!(
                        "{}  ·  {} this match  ·  Goal {}  ·  Missed in {} of {} recent games",
                        metric.name(),
                        metric.format(primary.value),
                        metric.target(target),
                        count.0,
                        count.1
                    ),
                    14.,
                    TEXT_SECONDARY,
                ))
                .when(self.coach.goal.is_none() && !self.coach.error, |v| {
                    v.child(
                        row().mt(dp(4.)).child(
                            button("track-practice", ButtonKind::Primary)
                                .child(text("Track next 3 games", 14., GOLD))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    v.set_goal(
                                        Some(Goal {
                                            after: chrono::Utc::now().timestamp(),
                                            hero,
                                            mode,
                                            focus: metric,
                                            target,
                                        }),
                                        cx,
                                    )
                                })),
                        ),
                    )
                });
        } else {
            let context = format!(
                "{}  ·  {}  ·  {} earlier games",
                hero_name(game.me.hero),
                game.game_mode().label(),
                prior.len()
            );
            let hint = "Personal targets need three earlier scored games with comparable stats.";
            focus = focus
                .child(heading("Building your baseline", 20.))
                .child(body(context, 15., TEXT))
                .child(body(hint, 14., MUTED));
        }
        if let Some(strength) = report
            .iter()
            .skip(1)
            .filter(|r| r.gap < -0.1)
            .min_by(|a, b| a.gap.total_cmp(&b.gap))
        {
            let metric = strength.focus;
            focus = focus.child(body(
                format!(
                    "Strength  ·  {}  ·  {} vs {} typical",
                    metric.name(),
                    metric.format(strength.value),
                    metric.format(strength.median)
                ),
                14.,
                WIN,
            ));
        }
        view = view.child(focus).child(
            card()
                .child(label("MATCH REVIEW").text_color(rgb(SAPPHIRE)))
                .child(body(
                    self.coach
                        .moment
                        .clone()
                        .unwrap_or_else(|| "Reading archived stats…".into()),
                    15.,
                    TEXT_SECONDARY,
                )),
        );
        if let Some(swing) = review::swing(game) {
            view = view.child(
                card()
                    .child(
                        row()
                            .justify_between()
                            .child(label("TEAM SWING").text_color(rgb(SAPPHIRE)))
                            .child(
                                button("coach-timeline", ButtonKind::Secondary)
                                    .child(text("View timeline", 14., TEXT))
                                    .on_click(cx.listener(|v, _, _, cx| {
                                        v.detail = Detail::Timeline;
                                        v.reset_details(cx);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(body(swing, 15., TEXT_SECONDARY)),
            );
        }
        if !report.is_empty() {
            let mut table = card().child(heading("Your benchmarks", 18.)).child(body(
                format!(
                    "{}  ·  {}  ·  Median of up to 20 earlier scored games",
                    hero_name(game.me.hero),
                    game.game_mode().label()
                ),
                14.,
                MUTED,
            ));
            table =
                table.child(row().child(label("Metric").flex_1()).children(
                    ["Match", "Median", "Games"].map(|s| label(s).w(dp(88.)).text_right()),
                ));
            for r in report {
                let metric = r.focus;
                let color = if r.gap > 0.1 {
                    LOSS
                } else if r.gap < -0.1 {
                    WIN
                } else {
                    TEXT
                };
                table = table.child(
                    row()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .pt(dp(7.))
                        .child(text(metric.name(), 15., TEXT_SECONDARY).flex_1())
                        .child(
                            text(metric.format(r.value), 15., color)
                                .w(dp(88.))
                                .text_right(),
                        )
                        .child(
                            text(metric.format(r.median), 15., TEXT)
                                .w(dp(88.))
                                .text_right(),
                        )
                        .child(text(r.n.to_string(), 14., MUTED).w(dp(88.)).text_right()),
                );
            }
            view = view.child(table);
        }
        view
    }
}

fn card() -> Div {
    analytics::panel_frame().flex_none().p(dp(16.)).gap(dp(7.))
}

impl Goal {
    fn progress(&self, games: &[Game], cx: &Context<Tracker>) -> Div {
        let mut next: Vec<_> = analytics::scored(games, Some(self.mode))
            .filter(|g| g.me.hero == self.hero && g.start > self.after)
            .collect();
        next.sort_by_key(|g| g.start);
        next.truncate(3);
        let results: Vec<_> = next.iter().map(|g| self.focus.value(g)).collect();
        let hits = results
            .iter()
            .flatten()
            .filter(|v| self.focus.met(**v, self.target))
            .count();
        card()
            .child(
                row()
                    .justify_between()
                    .child(heading(
                        format!("{} · {} practice", hero_name(self.hero), self.mode.label()),
                        18.,
                    ))
                    .child(
                        button("end-goal", ButtonKind::Secondary)
                            .child(text("End goal", 14., TEXT))
                            .on_click(cx.listener(|v, _, _, cx| v.set_goal(None, cx))),
                    ),
            )
            .child(body(
                format!(
                    "{}  ·  {}  ·  {hits} targets met in {} of 3 games",
                    self.focus.name(),
                    self.focus.target(self.target),
                    next.len()
                ),
                15.,
                GOLD,
            ))
            .child(body(self.focus.title(), 14., TEXT_SECONDARY))
            .child(row().gap(dp(10.)).children((0..3).map(|i| {
                let (s, c) = match results.get(i) {
                    None => ("Pending".into(), MUTED),
                    Some(None) => ("No data".into(), MUTED),
                    Some(Some(v)) => (
                        self.focus.format(*v),
                        if self.focus.met(*v, self.target) {
                            WIN
                        } else {
                            LOSS
                        },
                    ),
                };
                text(format!("{}  ·  {s}", i + 1), 14., c).flex_1()
            })))
    }
}
