---
name: Deadlock Lab
description: A dark match-review desk lit by Deadlock's own art
colors:
  bg: "#101010"
  chrome: "#161616"
  panel: "#191919"
  surface: "#202020"
  surface-hover: "#2a2a2a"
  control: "#242424"
  control-hover: "#323232"
  segment-active: "#393939"
  border-subtle: "#262626"
  border: "#303030"
  border-strong: "#414141"
  border-field: "#6b6a66"
  text: "#eeede8"
  text-secondary: "#c8c6bf"
  muted: "#a5a5a3"
  brand: "#f2e6cf"
  gold: "#e8d4ab"
  gold-surface: "#302b22"
  gold-border: "#8f7e62"
  win: "#86d8af"
  loss: "#f18c82"
  loss-bg: "#3c2c2b"
  amber: "#efb561"
  sapphire: "#94c2fb"
  souls: "#a0d9cc"
typography:
  display:
    fontFamily: "Reaver"
    fontSize: "36px"
    fontWeight: 700
  heading:
    fontFamily: "Reaver"
    fontSize: "22px"
    fontWeight: 700
  body:
    fontFamily: "Radiance"
    fontSize: "14px"
    lineHeight: 1.45
  label:
    fontFamily: "Radiance"
    fontSize: "12px"
    fontWeight: 600
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
components:
  button-primary:
    backgroundColor: "#362f22"
    textColor: "{colors.gold}"
    rounded: "{rounded.sm}"
    height: "34px"
  button-secondary:
    backgroundColor: "{colors.control}"
    textColor: "{colors.text}"
    rounded: "{rounded.sm}"
    height: "34px"
  button-danger:
    backgroundColor: "{colors.loss-bg}"
    textColor: "{colors.loss}"
    rounded: "{rounded.sm}"
    height: "34px"
---

# Design System: Deadlock Lab

The constants at the top of `src/ui/mod.rs` are the source. Change them there first, then here.

## Overview

A quiet, near-black desk. Hero portraits, item cards and rank badges carry the color, and the interface around them stays neutral. Warm gold marks what is selected or primary. Everything else earns color by meaning something.

## Colors

- **Gold** marks the selection, the primary action and the player's own row.
- **Win and loss** mark results, differences, health and errors.
- **Amber and Sapphire** are the two teams.
- **Souls** marks currency.
- **Weapon, Spirit and Vitality** colors in `build.rs` and `item.rs` mark item categories only.

**The Meaning Rule.** If a color says nothing about team, result, currency, category or selection, use a neutral.

Text needs at least 4.5:1 contrast. Field borders and focus outlines need at least 3:1. `muted` is the dimmest text color.

## Typography

Reaver is for titles, team names and scores. Radiance is for everything else, including controls and data. Nothing is smaller than 11px. Group thousands with `number()` or `grouped()`.

`deferred` menus and tooltips do not inherit the window font. Set `.font_family("Radiance")` on their root, or names are measured in one font and drawn in another.

## Layout

- Size with `dp()` so app scale works. Never use raw `px` for interface dimensions.
- Below 1280px the layout is compact: narrower sidebar, shorter labels, rank icon without its name.
- The sidebar inset is 20px, or 14px when compact.
- `uniform_list` applies its top padding twice in GPUI 0.2.2.

## Elevation & Depth

Panels separate by tone and a 1px border. Only menus, dialogs and tooltips cast a shadow.

## Shapes

4px for badges and segments, 6px for buttons and fields, 8px for panels and rows, 12px for dialogs.

## Components

- **Controls.** Wrap anything clickable in `control()` from `focus.rs`. It adds the tab stop and the cream focus outline, which appears for the keyboard and not for the mouse.
- **Buttons.** `button()` with `Primary`, `Secondary` or `Danger`. Use `Danger` only to confirm a loss of data.
- **Segments.** `segments()` and `segment()` switch views and filters.
- **Dialogs.** `scrim()` around `self.dialog(width)`. Tab stays inside. Add new dialogs to `dialog_open()`.
- **Menus.** `menu_panel()` in `menu.rs` draws every dropdown and handles the arrow keys, Home, End and Enter.
- **Icons.** SVG files in `assets/`, drawn on a 24px grid with a 2px round stroke. `arrow()` rotates one file.

## Do's and Don'ts

### Do

- **Do** give each empty, loading and offline state a cause and a next step.
- **Do** end truncated text with an ellipsis, and add a tooltip when the full text matters.

### Don't

- **Don't** use text characters such as ×, ← or ↓ as icons.
- **Don't** mark a row with a colored side stripe. Tint the whole row.
- **Don't** nest cards or add decorative gradients.
- **Don't** set buttons, labels or data in Reaver.
