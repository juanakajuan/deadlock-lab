# Hero build editor

Create, edit, save, export, and delete hero item builds across buy-order stages.

## Sub-features

- `builds-open` opens the Builds view from the first-run account dialog or the top bar without requiring a Steam account.
- `builds-shop-and-order` searches/filters the item shop (`All`, `Weapon`, `Spirit`, `Vitality`, `Ctrl+F`) and adds items to the selected stage (`EARLY GAME`, `MID GAME`, `LATE GAME`, `SITUATIONAL`), updating core souls and `In build` state.
- `builds-save-and-delete` persists builds to `$data/builds.json` (`Save build` / `Ctrl+S`) and deletes saved builds via confirmation (`Delete` -> `Delete build?`).
- `builds-export` copies a native Deadlock build code (`Copy build code` -> `Copied! In Deadlock, open Builds and choose Paste Build.`).

## How to get to it (user POV)

Click `Builds` in the first-run account dialog or in the top bar. Choose a hero, enter a build name, filter the `Item shop` (`Ctrl+F` or category tabs), click items to add them to the active buy-order stage, then click `Save build`, `Copy build code`, or `Delete`.

## Driving it with drive

Preconditions: fresh isolated launch. No Steam account or network is required (uses bundled `assets/shop.json`). Verifying the clipboard text after `Copy build code` additionally requires `xclip` inside the private display.

```bash
.claude/skills/verify/drive stdin <<'BASH'
doctor
word Builds
expect_text builds_open 'Buy order'
word Name
xdotool type --delay 40 'Test Build'
xdotool key Return
xdotool key ctrl+f
xdotool type --delay 40 'Extra Health'
sleep .4
snap filtered
word Extra 2
expect_text added '800 core souls'
word Save
expect_text saved 'Saved on this device'
grep -Fq 'Test Build' "$data/builds.json"
word Copy
expect_text copied 'Copied!'
word Delete
expect_text confirm_del 'Delete build'
xdotool key --delay 100 Tab Tab Return
expect_text deleted 'Build deleted'
BASH
```

Inspect `saved.png` to confirm `Test Build`, `My builds (1)`, `In build` under the shop card, `Extra Health` in `EARLY GAME`, `800 core souls`, and `Saved on this device`. If `xclip` is available, read the clipboard right after `expect_text copied 'Copied!'` with `timeout 3 xclip -selection clipboard -o > "$proof/build_code.txt"` and verify it is non-empty.

## Gotchas

After typing an item name into `Search items`, the search box itself contains that text as OCR occurrence 1. Target the shop card with occurrence 2 (for example, `word Extra 2`) or use its window-relative center from `filtered.png`. OCR misses the red **Delete** button in the confirmation dialog, so the journey reaches it with the keyboard. The first `Tab` focuses **Cancel** and the second focuses **Delete**.
