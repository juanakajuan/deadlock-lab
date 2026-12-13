# Copy a match number

Copy the selected match ID for use outside the app.

## Sub-features

- `copy-id` shows feedback and writes the numeric ID to the clipboard.

## How to get to it (user POV)

Click either the MATCH # label or its copy icon in the match details.

## Driving it with drive

Preconditions: [live baseline](README.md#live-baseline), visible match number and xclip available inside the private display.

- **Copy.** Run `word MATCH; sleep .4; snap feedback; timeout 3 xclip -selection clipboard -o > "$proof/clipboard.txt"` in the baseline block. Check feedback.png for MATCH ID COPIED.
- **Read back.** Compare clipboard.txt with the digits after # in baseline.png. Require an exact match without the prefix. Select another match and capture its number. Click the copy icon using its center in that frame. Run `sleep .4; snap icon; timeout 3 xclip -selection clipboard -o > "$proof/icon.txt"`. Check the feedback and compare icon.txt with the new number to rule out stale contents.

## Gotchas

The feedback is temporary. Read the clipboard before teardown. The desktop clipboard is a different selection and cannot prove the result.
