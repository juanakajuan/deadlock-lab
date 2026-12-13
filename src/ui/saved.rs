use super::*;
use serde::{Deserialize, Serialize};

const NOTE_LIMIT: usize = 280;

#[derive(Deserialize, Serialize, PartialEq)]
struct Bookmark {
    game: Game,
    note: String,
}

#[derive(Default)]
pub(super) struct Saved {
    account: u32,
    entries: Vec<Bookmark>,
    selected: usize,
    scroll: UniformListScrollHandle,
    dialog: Option<Dialog>,
    unreadable: bool,
    save_error: bool,
}

pub(super) struct Position {
    selected: Option<u64>,
    offset: Point<Pixels>,
}

enum Dialog {
    Edit(Box<Game>, Draft),
    Remove(u64),
}

#[derive(Default)]
struct Draft {
    text: Vec<char>,
    cursor: usize,
    all: bool,
}

impl Draft {
    fn insert(&mut self, value: &str) {
        if value.is_empty() {
            return;
        }
        if self.all {
            *self = Self::default();
        }
        for ch in value.chars().take(NOTE_LIMIT - self.text.len()) {
            self.text
                .insert(self.cursor, if ch.is_control() { ' ' } else { ch });
            self.cursor += 1;
        }
    }

    fn key(&mut self, key: &Keystroke) {
        let modified = key.modifiers.control || key.modifiers.platform;
        match key.key.as_str() {
            "a" if modified => {
                self.all = true;
                return;
            }
            "backspace" | "delete" if self.all => *self = Self::default(),
            "backspace" if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
            }
            "delete" if self.cursor < self.text.len() => {
                self.text.remove(self.cursor);
            }
            "left" => {
                self.cursor = if self.all {
                    0
                } else {
                    self.cursor.saturating_sub(1)
                }
            }
            "right" => {
                self.cursor = if self.all {
                    self.text.len()
                } else {
                    (self.cursor + 1).min(self.text.len())
                }
            }
            "home" => self.cursor = 0,
            "end" => self.cursor = self.text.len(),
            _ if !modified => {
                let Some(value) = &key.key_char else { return };
                self.insert(value);
            }
            _ => return,
        }
        self.all = false;
    }
}

impl Saved {
    fn read(local: &Local, account: u32) -> Option<Vec<Bookmark>> {
        let entries = local
            .load::<Vec<Bookmark>>(&format!("saved-{account}.json"))
            .ok()?
            .unwrap_or_default();
        let mut ids = std::collections::HashSet::new();
        entries
            .iter()
            .all(|b| {
                b.game.me.account == account
                    && ids.insert(b.game.id)
                    && b.note.chars().count() <= NOTE_LIMIT
            })
            .then_some(entries)
    }

    pub(super) fn load(local: &Local, account: u32) -> Self {
        let entries = Self::read(local, account);
        Self {
            account,
            unreadable: entries.is_none(),
            entries: entries.unwrap_or_default(),
            ..Self::default()
        }
    }

    fn update(&mut self, local: &Local, change: impl FnOnce(&mut Vec<Bookmark>)) -> bool {
        if self.unreadable {
            return false;
        }
        let Some(mut entries) =
            Self::read(local, self.account).filter(|current| *current == self.entries)
        else {
            self.unreadable = true;
            return false;
        };
        change(&mut entries);
        self.save_error = local
            .save(&format!("saved-{}.json", self.account), &entries)
            .is_err();
        if self.save_error {
            return false;
        }
        self.entries = entries;
        true
    }

    pub(super) fn complete(&mut self, local: &Local, games: &[Game]) {
        if self.unreadable || self.save_error {
            return;
        }
        let roster = |game: &Game| {
            games.iter().find(|g| {
                g.id == game.id
                    && g.me.account == game.me.account
                    && g.roster.is_some()
                    && (game.roster.is_none()
                        || (game.timeline.is_none() && g.timeline.is_some())
                        || (game.me.items.is_none() && g.me.items.is_some()))
            })
        };
        if let Some(Dialog::Edit(game, _)) = &mut self.dialog
            && let Some(full) = roster(game)
        {
            game.as_mut().clone_from(full);
        }
        let upgrades: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.game.timeline.is_none() || b.game.roster.is_none() || b.game.me.items.is_none()
            })
            .filter_map(|(i, b)| roster(&b.game).map(|game| (i, game)))
            .collect();
        if !upgrades.is_empty() {
            self.update(local, |entries| {
                for (i, game) in upgrades {
                    entries[i].game = game.clone();
                }
            });
        }
    }

    fn find(&self, id: u64) -> Option<&Bookmark> {
        self.entries.iter().find(|b| b.game.id == id)
    }

    pub(super) fn position(&self) -> Position {
        Position {
            selected: self.entries.get(self.selected).map(|entry| entry.game.id),
            offset: self.scroll.0.borrow().base_handle.offset(),
        }
    }

    pub(super) fn restore(&mut self, position: Position) {
        if let Some(id) = position.selected
            && let Some(index) = self.entries.iter().position(|entry| entry.game.id == id)
        {
            self.selected = index;
            self.scroll
                .0
                .borrow()
                .base_handle
                .set_offset(position.offset);
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.entries.len().saturating_sub(1));
        if !self.entries.is_empty() {
            self.scroll
                .scroll_to_item(self.selected, ScrollStrategy::Top);
        }
    }

    pub(super) fn step(&mut self, down: bool) {
        self.select(if down {
            self.selected + 1
        } else {
            self.selected.saturating_sub(1)
        });
    }

    fn save(&mut self, local: &Local, game: Game, note: String) -> bool {
        if game.me.account != self.account {
            return false;
        }
        let index = self.entries.iter().position(|b| b.game.id == game.id);
        let saved = self.update(local, |entries| {
            if let Some(i) = index {
                entries[i].note = note;
            } else {
                entries.insert(0, Bookmark { game, note });
            }
        });
        if saved {
            self.select(index.unwrap_or(0));
        }
        saved
    }

    pub(super) fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    fn edit(&mut self, game: Game) {
        let mut draft = Draft::default();
        if let Some(entry) = self.find(game.id) {
            draft.insert(&entry.note);
        }
        self.dialog = Some(Dialog::Edit(Box::new(game), draft));
    }

    fn key(&mut self, local: &Local, key: &Keystroke) {
        if key.key == "escape" {
            self.dialog = None;
        } else if let Some(Dialog::Edit(_, draft)) = &mut self.dialog {
            if key.key == "enter" {
                self.confirm(local);
            } else {
                draft.key(key);
            }
        }
    }

    fn confirm(&mut self, local: &Local) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let saved = match &dialog {
            Dialog::Edit(game, draft) => {
                self.save(local, game.as_ref().clone(), draft.text.iter().collect())
            }
            Dialog::Remove(id) => {
                let selected = self.entries.get(self.selected).map(|b| b.game.id);
                let removed = self.update(local, |entries| entries.retain(|b| b.game.id != *id));
                if removed {
                    self.select(
                        self.entries
                            .iter()
                            .position(|b| Some(b.game.id) == selected)
                            .unwrap_or(self.selected),
                    );
                }
                removed
            }
        };
        if !saved {
            self.dialog = Some(dialog);
        }
    }
}

impl Tracker {
    pub(super) fn bookmark_controls(&self, game: &Game, cx: &Context<Self>) -> Div {
        if self.saved.unreadable {
            return text("Saved file unavailable · Writes paused", 12., LOSS);
        }
        let id = game.id;
        let entry = self.saved.find(id);
        let bookmarked = entry.is_some();
        let has_note = entry.is_some_and(|b| !b.note.is_empty());
        row()
            .gap(dp(6.))
            .child(
                button(
                    "bookmark",
                    if bookmarked {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                )
                .h(dp(24.))
                .px(dp(9.))
                .child(
                    text(
                        if bookmarked { "Saved" } else { "Bookmark" },
                        12.,
                        if bookmarked { GOLD } else { TEXT },
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .on_click(cx.listener(move |v, _, _, cx| {
                    if bookmarked {
                        v.saved.dialog = Some(Dialog::Remove(id));
                    } else if let Some(game) = v
                        .feed
                        .as_ref()
                        .and_then(|f| f.game())
                        .filter(|game| game.id == id)
                    {
                        v.saved.save(&v.local, game.clone(), String::new());
                    }
                    cx.notify();
                })),
            )
            .child(
                button("note", ButtonKind::Secondary)
                    .h(dp(24.))
                    .px(dp(9.))
                    .child(text(
                        if has_note { "Edit note" } else { "Add note" },
                        12.,
                        TEXT,
                    ))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        let game =
                            v.saved.find(id).map(|b| &b.game).or_else(|| {
                                v.feed.as_ref()?.book.games.iter().find(|g| g.id == id)
                            });
                        if let Some(game) = game {
                            v.saved.edit(game.clone());
                            cx.notify();
                        }
                    })),
            )
            .when(self.saved.save_error, |r| {
                r.child(text("Save failed", 12., LOSS))
            })
    }

    fn paste_note(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::Edit(_, draft)) = &mut self.saved.dialog
            && let Some(value) = cx.read_from_clipboard().and_then(|item| item.text())
        {
            draft.insert(&value);
            cx.notify();
        }
    }

    pub(super) fn note_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        if key.key == "v" && (key.modifiers.control || key.modifiers.platform) {
            self.paste_note(cx);
        } else {
            self.saved.key(&self.local, key);
        }
    }

    pub(super) fn note_dialog(&self, cx: &Context<Self>) -> Div {
        let (id, title, action, draft) = match self.saved.dialog.as_ref().unwrap() {
            Dialog::Edit(game, draft) => (game.id, "Match note", "Save", Some(draft)),
            Dialog::Remove(id) => (*id, "Remove bookmark?", "Remove", None),
        };
        let mut panel = column()
            .w(dp(500.))
            .p(dp(22.))
            .gap(dp(16.))
            .rounded(dp(RADIUS_LG))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .shadow_lg()
            .child(
                row()
                    .justify_between()
                    .child(heading(title, 22.))
                    .child(label(format!("MATCH #{id}"))),
            );
        if let Some(draft) = draft {
            let mut content = draft.text.clone();
            if !draft.all {
                content.insert(draft.cursor, '|');
            }
            panel = panel.child(
                column()
                    .gap(dp(6.))
                    .child(
                        div()
                            .w_full()
                            .min_h(dp(135.))
                            .p(dp(12.))
                            .rounded(dp(RADIUS_SM))
                            .border_1()
                            .border_color(rgb(GOLD_BORDER))
                            .bg(rgb(BG))
                            .overflow_hidden()
                            .child(
                                body(content.iter().collect::<String>(), 15., TEXT)
                                    .when(draft.all, |s| s.bg(rgb(GOLD_PRIMARY_HOVER))),
                            ),
                    )
                    .child(
                        row()
                            .justify_between()
                            .child(text(
                                if self.saved.find(id).is_some() {
                                    "Enter to save · Esc to cancel"
                                } else {
                                    "Save also bookmarks this match."
                                },
                                13.,
                                MUTED,
                            ))
                            .child(label(format!("{} / {NOTE_LIMIT}", draft.text.len()))),
                    ),
            );
        } else {
            panel = panel.child(body(
                "This deletes the saved match and its note. Your match history stays unchanged.",
                15.,
                TEXT_SECONDARY,
            ));
        }
        if self.saved.unreadable || self.saved.save_error {
            panel = panel.child(body(
                if self.saved.unreadable {
                    "Saved file changed or unreadable. Reopen this account before editing."
                } else {
                    "Could not save locally. Check file access and try again."
                },
                13.,
                LOSS,
            ));
        }
        row()
            .absolute()
            .inset_0()
            .justify_center()
            .bg(rgba(SCRIM))
            .occlude()
            .child(
                panel.child(
                    row()
                        .gap(dp(8.))
                        .when(draft.is_some(), |r| {
                            r.child(
                                button("paste-note", ButtonKind::Secondary)
                                    .child(text("Paste", 14., TEXT))
                                    .on_click(cx.listener(|v, _, _, cx| v.paste_note(cx))),
                            )
                        })
                        .child(div().flex_1())
                        .child(
                            button("cancel-note", ButtonKind::Secondary)
                                .child(text("Cancel", 14., TEXT))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.saved.dialog = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            button("confirm-note", ButtonKind::Primary)
                                .when(draft.is_none(), |b| {
                                    b.bg(rgb(LOSS_BG)).border_color(rgb(LOSS))
                                })
                                .child(
                                    text(action, 14., if draft.is_some() { GOLD } else { LOSS })
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.saved.confirm(&v.local);
                                    v.reset_details();
                                    cx.notify();
                                })),
                        ),
                ),
            )
    }

    pub(super) fn saved_view(
        &self,
        feed: &Feed,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(selected) = self.saved.entries.get(self.saved.selected) else {
            let (title, hint) = if self.saved.unreadable {
                (
                    "Saved matches unavailable",
                    "Restore the saved file and reopen this account. Nothing was overwritten.",
                )
            } else {
                (
                    "No saved matches",
                    "Choose Bookmark or Add note on a match to keep it here.",
                )
            };
            return column()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(dp(12.))
                .child(artwork("eye.png").size(dp(55.)).opacity(0.65))
                .child(heading(title, 22.))
                .child(body(hint, 14., MUTED));
        };
        let compact = viewport.width < px(COMPACT_WIDTH);
        let count = self.saved.entries.len();
        let list = uniform_list(
            "saved-list",
            count,
            cx.processor(|v, range: std::ops::Range<usize>, _, cx| {
                range.map(|index| v.saved_row(index, cx)).collect()
            }),
        )
        .track_scroll(self.saved.scroll.clone())
        .flex_1()
        .min_h_0()
        .px(dp(14.))
        .pb(dp(12.));
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                column()
                    .h_full()
                    .flex_none()
                    .w(dp(if compact { 308. } else { 344. }))
                    .bg(rgb(CHROME))
                    .border_r_1()
                    .border_color(rgb(BORDER))
                    .child(
                        row()
                            .px(dp(16.))
                            .py(dp(20.))
                            .justify_between()
                            .child(heading("Saved matches", 22.))
                            .child(label(count.to_string())),
                    )
                    .child(list),
            )
            .child(self.details(feed, Some(&selected.game), viewport, cx))
    }

    fn saved_row(&self, index: usize, cx: &Context<Self>) -> Div {
        let entry = &self.saved.entries[index];
        let game = &entry.game;
        let selected = self.saved.selected == index;
        let preview = if entry.note.is_empty() {
            "No note"
        } else {
            entry.note.as_str()
        };
        div().w_full().pb(dp(8.)).child(
            row()
                .id(("saved-game", game.id))
                .w_full()
                .h(dp(84.))
                .p(dp(10.))
                .gap(dp(10.))
                .cursor_pointer()
                .rounded(dp(RADIUS_MD))
                .border_1()
                .bg(rgb(if selected { GOLD_SURFACE } else { SURFACE }))
                .border_color(rgb(if selected { GOLD_BORDER } else { BORDER_SUBTLE }))
                .when(!selected, |r| r.hover(|s| s.bg(rgb(SURFACE_HOVER))))
                .child(
                    portrait(game.me.hero, true)
                        .size(dp(40.))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(dp(2.))
                        .child(
                            row()
                                .justify_between()
                                .gap(dp(6.))
                                .child(
                                    ellipsis(hero_name(game.me.hero), 15., TEXT)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(text(game.outcome(), 13., game.tint())),
                        )
                        .child(ellipsis(
                            format!(
                                "#{}  ·  {}  ·  {}",
                                game.id,
                                duration(game.duration),
                                game.kda()
                            ),
                            12.,
                            MUTED,
                        ))
                        .child(ellipsis(
                            preview.to_owned(),
                            13.,
                            if entry.note.is_empty() { MUTED } else { GOLD },
                        )),
                )
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.saved.selected = index;
                    v.reset_details();
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Dialog, Draft, Game, Keystroke, Local, NOTE_LIMIT, Saved};
    use std::{env, fs, process::Command, thread};

    fn with_local(test: impl FnOnce(&Local)) {
        if let Some(path) = env::var_os("SAVED_TEST_HOME") {
            assert_eq!(env::var_os("XDG_DATA_HOME"), Some(path));
            test(&Local::discover());
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let result = Command::new(env::current_exe().unwrap())
            .args(["--exact", thread::current().name().unwrap()])
            .env("XDG_DATA_HOME", dir.path())
            .env("SAVED_TEST_HOME", dir.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        assert!(dir.path().join("deadlock-lab").exists());
    }

    fn game(account: u32, id: u64) -> Game {
        let me = serde_json::json!({
            "account": account, "hero": 6, "team": "Amber", "kills": 5, "deaths": 3,
            "assists": 2, "souls": 12345, "last_hits": 67, "award": "Mvp"
        });
        serde_json::from_value(serde_json::json!({
            "id": id, "start": id, "duration": 1200, "winner": "Amber", "mode": 1,
            "me": me, "roster": [me], "details_checked": true
        }))
        .unwrap()
    }

    #[test]
    fn returning_to_saved_finds_the_match_after_another_bookmark() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            assert!(saved.save(local, game(7, 1), String::new()));
            let position = saved.position();
            assert!(saved.save(local, game(7, 2), String::new()));
            let mut reloaded = Saved::load(local, 7);
            reloaded.restore(position);
            assert_eq!(reloaded.entries[reloaded.selected].game.id, 1);
        });
    }

    #[test]
    fn bookmarks_survive_history_eviction_and_account_changes() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            assert!(saved.save(local, game(7, 1), "First win".into()));
            let recent = (2..=101).map(|id| game(7, id)).collect::<Vec<_>>();
            saved.complete(local, &recent);
            for game in recent {
                assert!(saved.save(local, game, String::new()));
            }
            let mut other = Saved::load(local, 8);
            assert!(other.find(1).is_none());
            assert!(!other.save(local, game(7, 1), String::new()));
            assert!(other.save(local, game(8, 1), "Rematch".into()));
            let reloaded = Saved::load(local, 7);
            assert_eq!(reloaded.entries.len(), 101);
            assert_eq!(reloaded.find(1).unwrap().game, game(7, 1));
            assert_eq!(reloaded.find(1).unwrap().note, "First win");
            assert_eq!(Saved::load(local, 8).find(1).unwrap().note, "Rematch");
            assert!(local.load::<serde_json::Value>("7.json").unwrap().is_none());
        });
    }

    #[test]
    fn a_late_scoreboard_completes_a_saved_match_or_open_draft() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            let partial = |id| Game {
                roster: None,
                details_checked: false,
                ..game(7, id)
            };
            saved.save(local, partial(1), "Review".into());
            saved.edit(partial(2));
            saved.complete(local, &[game(7, 1), game(7, 2)]);
            saved.confirm(local);
            let reloaded = Saved::load(local, 7);
            assert_eq!(reloaded.find(1).unwrap().note, "Review");
            assert_eq!(reloaded.find(1).unwrap().game, game(7, 1));
            assert_eq!(reloaded.find(2).unwrap().game, game(7, 2));
        });
    }

    #[test]
    fn a_late_timeline_updates_the_saved_scoreboard_without_losing_notes() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            let mut full = game(7, 1);
            assert!(saved.save(local, full.clone(), "Review".into()));
            full.timeline = Some(vec![]);
            saved.complete(local, &[full.clone()]);
            let reloaded = Saved::load(local, 7);
            let entry = reloaded.find(1).unwrap();
            assert_eq!(entry.game, full);
            assert_eq!(entry.note, "Review");
        });
    }

    #[test]
    fn a_saved_scoreboard_with_a_timeline_receives_item_data() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            let mut full = game(7, 1);
            full.timeline = Some(vec![]);
            assert!(saved.save(local, full.clone(), "Review".into()));
            full.me.items = Some(vec![968099481]);
            full.roster = Some(vec![full.me.clone()]);
            saved.complete(local, &[full.clone()]);
            let reloaded = Saved::load(local, 7);
            let entry = reloaded.find(1).unwrap();
            assert_eq!(entry.game, full);
            assert_eq!(entry.note, "Review");
        });
    }

    #[test]
    fn note_edits_and_removal_require_confirmation() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            let key = |name| Keystroke::parse(name).unwrap();
            saved.edit(game(7, 1));
            saved.key(local, &key("x->X"));
            saved.key(local, &key("enter"));
            assert_eq!(Saved::load(local, 7).find(1).unwrap().note, "X");
            saved.edit(game(7, 1));
            saved.key(local, &key("backspace"));
            saved.key(local, &key("escape"));
            assert_eq!(saved.find(1).unwrap().note, "X");
            saved.edit(game(7, 1));
            saved.key(local, &key("ctrl-a"));
            saved.key(local, &key("a->A"));
            saved.confirm(local);
            assert_eq!(saved.entries.len(), 1);
            saved.dialog = Some(Dialog::Remove(1));
            saved.key(local, &key("enter"));
            saved.key(local, &key("escape"));
            assert_eq!(Saved::load(local, 7).find(1).unwrap().note, "A");
            saved.dialog = Some(Dialog::Remove(1));
            saved.confirm(local);
            assert!(Saved::load(local, 7).find(1).is_none());
        });
    }

    #[test]
    fn paste_and_cursor_edits_respect_unicode_and_the_note_limit() {
        let mut draft = Draft::default();
        draft.insert("β\n🔥");
        draft.key(&Keystroke::parse("left").unwrap());
        draft.key(&Keystroke::parse("backspace").unwrap());
        draft.insert("é");
        assert_eq!(draft.text.iter().collect::<String>(), "βé🔥");
        draft.key(&Keystroke::parse("ctrl-a").unwrap());
        draft.insert(&"★".repeat(NOTE_LIMIT + 1));
        assert_eq!(
            draft.text.iter().collect::<String>(),
            "★".repeat(NOTE_LIMIT)
        );
    }

    #[test]
    fn unreadable_file_blocks_changes_even_if_it_breaks_after_loading() {
        with_local(|local| {
            let mut saved = Saved::load(local, 7);
            saved.save(local, game(7, 1), "Keep".into());
            let path = std::path::PathBuf::from(env::var_os("XDG_DATA_HOME").unwrap())
                .join("deadlock-lab/saved-7.json");
            fs::write(&path, "[").unwrap();
            saved.dialog = Some(Dialog::Remove(1));
            saved.confirm(local);
            assert!(saved.dialog_open());
            assert_eq!(saved.find(1).unwrap().note, "Keep");
            assert!(!Saved::load(local, 7).save(local, game(7, 2), String::new()));
            assert_eq!(fs::read_to_string(path).unwrap(), "[");
        });
    }
}
