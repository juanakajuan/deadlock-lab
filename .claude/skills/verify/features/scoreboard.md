# Sort both teams

A column header orders both team rosters by the same statistic.

## Sub-features

- `sort-stat` selects K, D, A, Souls, Damage or Healing.
- `sort-reverse` reverses the order in both rosters.

## How to get to it (user POV)

Open a match with a scoreboard. Click the same column title in either team header.

## Driving it with drive

Preconditions: [live baseline](README.md#live-baseline) with two complete teams and distinct known values per column.

- **Upper header.** Run `word Souls 1; sleep .4; snap high`. Both teams must sort independently from most souls to least.
- **Lower header.** Run `word Souls 2; sleep .4; snap low`. Both orders must reverse. The match ID and winning crown stay fixed.
- **Other stats.** Repeat in fresh runs with `word K 1`, `word D 1`, `word A 1`, `word Damage 1` and `word Healing 1`, followed by the same label with index 2. Capture both states for every column. K starts descending so its first click sorts ascending.

## Gotchas

Inspect the OCR targets first. Summary text or sort indicators can change word positions. Use the actual team header centers when needed. Missing values are dashes and stay last. All ties or missing stats cannot demonstrate reversal.
