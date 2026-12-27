# Deadlock Lab verification map

Start each journey with [drive](../SKILL.md#launch) from a clean account dialog. Use the corresponding page for every entry point. Report failures by ID, command and missing prerequisite. Keep separate proof for each path.

- [Account validation](validation.md) works without a published account.
- [Hero build editor](builds.md) works without a published account (needs xclip to read back copied build codes).
- [App scale settings](settings.md) works without a published account.
- [Match history](history.md) requires published wins and losses.
- [Scoreboard](scoreboard.md) requires a full match with distinct stats.
- [Copy match ID](copy.md) also requires xclip.
- [Match review](review.md) covers comparisons, timelines, records, rank progression, bookmarks and notes.

## Live baseline

Only use an approved numeric friend code in the exported variable `LAB_ACCOUNT`. The app sends IDs to deadlock-api.com and can fetch names. Never substitute the desktop user's Steam files. Paste the feature commands before the closing BASH line:

```bash
.claude/skills/verify/drive stdin <<'BASH'
[[ ${LAB_ACCOUNT:-} =~ ^[1-9][0-9]{0,9}$ ]]
xdotool type --delay 60 "$LAB_ACCOUNT"
xdotool key Return
expect_text loaded Scoreboard
test "$(<"$data/account")" = "$LAB_ACCOUNT"
snap baseline
BASH
```

Inspect baseline.png for the selected match and two rosters. The Scoreboard tab can appear before the rows load. Don't accept the tab alone. If the provider is slow, wait for the visible state with a longer bounded poll. A timeout, unavailable account, missing data or ambiguous label is not a pass. Record outcomes under the printed proof directory before sharing any conclusions.
