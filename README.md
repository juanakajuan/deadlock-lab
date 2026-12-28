# Deadlock Lab

A Rust and GPUI desktop tracker for finished Deadlock matches. Browse your last 100 published games, filter wins and losses, and sort both teams by kills, deaths, assists, souls, player damage, objective damage, or healing. Choose **More stats** to sort by level, last hits, denies, or player damage taken. The win rate uses your last 20 wins and losses for the selected mode and hero, excluding penalties and unscored games. The crown marks the winning team, not the team with more kills.

## Create a hero build

1. Choose **Builds** in the toolbar or the Steam account dialog. You don't need an account to create builds.
2. Choose a hero and name your build. The editor starts on **Dynamo**.
3. Select **Early game**, **Mid game**, **Late game** or **Situational**. Click shop items to add them. Use **Ctrl+F** to search. Hover over an item in the shop or buy order to see its effects, stats and components.
4. Use the arrows to reorder items or move them between stages. **×** removes an item. The core soul total credits components bought earlier and excludes situational picks.
5. Choose **Save build** or press **Ctrl+S** to save locally. Open **My builds** to edit a saved build. To import the current draft, choose **Copy build code** and select **Paste Build** in Deadlock's Builds menu for that hero.

Builds are shared across accounts on this device in `builds.json`. The app does not publish them. The clipboard code contains the hero, build name and ordered item groups, not your Steam account.

Build records match scored games on the same hero when every core pick is still equipped at the end. Newly released items count even before the app bundles their artwork. Older cached scoreboards stay visible while the app refreshes their inventories.

The editor checks the [Deadlock API item catalog](https://api.deadlock-api.com/v1/assets/items) when you open Builds, at most once an hour after a successful update. **Refresh items** checks again. If the service is unreachable, the app uses the last successful download or the shop bundled by `scripts/assets.py`. Refresh the bundled assets and rebuild for new artwork. Hover stats describe the current catalog, not the patch of a past match.

## Review your matches

- **Today** shows wins, losses, playtime and MVP awards for loaded matches that started today in local time. The session covers all modes, regardless of filters.
- Click a **Top Heroes** row to filter by that hero. Click it again to clear the filter, or choose **All heroes**. Press **Ctrl+F** to search the last 100 matches by hero name or part of a match ID. Press **Escape** to clear the search. The last 20 summary follows the mode and hero, not search or win/loss filters.
- **Scoreboard** marks the highest positive value in each combat column except deaths with a small sparkle. Tied players each get a sparkle. Hover over an item to see its name, cost and available shop stats. The orange, purple, and green bars show the value of equipped Weapon, Spirit, and Vitality items. All bars use the same scale for the match. Hover over the bars to see soul totals.
- **Performance score** appears in the match banner and history list for scored wins and losses. It compares KDA, souls/min, player damage/min, objective damage/min and healing/min with hero averages from Deadlock API. 50 is the hero average and 100 is double the average. Missing stats are left out instead of counted as zero, and ratios are capped at 2×. Ranked matches use the player's current rank tier when known; otherwise they fall back to all ranked games, and unranked modes use their own mode averages. A dash means hero averages or match stats are unavailable.
- **Coach** in History and Saved suggests a drill for a scored match. It compares six metrics with personal medians from up to 20 earlier scored games on the same hero in the same mode. Each metric needs three usable examples. The local rules prioritize deficits over 10%, weighting kill participation more heavily and healing and objective damage less heavily. When no such deficit stands out, Coach suggests a strength to maintain. Benchmarks can change as scoreboards load.
- **Track next 3 games** saves one goal per account. Progress uses the first three matching scored games in loaded history that started after you chose the goal. **End goal** clears it. Coach also highlights the largest observed change in team souls advantage that flipped the lead (or the largest swing if the lead never flipped) and a low hero-damage interval using archived samples. It compares identical time windows when three earlier archives qualify. These are prompts for review. Coach does not infer positions or ability availability, parse replay files or send data to an AI service.
- **Compare** shows how a match differs from earlier scored games on the same hero in the same mode and explains each stat's ratio to the hero average. A dash means data is missing. **Games used** shows how many earlier games contributed to each average.
- **Hero stats** shows records and hero performance for scored games in the selected mode. A fraction on a record shows how many games reported that stat. Best and worst labels require at least five games per hero and different win rates.
- **Rank** plots cumulative rank points over ranked match history with win/loss markers and rank-change badges. It shows current rank, peak rank, rank point changes over the last 7 and 30 days, a win/loss record per rank tier and a breakdown by hero. Rank data comes from each ranked match's reported rank progress and badge, is cached with the account's match history and works offline. Games without reported rank progress are hidden from the chart instead of being plotted as zero. Sidebar filters do not change this view.
- **Timeline** shows team souls at times when every player has a sample. Lead changes reflect observations, not exact crossover times. The event list includes recognized item purchases, objective destructions and Mid Boss kills when reported. Items absent from the bundled upgrade list are omitted.

Choose **Bookmark** or **Add note** to keep a match beyond the last 100 games. Press **Enter** to save a note or **Escape** to cancel. Open **Saved** to revisit a match. Click **Saved** in the match banner to remove it after confirmation. Each account has its own local `saved-<account>.json` file. A match saved before its scoreboard arrives can fill in while it remains in recent history.

When a new match arrives during review, **Open new match** appears in the toolbar. Clicking it returns to history, clears filters and opens the latest match.

## Run

On Linux, install the development packages for libxcb, libxkbcommon and libxkbcommon-x11, plus a Vulkan driver. On a fresh clone, use Python 3 with Pillow (including WebP support) to download the artwork and fonts before building:

```sh
python3 -m venv .venv
.venv/bin/pip install Pillow
.venv/bin/python scripts/assets.py
```

Start the app:

```sh
cargo run --locked
```

Use a current stable Rust toolchain. On Linux, GPUI needs a working Vulkan driver and a Wayland or X11 desktop. Keep `Cargo.lock` with the app. GPUI 0.2.2 uses a version of `xattr` that requires an older `libc` release on Linux.

The app looks for the most recently used Deadlock account in your Steam installation. Click the account in the upper right to switch using a Steam friend code, SteamID64, or numeric Steam profile URL. No Steam login or API key is required.

## Install or update the Linux desktop app

Complete the build setup above. Install Bash and `desktop-file-utils`. Run this command from the project root for the first install and after each change.

```sh
./scripts/deploy.sh
```

The script builds the release version from your local files. It installs the app in `~/.local/bin` and adds **Deadlock Lab** to your application menu. If the app is open, close it and start it again from the menu to use the new version.

## Get post-game updates

1. Leave Deadlock Lab open while you play. **Game log active** means Deadlock wrote to its console log in the last two minutes.
2. If you see **Log idle** or **Checking every minute** during a match, open Steam, right-click **Deadlock**, and select **Properties → General**. Append `-condebug` to the existing launch options and restart Deadlock before the next match. Select the local account in Deadlock Lab.
3. If you installed the game in another Steam library, point the app to the log yourself:

   ```sh
   DEADLOCK_LOG="/path/to/Deadlock/game/citadel/console.log" cargo run --locked
   ```

The tracker checks the log once per second for a match ID and a post-game event. It requests the match directly by **match ID**, without waiting for the profile list to change. A destroyed lobby also triggers a lookup. A match only appears after the API confirms your participation.

If you already use Deadlock API Ingest, the tracker also checks `$XDG_DATA_HOME/deadlock-api-ingest/fetched-salts.jsonl` for recent match IDs. It uses only the ID and timestamp, not the replay data. The helper runs on its own schedule, so this fallback can take several minutes. It does not require restarting a game in progress.

**Waiting for stats** means the app detected a match but has not received a scoreboard. It retries frequently at first, allows one Steam fallback after 12 seconds, and backs off for up to an hour. Profile history updates separately every minute. The log supplies IDs, not scores. If the provider has not received the results, the tracker cannot show them yet. If you missed the end of several games while the app was closed, the log shortcut prioritizes the latest one.

## Coaching data

For the active account, a background worker archives the complete [match metadata](https://api.deadlock-api.com/docs) for up to 100 recent games, newest first, then picks up new matches. It skips existing files, retries unavailable games while they remain in history and never requests a Steam fallback. Visiting another profile doesn't start collection. Set `DEADLOCK_NO_COLLECTION=1` to disable automatic collection.

The archive lives under `coaching-v1/<account>/<match>/` in the app data directory. Each `metadata.json.zst` preserves the original response, including other players' account IDs, stat samples, purchases, damage sources, deaths, paths and objectives when available. Archived games stay on disk after they leave history. To remove them, close the app and delete the corresponding directories. Disable collection to prevent backfill.

To collect one game for the selected account without opening the app, run:

```sh
deadlock-lab --collect-match MATCH_ID
deadlock-lab --collect-match MATCH_ID --replay
deadlock-lab --collect-match MATCH_ID --events
```

`--replay` saves a full Zstandard-compressed Source 2 demo as `match.dem.zst` while the replay is available. This can take hundreds of MB per game. The app fetches the replay location from Deadlock API and downloads from Valve over HTTP. It checks decompression and the demo header, which cannot authenticate the file. The app does not execute the replay.

`--events` works independently of the local demo. It submits the match ID and bundled SQL to Deadlock API. It uses shared query quota and the service creates public result URLs. It sends no local files. The command waits up to 15 minutes for the job and may fail if the demo expired or its schema differs. Rerun to retry. Metadata stays available independently.

A completed `events-v1/` contains the queries and Zstandard-compressed NDJSON for game clock changes, ultimate cooldowns, pawn positions and health sampled on updates at ticks divisible by 16, ability events, interruptions, failures, effects, kills, objectives and damage. Use `zstd -dc` to read either format. Replay coordinates retain their raw cell and offset fields. When the pawn's hero ID is absent, match the low 14 bits of `positions.default_controller` to `ultimates.entity_index` and check that the low 14 bits of `ultimates.hero_pawn` match `positions.entity_index`. Ignore invalid handles and spectator rows. Preserve tick and pause information when aligning events. Metadata path samples can drift from the game clock. Missing events or fields do not establish inactivity.

## Controls and storage

- When you close the window, the app saves its size and whether it was maximized. The next time you open the app, it restores these settings.
- **Up / Down** selects a match. **Ctrl+R** refreshes. **Tab** and **Shift+Tab** move between controls, and **Enter** or **Space** activates the outlined one. In an open menu, use **Up / Down** and **Enter**. Click the match number to copy it.
- Click another player's name on the scoreboard to see their match history. Select **Back** to return to the previous match. Your saved account stays the same. Local game log checks pause until you return.
- Click a scoreboard column twice to reverse the order. A dash means the provider did not return that statistic.
- **Cache unreadable** means the app has paused local match saves to protect the existing file. Restore access or move the affected account’s JSON file to a backup location, then restart the app.
- Set `DEADLOCK_ACCOUNT` to override account selection at startup.
- On Linux the app saves the selected account, recent matches, and player names in `$XDG_DATA_HOME/deadlock-lab`, or `~/.local/share/deadlock-lab` by default. It sends account and match IDs to [Deadlock API](https://api.deadlock-api.com/). For your own account it downloads the scoreboards of recent matches in the background, 10 per request, so they open without waiting. It does not upload logs, access game memory, or modify Steam files.

## Verify

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Run `cargo test --locked --test no_comments` to check all Rust files under `src/`. The lint allows Rust docs, legal headers, issue and RFC links, and reviewed comments about external behavior. `tests/no_comments.rs` matches each reviewed comment by exact path and text.

Run `cargo test --locked --test smooth_scroll` to check smooth-scrolling invariants across `src/ui/`. The guard ensures every scrollable pane is wired to `ScrollOverlay` and cached behind `AnyView::cached`, scroll ticks never invalidate the root view, and the Builds item shop stays virtualized with `uniform_list`.

To test the direct lookup, set `DEADLOCK_ACCOUNT` and `DEADLOCK_MATCH` to your numeric account and a published match you played. Run `cargo test --locked without_profile_history -- --ignored`. The two tests simulate a console end event and an ingest update with a stale console. Both ignore profile history and check the live scoreboard. Neither measures the time Valve takes to publish a new match.

## Design

[PRODUCT.md](PRODUCT.md) records who the app is for and its constraints. [DESIGN.md](DESIGN.md) records the visual system. Both follow the [Impeccable](https://github.com/pbakaus/impeccable) format. Read them before changing the interface.

## Artwork

Item icons, hero portraits, team emblems, the eye mark, cityscape, stat icons, and Radiance and Reaver fonts come from the [Deadlock API asset catalog](https://api.deadlock-api.com/v1/assets/heroes). Deadlock and its artwork belong to Valve. Fonts belong to their respective owners. This is an unofficial fan project. Review redistribution rights before publishing a build.

Cargo publication is disabled. Local packages include downloaded artwork and fonts; do not distribute them without permission.

The build embeds the downloaded assets. To refresh them, run `.venv/bin/python scripts/assets.py` and rebuild.

For replaying agent and verification failures, see the [agent eval guide](eval/README.md).
