# Review and save a match

Start from the [live baseline](README.md#live-baseline) in History. Use a scored match with recorded events, earlier games on the same hero in the same mode and a complete scoreboard. Record its MATCH number. Use the [drive helpers](../SKILL.md#drive) to click the named controls in the current frame. Wait for each view to settle before capturing it.

## Review tabs

- **`compare`.** Click Compare and run `snap compare`. Check Personal comparison shows the performance score, the five stat ratios against hero averages, and this game's kills, deaths and assists alongside the earlier averages and differences.
- **`timeline`.** Click Timeline and run `snap timeline`. Check the souls advantage chart and timestamped match events for the selected match. An unavailable timeline does not verify recorded events.
- **`hero-stats`.** Click Hero stats and run `snap heroes`. Check for personal records and hero statistics across games, not a single roster. Return to Scoreboard.
- **`rank`.** Click Rank and run `snap rank`. Check for current and peak rank cards, 7 and 30 day rank point changes, a rank points line chart with win/loss markers, record per rank and ranked by hero tables. Rank requires ranked matches with reported rank progress; an empty or partial account can still verify the empty state and hidden-game note. Return to Scoreboard.

## Bookmarks and notes

1. **`bookmark`.** Click Bookmark beside the match number. Run `snap bookmarked` and check the button now reads Saved. Open Saved in the top bar (`word Saved 1` — once bookmarked, both the top bar tab and the match header button read `Saved`). Run `snap saved` and compare the sidebar and header numbers with the original.
2. **`saved-timeline`.** Open Timeline in Saved. Run `snap savedtimeline`. Compare the chart and event times with timeline.png. Hero stats is only available in History.
3. **`match-note`.** Click Add note. Check the match number in the editor. Run the following inside the baseline block:

   ```bash
   xdotool type --delay 60 review
   xdotool key Return
   sleep .4
   snap noted
   grep -Fq review "$data/saved-$LAB_ACCOUNT.json"
   ```

4. Switch to History and back to Saved. Run `snap reopened`. Check that the same row shows the note and the header offers Edit note.

The private home starts empty. Switching views checks the UI, not persistence across app restarts. The helper removes the private account files on exit.
