use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::{
    api::{self, Fetched, Validator},
    averages::{Averages, HeroAverages},
    backoff::{Backoff, Retry},
    ingest::IngestLog,
    local::Local,
    log::MatchLog,
    model::{Award, Game, GameMode, Profile, Rank},
    performance::BaselineKey,
};

const SECOND: Duration = Duration::from_secs(1);
const HISTORY_INTERVAL: Duration = Duration::from_secs(60);
const STEAM_DELAY: u64 = 12;
const MAX_LOOKUPS: usize = 4;
const PREFETCH_BATCH: usize = 10;
const PREFETCH_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
    pub names: HashMap<u32, String>,
    #[serde(default)]
    pub ranks: HashMap<u32, Rank>,
}

impl Library {
    fn merge(&mut self, games: impl IntoIterator<Item = Game>) -> bool {
        let before = self.games.clone();
        // The history endpoint can lag behind a direct match lookup.
        self.games.splice(..0, games);
        self.games.sort_by_key(|g| {
            (
                std::cmp::Reverse(g.id),
                g.roster.is_none(),
                !g.details_checked,
                g.timeline.is_none(),
                g.me.items.is_none(),
            )
        });
        self.games.dedup_by(|dup, kept| {
            if dup.id != kept.id {
                return false;
            }
            if kept.roster.is_none() {
                kept.me.award = kept.me.award.or(dup.me.award);
            }
            if kept.me.outcome.is_none() {
                kept.me.outcome = dup.me.outcome;
                if let Some(player) = kept
                    .roster
                    .iter_mut()
                    .flatten()
                    .find(|p| p.account == kept.me.account)
                {
                    player.outcome = kept.me.outcome;
                }
            }
            kept.match_mode = kept.match_mode.or(dup.match_mode);
            kept.ranked_badge = kept.ranked_badge.or(dup.ranked_badge);
            kept.ranked_delta = kept.ranked_delta.or(dup.ranked_delta);
            true
        });
        self.games
            .sort_by_key(|g| std::cmp::Reverse((g.start, g.id)));
        self.games.truncate(100);
        self.games != before
    }

    fn complete(&self, id: u64) -> bool {
        self.games.iter().any(|g| {
            g.id == id
                && g.roster.is_some()
                && g.details_checked
                && g.timeline.is_some()
                && g.me.items.is_some()
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncSource {
    Console,
    Ingest,
    History,
}

pub enum Event {
    Tick {
        source: SyncSource,
        finished: Option<u64>,
        hints: Vec<u64>,
    },
    History(anyhow::Result<Fetched<Vec<Game>>>),
    Details(u64, anyhow::Result<Option<Game>>),
    Prefetched(Vec<u64>, anyhow::Result<Vec<Game>>),
    Awards(Vec<u64>, anyhow::Result<Vec<(u64, Option<Award>)>>),
    Names(anyhow::Result<Vec<Profile>>),
    Ranks(anyhow::Result<Vec<(u32, Option<Rank>)>>),
    Baselines(BaselineKey, anyhow::Result<HeroAverages>),
}

fn monitor(path: Option<PathBuf>, helper: Option<PathBuf>, out: Sender<Event>) {
    let mut log = MatchLog::default();
    let mut ingest = IngestLog::default();
    loop {
        let data = path.as_ref().and_then(|p| log.poll(p).ok());
        let recently_written = path
            .as_ref()
            .and_then(|p| p.metadata().ok()?.modified().ok()?.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(120));
        let hints = helper.as_ref().and_then(|p| ingest.poll(p).ok());
        let source = if data.is_some() && recently_written {
            SyncSource::Console
        } else if hints.is_some() {
            SyncSource::Ingest
        } else {
            SyncSource::History
        };
        let finished = data.and_then(|ids| ids.into_iter().max());
        if out
            .send_blocking(Event::Tick {
                source,
                finished,
                hints: hints.unwrap_or_default(),
            })
            .is_err()
        {
            return;
        }
        thread::sleep(SECOND);
    }
}

struct Pending {
    from_console: bool,
    since: Option<Instant>,
    next: Instant,
    tried_steam: bool,
}

impl Pending {
    fn new(now: Instant, from_console: bool) -> Self {
        Self {
            from_console,
            since: None,
            next: now,
            tried_steam: false,
        }
    }

    fn request(&mut self, now: Instant) -> Option<bool> {
        if now < self.next {
            return None;
        }
        let age = now.duration_since(*self.since.get_or_insert(now)).as_secs();
        // Deadlock API limits Steam fallback to 3 requests per hour per IP.
        let steam = self.from_console && !self.tried_steam && age >= STEAM_DELAY;
        self.tried_steam |= steam;
        self.next = now
            + Duration::from_secs(match age {
                0..STEAM_DELAY => 4,
                STEAM_DELAY..60 => 10,
                60..300 => 30,
                _ => 90,
            });
        Some(steam)
    }
}

fn next_lookup(
    pending: &mut BTreeMap<u64, Pending>,
    loading: &HashSet<u64>,
    now: Instant,
) -> Option<(u64, bool)> {
    let (&id, wait) = pending
        .iter_mut()
        .rev()
        .filter(|(id, wait)| wait.next <= now && !loading.contains(id))
        .min_by_key(|(_, wait)| (!wait.from_console, wait.next))?;
    wait.request(now).map(|steam| (id, steam))
}

enum Prefetch {
    Off,
    Paused,
    Due(Instant),
    Loading,
}

pub struct Feed {
    pub account: u32,
    pub book: Library,
    pub averages: Averages,
    pub selected: Option<u64>,
    pub new_match: Option<u64>,
    pub source: SyncSource,
    pub refreshing: bool,
    pub offline: bool,
    pub save_error: bool,
    pub cache_unreadable: bool,
    unsaved: bool,
    pub loading: HashSet<u64>,
    pending: BTreeMap<u64, Pending>,
    next_history: Instant,
    history_retry: Option<Backoff>,
    history_validator: Option<Validator>,
    failed: HashMap<u64, Backoff>,
    prefetch: Prefetch,
    unreturned: HashSet<u64>,
    awards_loading: bool,
    awards_seen: HashSet<u64>,
    ranks_fetched: HashSet<u32>,
    names_fetched: HashSet<u32>,
    names_failed: bool,
    baselines_loading: HashSet<BaselineKey>,
    tx: Sender<Event>,
}

impl Feed {
    pub fn connect(account: u32, local: &Local, averages: Averages) -> (Self, Receiver<Event>) {
        let path = local
            .log
            .clone()
            .filter(|_| local.detected.is_none_or(|id| account == id));
        Self::start(account, local, averages, path, local.ingest_path(account))
    }

    pub fn visit(account: u32, local: &Local, averages: Averages) -> (Self, Receiver<Event>) {
        let (mut feed, rx) = Self::start(account, local, averages, None, None);
        feed.prefetch = Prefetch::Off;
        (feed, rx)
    }

    fn start(
        account: u32,
        local: &Local,
        averages: Averages,
        path: Option<PathBuf>,
        helper: Option<PathBuf>,
    ) -> (Self, Receiver<Event>) {
        let (tx, rx) = async_channel::unbounded();
        let out = tx.clone();
        thread::spawn(move || monitor(path, helper, out));
        let cached = local.load::<Library>(&format!("{account}.json"));
        let cache_unreadable = cached.is_err();
        let book = cached.ok().flatten().unwrap_or_default();
        let mut feed = Self::from_cache(account, book, averages, tx);
        feed.cache_unreadable = cache_unreadable;
        feed.fetch();
        (feed, rx)
    }

    fn from_cache(account: u32, book: Library, averages: Averages, tx: Sender<Event>) -> Self {
        Self {
            account,
            selected: book.games.first().map(|g| g.id),
            new_match: None,
            book,
            averages,
            tx,
            source: SyncSource::History,
            refreshing: false,
            offline: false,
            save_error: false,
            cache_unreadable: false,
            unsaved: false,
            next_history: Instant::now(),
            history_retry: None,
            history_validator: None,
            loading: HashSet::new(),
            pending: BTreeMap::new(),
            failed: HashMap::new(),
            prefetch: Prefetch::Paused,
            unreturned: HashSet::new(),
            awards_loading: false,
            awards_seen: HashSet::new(),
            ranks_fetched: HashSet::new(),
            names_fetched: HashSet::new(),
            names_failed: false,
            baselines_loading: HashSet::new(),
        }
    }

    pub fn game(&self) -> Option<&Game> {
        self.book.games.iter().find(|g| Some(g.id) == self.selected)
    }

    pub fn pending(&self) -> Option<u64> {
        self.pending
            .iter()
            .rev()
            .find_map(|(&id, wait)| wait.from_console.then_some(id))
    }

    fn reconcile_selection(&mut self, previous: Option<u64>) {
        let latest = self.book.games.first().map(|g| g.id);
        if self.game().is_none() {
            self.selected = latest;
            self.new_match = None;
        } else if latest != previous {
            self.ranks_fetched.remove(&self.account);
            self.new_match = latest.filter(|id| Some(*id) != self.selected);
        }
    }

    pub fn select(&mut self, id: u64) {
        if self.new_match == Some(id) {
            self.new_match = None;
        }
        self.selected = Some(id);
        self.details(id, false);
        self.retry_names();
        self.fetch_selected_people();
    }

    fn retry_names(&mut self) {
        if self.names_failed {
            self.names_failed = false;
            self.names_fetched.clear();
        }
    }

    fn fetch_selected_people(&mut self) {
        if let Some(game) = self.game() {
            let ids: Vec<u32> = game.players().iter().map(|p| p.account).collect();
            self.fetch_people(ids, false);
        }
    }

    fn fetch_people(&mut self, ids: impl IntoIterator<Item = u32>, force: bool) {
        let mut seen = HashSet::new();
        let ids: Vec<u32> = ids
            .into_iter()
            .filter(|&id| id != 0 && seen.insert(id))
            .collect();
        let unranked: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| self.ranks_fetched.insert(id) || force)
            .collect();
        let unnamed: Vec<u32> = ids
            .into_iter()
            .filter(|id| force || !self.book.names.contains_key(id))
            .filter(|&id| self.names_fetched.insert(id) || force)
            .collect();
        if !unranked.is_empty() {
            self.send(move || Event::Ranks(api::ranks(&unranked)));
        }
        if !unnamed.is_empty() {
            self.send(move || Event::Names(api::profiles(&unnamed)));
        }
    }

    fn send(&self, fetch: impl FnOnce() -> Event + Send + 'static) {
        if self.tx.is_closed() {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send_blocking(fetch());
        });
    }

    fn details(&mut self, id: u64, steam: bool) {
        if self.book.complete(id) || self.loading.len() >= MAX_LOOKUPS || !self.loading.insert(id) {
            return;
        }
        let account = self.account;
        let listed = self.book.games.iter().any(|g| g.id == id);
        self.send(move || {
            let result = if listed && !steam {
                api::listed_scoreboard(id, account)
            } else {
                api::scoreboard(id, account, steam)
            };
            Event::Details(id, result)
        });
    }

    fn sync_selected(&mut self, now: Instant) {
        if let Some(id) = self.selected
            && !self.pending.contains_key(&id)
            && self.failed.get(&id).is_none_or(|wait| wait.due(now))
        {
            self.details(id, false);
        }
    }

    fn history(&mut self) {
        if !self.refreshing {
            self.refreshing = true;
            self.next_history = Instant::now() + HISTORY_INTERVAL;
            let account = self.account;
            let known = self.history_validator.clone();
            self.send(move || Event::History(api::history(account, known.as_ref())));
        }
    }

    fn awards(&mut self) {
        if self.awards_loading {
            return;
        }
        let ids: Vec<u64> = self
            .book
            .games
            .iter()
            .filter(|g| {
                !g.details_checked && g.me.award.is_none() && !self.awards_seen.contains(&g.id)
            })
            .map(|g| g.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        self.awards_loading = true;
        let account = self.account;
        self.send(move || {
            let result = api::awards(account, &ids);
            Event::Awards(ids, result)
        });
    }

    fn sync_baselines(&mut self) {
        let rank = self.book.ranks.get(&self.account).copied();
        let mut keys = HashSet::new();
        for game in &self.book.games {
            let mode = game.game_mode();
            let Some(key) = BaselineKey::scope(mode, None) else {
                continue;
            };
            keys.insert(key);
            if mode == GameMode::Ranked
                && let Some(rank) = rank
            {
                keys.insert(BaselineKey {
                    mode,
                    tier: Some(rank.tier()),
                });
            }
        }
        let requested: Vec<_> = keys
            .into_iter()
            .filter(|key| self.averages.due(*key))
            .filter(|key| self.baselines_loading.insert(*key))
            .collect();
        for key in requested {
            self.send(move || Event::Baselines(key, api::baselines(key)));
        }
    }

    pub fn refresh(&mut self) {
        if !self.refreshing {
            self.averages.retry_now();
            self.history_retry = None;
            self.failed.clear();
            self.fetch();
        }
    }

    fn fetch(&mut self) {
        self.awards_seen.clear();
        self.ranks_fetched.clear();
        self.names_fetched.clear();
        self.history();
        self.awards();
        if let Some(id) = self.selected {
            self.details(id, false);
        }
        if let Some(id) = self.pending() {
            self.details(id, false);
        }
        let mut ids = vec![self.account];
        if let Some(game) = self.game() {
            ids.extend(
                game.players()
                    .iter()
                    .filter(|p| p.account != self.account)
                    .map(|p| p.account),
            );
        }
        self.fetch_people(ids, true);
        self.sync_baselines();
    }

    fn tick(&mut self, finished: Option<u64>, hints: Vec<u64>) {
        let now = Instant::now();
        let latest = self.book.games.first().map_or(0, |g| g.id);
        for id in hints {
            if id >= latest && !self.book.complete(id) {
                self.pending
                    .entry(id)
                    .or_insert_with(|| Pending::new(now, false));
            }
        }
        if let Some(id) = finished
            && id >= latest
            && !self.book.complete(id)
        {
            self.pending.insert(id, Pending::new(now, true));
        }
        self.pending.retain(|_, wait| {
            let timeout = if wait.from_console { 3600 } else { 60 };
            wait.since
                .is_none_or(|since| now.duration_since(since).as_secs() < timeout)
        });
        if self.loading.len() < MAX_LOOKUPS
            && let Some((id, steam)) = next_lookup(&mut self.pending, &self.loading, now)
        {
            self.details(id, steam);
        }
        self.sync_selected(now);
        if now >= self.next_history || self.history_retry.as_ref().is_some_and(|r| r.due(now)) {
            self.history();
        }
        self.prefetch(now);
    }

    fn prefetch(&mut self, now: Instant) {
        let due = matches!(self.prefetch, Prefetch::Due(at) if at <= now);
        let busy =
            self.refreshing || !self.loading.is_empty() || !self.baselines_loading.is_empty();
        if !due || busy {
            return;
        }
        let ids = self.prefetch_batch();
        if ids.is_empty() {
            return;
        }
        self.prefetch = Prefetch::Loading;
        let account = self.account;
        self.send(move || {
            let result = api::scoreboards(&ids, account);
            Event::Prefetched(ids, result)
        });
    }

    fn prefetch_batch(&self) -> Vec<u64> {
        let games = &self.book.games;
        let selected = games
            .iter()
            .position(|g| Some(g.id) == self.selected)
            .unwrap_or_default();
        let (newer, older) = games.split_at(selected);
        older
            .iter()
            .chain(newer)
            .map(|g| g.id)
            .filter(|id| {
                !self.book.complete(*id)
                    && !self.pending.contains_key(id)
                    && !self.unreturned.contains(id)
            })
            .take(PREFETCH_BATCH)
            .collect()
    }

    pub fn apply(&mut self, event: Event, local: &Local) -> bool {
        let previous = self.book.games.first().map(|g| g.id);
        match event {
            Event::Tick {
                source,
                finished,
                hints,
            } => {
                let before = (
                    self.source,
                    self.pending(),
                    self.refreshing,
                    self.loading.len(),
                );
                self.source = source;
                self.tick(finished, hints);
                return before
                    != (
                        self.source,
                        self.pending(),
                        self.refreshing,
                        self.loading.len(),
                    );
            }
            Event::History(result) => {
                self.refreshing = false;
                let was_offline = self.offline;
                self.offline = result.is_err();
                let history = match result {
                    Ok(history) => history,
                    Err(error) => {
                        self.history_retry = Some(Backoff::after(
                            self.history_retry.as_ref(),
                            api::retry(&error),
                            Instant::now(),
                        ));
                        return true;
                    }
                };
                if let Fetched::Changed { body, validator } = history {
                    self.unsaved |= self.book.merge(body);
                    self.history_validator = validator;
                }
                self.history_retry = None;
                let now = Instant::now();
                self.failed.values_mut().for_each(|wait| wait.wake(now));
                if matches!(self.prefetch, Prefetch::Paused) {
                    self.prefetch = Prefetch::Due(now);
                }
                if was_offline {
                    self.retry_names();
                }
                self.fetch_selected_people();
                self.awards();
            }
            Event::Details(id, result) => {
                self.loading.remove(&id);
                let retry = match result {
                    Ok(Some(game)) => {
                        self.failed.remove(&id);
                        let ids = game.players().iter().map(|p| p.account).collect::<Vec<_>>();
                        self.fetch_people(ids, !self.book.complete(id));
                        self.unsaved |= self.book.merge([game]);
                        None
                    }
                    Ok(None) => {
                        self.pending.remove(&id);
                        Some(Retry::Scheduled)
                    }
                    Err(error) => Some(api::retry(&error)),
                };
                if let Some(retry) = retry {
                    let wait = Backoff::after(self.failed.get(&id), retry, Instant::now());
                    self.failed.insert(id, wait);
                }
            }
            Event::Prefetched(requested, result) => {
                let Ok(games) = result else {
                    self.prefetch = Prefetch::Paused;
                    return false;
                };
                self.prefetch = Prefetch::Due(Instant::now() + PREFETCH_INTERVAL);
                self.unreturned.extend(
                    requested
                        .into_iter()
                        .filter(|id| !games.iter().any(|g| g.id == *id)),
                );
                if games.is_empty() {
                    return false;
                }
                self.unsaved |= self.book.merge(games);
                self.fetch_selected_people();
            }
            Event::Awards(requested, result) => {
                self.awards_loading = false;
                let Ok(rows) = result else {
                    return false;
                };
                self.awards_seen.extend(requested);
                let mut changed = false;
                for (id, award) in rows {
                    if award.is_some()
                        && let Some(game) = self.book.games.iter_mut().find(|g| g.id == id)
                        && !game.details_checked
                        && game.me.award != award
                    {
                        game.me.award = award;
                        changed = true;
                    }
                }
                self.awards();
                if !changed {
                    return false;
                }
                self.unsaved = true;
            }
            Event::Names(result) => {
                let Ok(profiles) = result else {
                    self.names_failed = true;
                    return false;
                };
                for Profile { account, name } in profiles {
                    if self.book.names.get(&account) != Some(&name) {
                        self.book.names.insert(account, name);
                        self.unsaved = true;
                    }
                }
            }
            Event::Ranks(result) => {
                let Ok(rows) = result else {
                    return false;
                };
                let mut changed = false;
                for (account, rank) in rows {
                    match rank {
                        Some(rank) => {
                            if self.book.ranks.insert(account, rank) != Some(rank) {
                                changed = true;
                            }
                        }
                        None => {
                            if self.book.ranks.remove(&account).is_some() {
                                changed = true;
                            }
                        }
                    }
                }
                if !changed {
                    return false;
                }
                self.unsaved = true;
            }
            Event::Baselines(key, result) => {
                self.baselines_loading.remove(&key);
                return self.averages.record(key, result, local);
            }
        }
        self.reconcile_selection(previous);
        let latest = self.book.games.first().map(|g| g.id);
        self.pending
            .retain(|&id, _| Some(id) >= latest && !self.book.complete(id));
        self.sync_selected(Instant::now());
        self.sync_baselines();
        if self.unsaved && !self.cache_unreadable {
            self.save_error = local
                .save(&format!("{}.json", self.account), &self.book)
                .is_err();
            self.unsaved = self.save_error;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Player, Team},
        performance::HeroBaseline,
    };
    use serde_json::json;

    fn cached_roster() -> Game {
        let me = json!({
            "account": 1, "hero": 6, "team": "Amber", "kills": 8, "deaths": 1,
            "assists": 4, "souls": 32000, "last_hits": 5
        });
        serde_json::from_value(json!({
            "id": 2, "start": 200, "duration": 123, "winner": "Amber", "mode": 1,
            "me": me, "roster": [me]
        }))
        .unwrap()
    }

    #[test]
    fn new_matches_wait_for_the_reader_and_only_the_latest_needs_acknowledgement() {
        let (tx, _) = async_channel::unbounded();
        let mut feed = Feed::from_cache(1, Library::default(), Averages::default(), tx);
        let mut game = cached_roster();
        game.details_checked = true;
        game.me.items = Some(vec![]);
        game.timeline = Some(vec![]);
        feed.book.merge([game.clone()]);
        feed.reconcile_selection(None);
        assert_eq!((feed.selected, feed.new_match), (Some(2), None));
        for id in [3, 4] {
            game.id = id;
            game.start += 300;
            feed.book.merge([game.clone()]);
            feed.reconcile_selection(Some(id - 1));
            assert_eq!((feed.selected, feed.new_match), (Some(2), Some(id)));
        }
        feed.select(3);
        assert_eq!(feed.new_match, Some(4));
        feed.select(4);
        feed.reconcile_selection(Some(4));
        assert_eq!((feed.selected, feed.new_match), (Some(4), None));
        feed.select(2);
        feed.book.games.pop();
        feed.reconcile_selection(Some(4));
        assert_eq!((feed.selected, feed.new_match), (Some(4), None));
    }

    fn listed(id: u64) -> Game {
        Game {
            id,
            start: 100 * i64::try_from(id).unwrap(),
            roster: None,
            ..cached_roster()
        }
    }

    fn scoreboard(id: u64) -> Game {
        let mut game = Game {
            details_checked: true,
            timeline: Some(vec![]),
            ..listed(id)
        };
        game.me.items = Some(vec![]);
        game.roster = Some(vec![game.me.clone()]);
        game
    }

    fn feed_with_prefetch_under_way(local: &Local) -> (Feed, Vec<u64>) {
        let (tx, _) = async_channel::unbounded();
        let mut feed = Feed::from_cache(1, Library::default(), Averages::default(), tx);
        feed.cache_unreadable = true;
        feed.book.merge([scoreboard(20)]);
        feed.history();
        feed.apply(changed_history((1..=20).map(listed).collect()), local);
        feed.baselines_loading.clear();
        let batch = feed.prefetch_batch();
        feed.tick(None, vec![]);
        assert!(matches!(feed.prefetch, Prefetch::Loading));
        (feed, batch)
    }

    #[test]
    fn opening_a_match_starts_its_own_lookup_while_that_match_is_being_prefetched() {
        let local = Local::discover();
        let (mut feed, batch) = feed_with_prefetch_under_way(&local);
        assert_eq!(batch, (10..=19).rev().collect::<Vec<_>>());
        assert!(feed.loading.is_empty());
        feed.select(15);
        assert!(feed.loading.contains(&15));
    }

    #[test]
    fn matches_the_bulk_endpoint_does_not_return_are_not_prefetched_again() {
        let local = Local::discover();
        let (mut feed, batch) = feed_with_prefetch_under_way(&local);
        feed.apply(Event::Prefetched(batch, Ok(vec![scoreboard(19)])), &local);
        feed.refresh();
        feed.apply(changed_history((1..=20).map(listed).collect()), &local);
        assert_eq!(feed.prefetch_batch(), (1..=9).rev().collect::<Vec<_>>());
    }

    #[test]
    fn old_scoreboard_stays_visible_but_needs_an_award_lookup() {
        let mut book = Library::default();
        book.merge([cached_roster()]);
        book.merge([Game {
            roster: None,
            ..cached_roster()
        }]);
        assert_eq!(book.games[0].players()[0].kills, 8);
        assert!(!book.complete(2), "skipped award lookup for old roster");
    }

    #[test]
    fn refreshed_badges_replace_the_old_roster_and_survive_history() {
        let mut book = Library::default();
        book.merge([cached_roster()]);
        let mut fresh = cached_roster();
        fresh.details_checked = true;
        fresh.timeline = Some(vec![]);
        fresh.me.award = Some(Award::Mvp);
        fresh.me.items = Some(vec![]);
        fresh.roster = Some(vec![fresh.me.clone()]);
        book.merge([fresh]);
        book.merge([Game {
            roster: None,
            ..cached_roster()
        }]);
        assert_eq!(book.games[0].players()[0].award, Some(Award::Mvp));
        assert!(book.complete(2));
    }

    #[test]
    fn previous_cache_keeps_roster_visible_until_new_stats_arrive() {
        let mut game = serde_json::to_value(cached_roster()).unwrap();
        game["awards_checked"] = json!(true);
        game["roster"][0]["award"] = json!("Mvp");
        let mut book = Library::default();
        book.merge([serde_json::from_value(game).unwrap()]);
        assert_eq!(book.games[0].players()[0].award, Some(Award::Mvp));
        assert!(!book.complete(2));
    }

    #[test]
    fn legacy_scoreboard_refreshes_once_even_with_empty_timeline_and_inventory() {
        let mut book = Library::default();
        let legacy = Game {
            details_checked: true,
            ..cached_roster()
        };
        book.merge([legacy.clone()]);
        assert!(!book.complete(2));
        let old = Game {
            timeline: Some(vec![]),
            ..legacy
        };
        book.merge([old.clone()]);
        assert!(!book.complete(2));
        let mut refreshed = old.clone();
        refreshed.me.items = Some(vec![]);
        refreshed.roster = Some(vec![refreshed.me.clone()]);
        book.merge([refreshed]);
        book.merge([old]);
        let saved = serde_json::to_vec(&book).unwrap();
        let reloaded: Library = serde_json::from_slice(&saved).unwrap();
        assert!(reloaded.complete(2));
    }

    #[test]
    fn history_refresh_preserves_sidebar_award_before_scoreboard_loads() {
        let mut book = Library::default();
        let mut with_award = Game {
            roster: None,
            ..cached_roster()
        };
        with_award.me.award = Some(Award::Mvp);
        with_award.me.kills = 1;
        book.merge([with_award]);
        book.merge([Game {
            roster: None,
            ..cached_roster()
        }]);
        assert_eq!(book.games[0].me.kills, 8);
        assert_eq!(book.games[0].me.award, Some(Award::Mvp));
        assert!(book.games[0].roster.is_none());
    }

    #[test]
    fn bulk_awards_do_not_mark_old_or_missing_scoreboards_complete() {
        let mut missing_roster = Library::default();
        let mut summary = Game {
            roster: None,
            ..cached_roster()
        };
        summary.me.award = Some(Award::KeyPlayer);
        missing_roster.merge([summary]);
        assert!(!missing_roster.complete(2));

        let mut old_roster = Library::default();
        let mut stale = cached_roster();
        stale.me.award = Some(Award::Mvp);
        old_roster.merge([stale]);
        assert!(!old_roster.complete(2));
    }

    #[test]
    fn late_profile_refresh_preserves_scoreboard_and_newer_matches() {
        let me = Player {
            account: 1,
            hero: 6,
            team: Team::Amber,
            kills: 8,
            deaths: 1,
            assists: 4,
            souls: 32000,
            last_hits: 5,
            damage: Some(35000),
            healing: None,
            level: None,
            denies: None,
            damage_taken: None,
            boss_damage: None,
            outcome: None,
            award: None,
            items: None,
        };
        let summary = Game {
            id: 2,
            start: 200,
            duration: 123,
            winner: Team::Amber,
            mode: 1,
            match_mode: None,
            me: me.clone(),
            roster: None,
            timeline: None,
            details_checked: false,
            ranked_badge: None,
            ranked_delta: None,
        };
        let mut book = Library::default();
        book.merge([Game {
            roster: Some(vec![me]),
            ..summary.clone()
        }]);
        book.merge([Game {
            id: 1,
            start: 100,
            ..summary.clone()
        }]);
        book.merge([summary.clone(), summary]);
        assert_eq!(book.games.iter().map(|g| g.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(book.games[0].players()[0].kills, 8);
    }

    #[test]
    fn merge_backfills_and_preserves_match_mode_without_losing_roster() {
        let me = Player {
            account: 1,
            hero: 6,
            team: Team::Amber,
            kills: 8,
            deaths: 1,
            assists: 4,
            souls: 32000,
            last_hits: 5,
            damage: Some(35000),
            healing: None,
            level: None,
            denies: None,
            damage_taken: None,
            boss_damage: None,
            outcome: None,
            award: None,
            items: None,
        };
        let base = |id, start, match_mode, with_roster: bool| Game {
            id,
            start,
            duration: 1200,
            winner: Team::Amber,
            mode: 1,
            match_mode,
            me: me.clone(),
            roster: with_roster.then(|| vec![me.clone()]),
            timeline: None,
            details_checked: false,
            ranked_badge: None,
            ranked_delta: None,
        };

        let mut book = Library::default();
        book.merge([
            base(10, 100, None, true),
            base(20, 200, Some(4), false),
            base(30, 300, Some(4), true),
            base(40, 400, None, false),
        ]);
        book.merge([
            base(10, 100, Some(4), false),
            base(20, 200, None, true),
            base(30, 300, None, false),
            base(40, 400, Some(1), false),
        ]);

        assert_eq!(
            book.games.iter().map(|g| g.id).collect::<Vec<_>>(),
            [40, 30, 20, 10]
        );
        assert_eq!(book.games[0].match_mode, Some(1));
        assert!(book.games[0].roster.is_none());

        assert_eq!(book.games[1].match_mode, Some(4));
        assert_eq!(book.games[1].players().len(), 1);

        assert_eq!(book.games[2].match_mode, Some(4));
        assert_eq!(book.games[2].players().len(), 1);

        assert_eq!(book.games[3].match_mode, Some(4));
        assert_eq!(book.games[3].players()[0].kills, 8);
    }

    #[test]
    fn merge_backfills_ranked_badge_and_delta_from_history() {
        let mut book = Library::default();
        book.merge([cached_roster()]);
        let mut history = cached_roster();
        history.roster = None;
        history.match_mode = Some(4);
        history.ranked_badge = Rank::from_badge(43);
        history.ranked_delta = Some(350);
        book.merge([history]);
        assert_eq!(book.games[0].ranked_badge, Rank::from_badge(43));
        assert_eq!(book.games[0].ranked_delta, Some(350));
        assert!(book.games[0].roster.is_some());
    }

    #[test]
    fn console_has_priority_and_every_helper_gets_a_turn() {
        let now = Instant::now();
        let mut pending: BTreeMap<_, _> =
            (2..=13).map(|id| (id, Pending::new(now, false))).collect();
        pending.insert(1, Pending::new(now, true));
        let loading = HashSet::<u64>::new();
        let lookups: Vec<_> = (0..20)
            .filter_map(|s| {
                let current = now + SECOND * s;
                next_lookup(&mut pending, &loading, current)
            })
            .collect();
        assert_eq!(lookups[0], (1, false));
        assert_eq!(
            lookups
                .iter()
                .map(|&(id, _)| id)
                .collect::<HashSet<_>>()
                .len(),
            13
        );
        assert!(lookups.contains(&(1, true)));
        assert!(!lookups.iter().any(|(id, steam)| *id != 1 && *steam));
    }

    #[test]
    fn queued_hint_gets_a_full_retry_window_after_waiting_for_capacity() {
        let start = Instant::now();
        let mut pending = Pending::new(start, false);
        let first = start + SECOND * 65;
        assert_eq!(pending.request(first), Some(false));
        assert_eq!(pending.request(first + SECOND * 4), Some(false));
    }

    #[test]
    fn finished_game_checks_now_then_uses_steam_once() {
        let start = Instant::now();
        let mut pending = Pending::new(start, true);
        let lookups: Vec<_> = (0..180)
            .filter_map(|s| pending.request(start + SECOND * s).map(|steam| (s, steam)))
            .collect();
        assert_eq!(lookups[0], (0, false));
        assert_eq!(
            lookups
                .iter()
                .filter(|(_, steam)| *steam)
                .collect::<Vec<_>>(),
            [&(12, true)]
        );
    }

    #[test]
    fn legacy_cached_library_without_ranks_deserializes() {
        let library: Library = serde_json::from_value(json!({
            "games": [],
            "names": {"1": "Player"},
            "baselines": {}
        }))
        .unwrap();
        assert!(library.ranks.is_empty());
        assert_eq!(library.names.get(&1).map(String::as_str), Some("Player"));
    }

    #[test]
    fn ranks_event_inserts_removes_and_skips_unchanged_updates() {
        let (tx, _) = async_channel::unbounded();
        let mut feed = Feed::from_cache(1, Library::default(), Averages::default(), tx);
        feed.cache_unreadable = true;
        let local = Local::discover();
        let phantom = Rank::from_badge(93).unwrap();
        let eternus = Rank::from_badge(116).unwrap();

        assert!(feed.apply(
            Event::Ranks(Ok(vec![(1, Some(phantom)), (2, Some(eternus)), (3, None)])),
            &local,
        ));
        assert_eq!(feed.book.ranks.get(&1), Some(&phantom));
        assert_eq!(feed.book.ranks.get(&2), Some(&eternus));
        assert!(!feed.book.ranks.contains_key(&3));

        assert!(!feed.apply(
            Event::Ranks(Ok(vec![(1, Some(phantom)), (3, None)])),
            &local,
        ));

        assert!(feed.apply(Event::Ranks(Ok(vec![(2, None)])), &local));
        assert!(!feed.book.ranks.contains_key(&2));

        assert!(!feed.apply(Event::Ranks(Err(anyhow::anyhow!("network"))), &local));
    }

    fn changed_history(body: Vec<Game>) -> Event {
        Event::History(Ok(Fetched::Changed {
            body,
            validator: None,
        }))
    }

    #[test]
    fn unchanged_history_recovers_from_offline_and_keeps_matches() {
        let (tx, _) = async_channel::unbounded();
        let mut feed = Feed::from_cache(1, Library::default(), Averages::default(), tx);
        feed.cache_unreadable = true;
        let local = Local::discover();
        let validator: Validator = serde_json::from_value(json!("W/\"a\"")).unwrap();
        feed.apply(
            Event::History(Ok(Fetched::Changed {
                body: vec![cached_roster()],
                validator: Some(validator),
            })),
            &local,
        );
        feed.refreshing = true;
        assert!(feed.apply(Event::History(Err(anyhow::anyhow!("network"))), &local));
        assert!(feed.offline && feed.history_validator.is_some());

        feed.refreshing = true;
        feed.failed
            .insert(2, Backoff::after(None, Retry::Scheduled, Instant::now()));
        feed.prefetch = Prefetch::Paused;
        assert!(feed.apply(Event::History(Ok(Fetched::Unchanged)), &local));
        assert!(!feed.refreshing && !feed.offline);
        assert!(matches!(feed.prefetch, Prefetch::Due(_)));
        assert!(feed.loading.contains(&2) && feed.awards_loading);
        assert_eq!(feed.book.games.len(), 1);
        assert!(feed.history_validator.is_some());
    }

    fn averages(complete: bool) -> HeroAverages {
        HeroAverages {
            heroes: HashMap::from([(
                6,
                HeroBaseline {
                    matches: 100,
                    kda: Some(3.),
                    souls_per_min: complete.then_some(600.),
                    damage_per_min: None,
                    objective_damage_per_min: None,
                    healing_per_min: None,
                },
            )]),
            complete,
        }
    }

    #[test]
    fn match_received_after_hero_averages_survives_a_relaunch() {
        let dir = tempfile::tempdir().unwrap();
        let local = Local::in_dir(dir.path().into());
        let (tx, _) = async_channel::unbounded();
        let mut feed = Feed::from_cache(1, Library::default(), Averages::load(&local), tx);
        let standard = BaselineKey::mode(GameMode::Standard);
        let game = Game {
            details_checked: true,
            timeline: Some(vec![]),
            me: Player {
                items: Some(vec![]),
                ..cached_roster().me
            },
            ..cached_roster()
        };

        feed.apply(Event::Baselines(standard, Ok(averages(true))), &local);
        feed.apply(changed_history(vec![game.clone()]), &local);

        assert!(!feed.save_error);
        let book: Library = local.load("1.json").unwrap().unwrap();
        assert_eq!(book.games, [game]);
        assert_eq!(
            Averages::load(&local).baselines().get(&standard),
            Some(&averages(true).heroes)
        );
    }

    #[test]
    fn partial_hero_averages_are_shown_but_never_saved_or_preferred() {
        let dir = tempfile::tempdir().unwrap();
        let local = Local::in_dir(dir.path().into());
        let mut store = Averages::default();
        let key = BaselineKey::mode(GameMode::Standard);

        assert!(store.record(key, Ok(averages(false)), &local));
        assert_eq!(store.baselines().get(&key), Some(&averages(false).heroes));
        assert!(Averages::load(&local).baselines().is_empty());
        assert!(!store.due(key));
        store.retry_now();
        assert!(store.due(key));

        assert!(store.record(key, Ok(averages(true)), &local));
        assert!(!store.record(key, Ok(averages(false)), &local));
        assert!(!store.record(key, Err(anyhow::anyhow!("network")), &local));
        assert_eq!(store.baselines().get(&key), Some(&averages(true).heroes));
    }
}
