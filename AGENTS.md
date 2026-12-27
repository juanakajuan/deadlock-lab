## Pull Requests

Whenever code changes are made, open a PR automatically for that change. Do not wait for the user to ask.

## Builds

In a new worktree, run `scripts/worktree.sh` before the first `cargo` command. It copies the ignored assets, links the verification tools and reuses compiled dependencies from another checkout.

Do not point `CARGO_TARGET_DIR` at another checkout. Cargo can report a finished build and leave the other branch's binary in place.

Check that the ignored catalogs in `assets/` are present before Cargo. A fresh main clone can be missing them too. If offline and the catalogs are absent, report the missing files and stop. Otherwise follow the README asset setup. After changing a model, run `cargo test --locked` to compile test-only constructors.

## Verification

Use the [verify skill](.claude/skills/verify/SKILL.md) for UI changes. Capture initial state before clicks or refreshes can populate caches. Report which entry points were actually verified.
