# App scale settings

Adjust UI scaling for text, controls, and images and persist the chosen scale.

## Sub-features

- `settings-scale` opens `Settings` from the first-run account dialog or toolbar, switches between `100%`, `110%`, `125%`, and `150%`, and persists the JSON value to `$data/app-scale`.
- `settings-dismiss` closes the dialog with `Done`, `Escape`, or `Enter`.

## How to get to it (user POV)

Click `Settings` in the top-right corner of the account dialog or toolbar. Select a scale percentage (`100%`, `110%`, `125%`, `150%`), then click `Done` or press `Escape` / `Enter`.

## Driving it with drive

Preconditions: fresh isolated launch. No Steam account or network is required.

```bash
.claude/skills/verify/drive stdin <<'BASH'
doctor
word Settings
expect_text settings_open 'App scale'
word '125%'
sleep .4
snap scaled_125
test "$(<"$data/app-scale")" = '"125%"'
word Done
expect_text closed 'Track your finished matches'
BASH
```

Inspect `scaled_125.png` to confirm `125%` is highlighted and the dialog scales up cleanly, and confirm `closed.png` returns to the account dialog (or active view).

## Gotchas

On small windows, Deadlock Lab clamps the active scale to fit and shows `Using {N}% to fit. Enlarge the window for {M}%.` Window size/maximized persistence (`$data/window-state`) saves on `on_window_should_close`; under bare Xvfb without a window manager, `xdotool windowclose` does not trigger that handler, so window-state restore logic is verified by `cargo test --locked`.
