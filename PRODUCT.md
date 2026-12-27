# Product

<!-- impeccable:product-schema 1 -->

Drawn from the README and source code. Lines marked _(inferred)_ are not confirmed by the owner.

## Platform

Native Linux desktop, built with Rust and GPUI. Impeccable has no desktop value, and its HTML detector, live mode and edit hook cannot read this app. Review it with screenshots from the `verify` skill.

## Users

- Deadlock players who review their own finished matches on the PC they play on. _(inferred)_ They often look between games, so the latest result must read at a glance.
- Players who plan hero item builds and paste them into the game. They need no account.

## Product Purpose

Show how a finished match went, how it compares with earlier games, and what to buy next time. The app succeeds when a new match appears soon after it ends and its numbers can be trusted.

## Positioning

The app watches the local console log for a match ID and requests that match directly, so it does not wait for the profile history to update. It needs no Steam login or API key.

## Operating Context

- Runs beside the game, on Wayland or X11, from 970 × 610 up to large displays at 100% to 150% scale.
- Data comes from deadlock-api.com and can be late, partial or unreachable.
- Builds leave the app as a clipboard code for Deadlock's **Paste Build**.

## Capabilities and Constraints

- History holds the last 100 published games. Bookmarks and notes keep older ones.
- Missing data shows as a dash, never as zero.
- Saved files that cannot be read are never overwritten.
- Use the game's words: souls, Amber Hand, Sapphire Flame, Weapon, Spirit, Vitality, Mid Boss, Key Player.

## Brand Commitments

- The name is Deadlock Lab, with the eye mark.
- Artwork and the Reaver and Radiance fonts belong to Valve or their owners. This is an unofficial fan project.

## Product Principles

1. Lead with the result, then the detail.
2. Say what is missing, late or offline, and what to do next.
3. Keep the player's data local and hard to lose.
4. Let the game's own art supply the character. Keep controls plain.

## Accessibility & Inclusion

- App scale goes up to 150%.
- Every button and tab works from the keyboard. Adding shop items and scrolling the detail panes still need a mouse.
- GPUI 0.2.2 exposes no screen reader tree.
