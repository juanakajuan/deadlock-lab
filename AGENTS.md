## Pull Requests

Whenever code changes are made, open a PR automatically for that change. Do not wait for the user to ask.

## Builds

In a new worktree, run `scripts/worktree.sh` before the first `cargo` command. It copies the ignored assets, links the verification tools and reuses compiled dependencies from another checkout.

Do not point `CARGO_TARGET_DIR` at another checkout. Cargo can report a finished build and leave the other branch's binary in place.
