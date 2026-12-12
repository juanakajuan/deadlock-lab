# Reject invalid Steam accounts

The account dialog rejects invalid submissions without saving an account.

## Sub-features

- `zero-enter` rejects zero by keyboard.
- `edit-clear` removes the error on edit.
- `blank-button` rejects an empty field by mouse.

## How to get to it (user POV)

Open the app with no account. Type 0 and press Enter. Press Backspace and click Track account.

## Driving it with drive

Preconditions: fresh isolated launch, no detected Steam profile.

Run `.claude/skills/verify/drive validation` from the repo root.

- **Enter.** Check typed.png for 0 and enter.png for “Enter a numeric Steam ID or friend code.”
- **Edit.** Check cleared.png for the Friend code or SteamID64 placeholder without the error.
- **Button.** Compare Track-2-before.png and button.png. The same error must return. Confirm the final absent-account file check in trace.log and exit 0.

## Gotchas

The error changes the dialog height. Locate Track again after editing. Escape cannot cancel first-run setup. This journey does not prove successful sign-in or account switching.
