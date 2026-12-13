# Browse match history

Select a finished match and narrow the list by result, mode, hero or search.

## Sub-features

- `history-select` changes the active game.
- `history-filter` combines All, W or L with a mode and hero.
- `history-search` finds a match ID or hero with Ctrl+F.

## How to get to it (user POV)

Use the left Match history list. Click a match or press Down and Up. Click W, L or All above the list.

## Driving it with drive

Preconditions: [live baseline](README.md#live-baseline) with multiple matches and both results. Run these commands inside the baseline block. Inspect each PNG before accepting a result.

- **Keyboard.** Select the first of two visible rows before capturing baseline.png. Run `xdotool key Down; sleep .4; snap next; xdotool key Up; sleep .4; snap back`. The highlight and MATCH number change together and return to baseline.
- **Mouse.** Run `word Defeat; sleep .4; snap selected` with a Victory selected and the first Defeat visible in the sidebar. Confirm the clicked row, detail outcome and match number agree.
- **Filters.** Run `word W; sleep .4; snap wins; word L; sleep .4; snap losses; word All; sleep .4; snap all`. Check only victories, only defeats, then both in the list. All clears only the result filter.
- **Mode and hero.** Click a mode with known matches. Capture `snap mode` and check the mode on each visible row. Restore All modes. Open All heroes, choose a hero and capture `snap hero`. Check that every row shows that hero. Restore All heroes.
- **Search.** Set `id` to the digits after # in the current header. Run `xdotool key ctrl+f; xdotool type --delay 80 "$id"; sleep .4; snap search`. Check for one row and the same match number. Run `xdotool key Escape; sleep .4; snap restored` and check the list returns.

## Gotchas

The default empty profile has no rows. If the starting match is a defeat, use `word Victory` for the opposite row. Verify the OCR hit belongs to the sidebar. Single-letter filters may need a labeled click from the current frame. Wait for any pending scoreboards instead of accepting a loading frame.
