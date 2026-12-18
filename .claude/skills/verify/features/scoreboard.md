# Scoreboard

Inspect both team rosters, sort by any statistic, view final builds, match leaders and ranks, and open another player's match history.

## Sub-features

- `sort-group` switches between `Combat` and `More stats`.
- `sort-stat` selects `SOULS`, `K`, `D`, `A`, `PLYR DMG` (`DMG` below 1280px), `OBJ DMG` (`OBJ` below 1280px), or `HEALING` in `Combat`; or `LEVEL`, `LAST HITS`, `DENIES`, or `TAKEN` in `More stats`.
- `sort-reverse` reverses the order in both rosters.
- `final-builds` renders 3-category investment bars (Weapon, Spirit, Vitality) and the `ITEMS` column with hover tooltips.
- `leaders-and-badges` highlights match leaders (excluding Deaths and More stats), `YOU` beside `MVP`/`KEY PLAYER`/`KEY`, and player ranks (`Hero · Rank` subtitle and rank icon).
- `player-visit` clicks another player's name to open their match history and returns with `← Back` without changing `$data/account`.

## How to get to it (user POV)

Open a match with a scoreboard. The header bar shows `Combat` / `More stats` and `TEAM KILLS`. Click any column title in either team header to sort both rosters. Hover a player's build bars or equipped item tiles for details. Click another player's name to inspect their history, then click `← Back` in the top bar.

## Driving it with drive

Preconditions: [live baseline](README.md#live-baseline) with two complete teams and distinct known values per column.

- **Upper header.** Run `word SOULS 2; sleep .4; snap high` (index 1 is `SOULS` in the match banner above the tables). Both teams must sort independently from most souls to least.
- **Lower header.** Run `word SOULS 3; sleep .4; snap low`. Both orders must reverse. The match ID and winning crown stay fixed.
- **Other Combat stats.** Headers render in uppercase (`SOULS`, `K`, `D`, `A`, `PLYR DMG`, `OBJ DMG`, `HEALING`). Repeat with the matching uppercase token or frame coordinates for upper and lower headers (`HEALING` is also index 2 and 3 because the banner shows `HEALING`). `K` starts descending on initial load so its first click sorts ascending.
- **More stats.** Click `More stats` (`word More 1`) and capture `snap more`. Check both teams start at `LEVEL` descending. The columns are `LEVEL`, `LAST HITS`, `DENIES`, and `TAKEN`. Run `word TAKEN 1; sleep .4; snap taken_desc` and `word TAKEN 2; sleep .4; snap taken_asc`. Check each team's values separately in both directions. Click `Combat` (`word Combat 1`) and confirm both headers sort by `SOULS` descending (`COMBAT[0]`).
- **Final builds and badges.** Inspect `baseline.png` for the `ITEMS` column, 3-bar investment meters, match-leader icons, `YOU` badge on your row, award badges, and player rank icons. Hover an item tile or investment bar from `baseline.png` coordinates (`xdotool mousemove --window "$win" X Y; sleep .4; snap tooltip`) to verify tooltips.
- **Player drill-down.** Click a non-self player's name using its center from `baseline.png`. Confirm `← Back` appears in the toolbar and `test "$(<"$data/account")" = "$LAB_ACCOUNT"`. Click `word Back` and confirm the toolbar returns to `Deadlock Lab` with the previous view restored.

## Gotchas

`drive`'s `word` helper is case-sensitive and matches single OCR tokens. Use uppercase column labels (`SOULS`, `TAKEN`) or window-relative `click X Y` from the current PNG. `SOULS`, `DAMAGE`, and `HEALING` appear in the match banner before the team headers. Below 1280px width, team names shorten to `Amber` / `Sapphire` and headers shorten `PLYR DMG` -> `DMG`, `OBJ DMG` -> `OBJ`. Missing values are dashes and stay last. All ties or missing stats cannot demonstrate reversal.
