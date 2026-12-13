# Deadlock Lab

A Rust and GPUI desktop tracker for finished Deadlock matches. Browse your last 100 published games, filter wins and losses, and sort both teams by kills, deaths, assists, souls, damage, or healing. Choose **More stats** to sort by level, last hits, denies, player damage taken, or objective damage. The win rate uses your last 20 wins and losses in the selected mode, excluding penalties and unscored games. The crown marks the winning team, not the team with more kills.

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

## Linux desktop icon

To show the eye icon in the task manager and add Deadlock Lab to the app menu, run these commands from the project root. They require Bash and `desktop-file-utils`.

```bash
cargo build --locked
binary=$(realpath "${CARGO_TARGET_DIR:-target}/debug/deadlock-lab")
desktop-file-install --dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications" \
  --set-key=Exec --set-value="\"${binary//%/%%}\"" \
  --set-key=Icon --set-value="$PWD/assets/eye.png" deadlock-lab.desktop
```

The launcher points to this checkout. Repeat the commands if you move it.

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

## Controls and storage

- **Up / Down** selects a match. **Ctrl+R** refreshes. Click the match number to copy it.
- Click a scoreboard column twice to reverse the order. A dash means the provider did not return that statistic.
- **Cache unreadable** means the app has paused local match saves to protect the existing file. Restore access or move the affected account’s JSON file to a backup location, then restart the app.
- Set `DEADLOCK_ACCOUNT` to override account selection at startup.
- On Linux the app saves the selected account, recent matches, and player names in `$XDG_DATA_HOME/deadlock-lab`, or `~/.local/share/deadlock-lab` by default. It sends account and match IDs to [Deadlock API](https://api.deadlock-api.com/). It does not upload logs, access game memory, or modify Steam files.

## Verify

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Run `cargo test --locked --test no_comments` to check all Rust files under `src/`. The lint allows Rust docs, legal headers, issue and RFC links, and reviewed comments about external behavior. `tests/no_comments.rs` matches each reviewed comment by exact path and text.

To test the direct lookup, set `DEADLOCK_ACCOUNT` and `DEADLOCK_MATCH` to your numeric account and a published match you played. Run `cargo test --locked without_profile_history -- --ignored`. The two tests simulate a console end event and an ingest update with a stale console. Both ignore profile history and check the live scoreboard. Neither measures the time Valve takes to publish a new match.

## Artwork

Hero portraits, team emblems, the eye mark, cityscape, stat icons, and Radiance and Reaver fonts come from the [Deadlock API asset catalog](https://api.deadlock-api.com/v1/assets/heroes). Deadlock and its artwork belong to Valve. Fonts belong to their respective owners. This is an unofficial fan project. Review redistribution rights before publishing a build.

Cargo publication is disabled. Local packages include downloaded artwork and fonts; do not distribute them without permission.

The build embeds the downloaded assets. To refresh them, run `.venv/bin/python scripts/assets.py` and rebuild.
