# Browse match history

Select a finished match, check session/form overview and top heroes, and narrow the list by result, mode, hero or search.

## Sub-features

- `history-overview` shows the `Today` session card, `Last N` form (scoped by mode and hero), and the 3-tile `TOP HEROES` filter strip.
- `history-select` changes the active game (clicking a row or pressing `Up`/`Down` also switches `Hero stats` back to `Scoreboard`).
- `history-filter` combines `All`, `W` or `L` with a mode, hero dropdown (`All heroes`), or `TOP HEROES` tile, updates the `{visible} of {total} matches` count, and offers `Clear filters` when empty.
- `history-search` finds a match ID or hero name via `ID or hero` (`Ctrl+F`), unfocuses with `Enter`, and clears with `×` or `Escape`.

## How to get to it (user POV)

Use the left `Match history` sidebar. Click a match or press `Down` and `Up`. Click `W`, `L` or `All` beside the match counter, pick a mode or `TOP HEROES` tile, open `All heroes`, or press `Ctrl+F` to search by match ID or hero name. Press `Ctrl+R` or click `Refresh` in the toolbar to sync.

## Driving it with drive

Preconditions: [live baseline](README.md#live-baseline) with multiple matches and both results. Run these commands inside the baseline block. Inspect each PNG before accepting a result.

- **Keyboard.** Select the first of two visible rows before capturing `baseline.png`. Run `xdotool key Down; sleep .4; snap next; xdotool key Up; sleep .4; snap back`. The highlight and `MATCH #` number change together and return to baseline.
- **Mouse.** Run `word Defeat; sleep .4; snap selected` with a Victory selected and the first Defeat visible in the sidebar. Confirm the clicked row, detail outcome and match number agree.
- **Filters.** Click `W`, `L`, and `All` using their coordinates from `baseline.png` (`click X Y; sleep .4; snap wins|losses|all`). Check only victories, only defeats, then both in the list, and verify the `{visible} of {total} matches` counter updates. `All` clears only the result filter.
- **Mode and hero.** Click a mode segment with known matches, capture `snap mode`, and check the mode on each visible row. Restore `All modes`. Click a `TOP HEROES` tile or open `All heroes` and pick a hero, capture `snap hero`, and confirm every visible row shows that hero. Click the tile again or pick `All heroes` to restore.
- **Search and empty state.** Set `id` to the digits after `#` in the current header. Run `xdotool key ctrl+f; xdotool type --delay 80 "$id"; sleep .4; snap search`. Check for one row and the same match number. Run `xdotool key Escape; sleep .4; snap restored` and check the list returns. To verify the empty-state reset, search a non-matching string (e.g. `zzzzzz`), confirm `No matches for this search.`, click `word Clear`, and confirm the full list returns.

## Gotchas

The default empty profile has no rows. If the starting match is a defeat, use `word Victory` for the opposite row. Verify OCR hits belong to the sidebar. Avoid `word All` without checking coordinates or index: `All`, `All modes`, and `All heroes` all contain the token `All`, and single-letter `W`/`L` filters also work more reliably with `click X Y` from the current frame. `Escape` closes the `All heroes` menu first if open before clearing search text. Wait for any pending scoreboards instead of accepting a loading frame.
