---
name: verify
description: Drive Deadlock Lab's Linux GPUI desktop window to verify account validation, history filters, scoreboard sorting and final builds, match ID copying, review tabs, hero build editing, and app scale settings after UI changes. Capture screenshots and action logs.
---

# Verify Deadlock Lab

## Launch

From the repository root, run:

```sh
.claude/skills/verify/drive validation
```

In a linked worktree, run `scripts/worktree.sh` first. The helper builds in the checkout’s own target directory with `cargo build --locked --target-dir target`, starts the debug binary and exits after the journey. Use stable Rust. On a fresh clone, follow [Run](../../../README.md#run) first to fetch the fonts and artwork with Python and Pillow. This contacts the asset provider. No Steam installation, login, key, migrations or seed files are needed for validation.

Linux tools: Bash, Xvfb with -displayfd, xdotool, ImageMagick 7 (import and magick), Tesseract with English data and Mesa Lavapipe. On Arch the packages are xorg-server-xvfb, xdotool, imagemagick, tesseract, tesseract-data-eng and vulkan-swrast. Set `VK_DRIVER_FILES` to the absolute Lavapipe JSON path if not at /usr/share/vulkan/icd.d/lvp_icd.json. Hardware Vulkan can fail on Xvfb without DRI3.

This checkout also supports a local tool cache in ignored `.audit/x`: extracted Arch package trees for Xvfb, xdotool and vulkan-swrast under usr/ plus eng.traineddata at the cache root. Use only trusted tools. The cache overrides system paths if its usr/bin exists.

Each run gets a separate X server, home and XDG directories. The helper clears account and log overrides. Concurrent runs can share an unchanged build, never a display or data directory. Rendering and OCR run without worker threads to leave cores free for other agents. Set `LP_NUM_THREADS` or `OMP_THREAD_LIMIT` to override this. Ready means the owned window shows **Track your finished matches** in ready.png. This proves X11 startup, not native Wayland, GPU acceleration or Steam discovery.

## Doctor

The helper runs `doctor` before focusing the window. It checks both PIDs, /proc executable, window PID and title without changing state. Run it again inside a journey if anything looks wrong. For a fresh diagnostic without submitting:

```sh
.claude/skills/verify/drive stdin <<'BASH'
doctor
snap diagnostic
BASH
```

When a command is missing, inspect PATH and the local tool cache before retrying. On failure check app.log, x.log, ocr.log and ready.png before changing selectors. Never redirect input to the user's display.

Read clipboard contents only inside the private journey. Never inspect the desktop clipboard. Check for xclip on the private PATH before the action. If unavailable, report clipboard verification blocked even when the UI shows copy feedback.

## Drive

Read the [feature map](features/README.md). Use the validation command above or supply trusted Bash through the quoted stdin block. This executes shell code, not a sandbox. Prefer xdotool keys or `word Track 2` (second exact OCR word, the submit button). GPUI draws its own controls. If OCR misses a label, inspect the current full-size PNG and use `click X Y` at its window-relative center. Record the label and coordinates. Never guess or reuse desktop coordinates.

After a failed `validation` or `stdin` journey the private display is gone. Inspect the saved frame and OCR output, then replay to the same state in a fresh journey. Recheck the current frame before clicking. For a missed zero, verify the single digit in typed.png before using Return. For a missed button, clicking the visible button is required even if Return already passed. The driver retries zero recognition at higher resolution and retries ambiguous OCR of Track account, Add note and Back on the same frame.

### Keep the app open between steps

To explore, or to add steps one at a time, start a session. Each `send` runs only the new step, so you don't replay the journey to reach the same screen:

```sh
session=$(.claude/skills/verify/drive start)
.claude/skills/verify/drive send "$session" <<'BASH'
word Builds
expect_text builds 'Item shop'
BASH
.claude/skills/verify/drive stop "$session"
```

`start` builds the app and prints the evidence directory when the app is ready. `send` waits for the step to finish, prints its output and returns its exit status. A failed step leaves the session open. The app keeps its state between steps, but shell variables and functions do not carry over. Start another session after you rebuild. A session closes after 15 minutes without a step. Set `VERIFY_IDLE_SECONDS` to change this.

Use `stdin` for the final proof, so that the whole journey passes from a clean launch.

## Evidence

The printed `.audit/verify.*` directory holds actions.log (identity and results), trace.log (commands), PNGs, OCR text and diagnostics. Report the path, exit status, feature ID and each entry point. Pair the action with before/after frames and independent side effects such as account-file or clipboard reads. Inspect frames for stale renders. Missing preconditions fail that journey. Do not claim another path covers it.

Use real UI inputs, not cache edits, internal setters or test endpoints. Mock only an existing external boundary and identify what remains untested. No dry-run mode exists. For any claimed no-write or no-network behavior, check files or trace network activity directly. Never infer network silence from an empty cache. Live IDs and player names can appear in evidence. Keep it local.

## Cleanup

On exit, failure or interrupt the helper stops only its child app and Xvfb and removes its temporary home. Check that the logged PID and temporary data root are gone and that the PNGs and trace remain. Never use process-name kills. The build, tool cache and proof directories survive.

## Helpers

[drive](drive) accepts `validation` (default) or `stdin`. It also accepts `start`, `send` and `stop` for a [session](#keep-the-app-open-between-steps). Inside stdin or a sent step use `snap before` for a PNG or `expect_text after 'Scoreboard'` to poll for visible text and save OCR. Give each state a unique name. Run `cargo test --locked` separately for Rust checks. Those tests do not drive GPUI.
