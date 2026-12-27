#!/usr/bin/env bash
# Prepare a linked worktree: ignored assets, verification tools and compiled dependencies.
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
here=$(pwd -P)
mapfile -t checkouts < <(git worktree list --porcelain | sed -n 's/^worktree //p')
main=${checkouts[0]}

if [[ $here == "$(realpath -- "$main")" ]]; then
    echo "This is the main checkout. Run this script from a linked worktree." >&2
    exit 1
fi

cp -Rn -- "$main/assets/." assets/
for catalog in heroes ranks upgrades shop; do
    if [[ ! -s assets/$catalog.json ]]; then
        echo "Missing assets/$catalog.json. Follow README.md Run to fetch assets in the main checkout, then rerun scripts/worktree.sh." >&2
        exit 1
    fi
done
mkdir -p .audit
if [[ -d $main/.audit/x && ! -e .audit/x ]]; then
    ln -s -- "$main/.audit/x" .audit/x
fi

if [[ -e target/debug ]]; then
    echo "Assets ready. Kept the existing target/debug."
    exit 0
fi

# Newest build first. A different lockfile would seed dependencies this checkout cannot use.
candidates=$(for checkout in "${checkouts[@]}"; do
    built=$checkout/target/debug
    if [[ -d $built/.fingerprint && -e $built/.cargo-build-lock ]] &&
        cmp -s -- Cargo.lock "$checkout/Cargo.lock"; then
        stat -c '%Y %n' -- "$built/.fingerprint"
    fi
done | sort -rn | cut -d' ' -f2-)

mkdir -p target
staged=$(mktemp -d target/seed.XXXXXXXX)
trap 'rm -rf -- "$staged"' EXIT
while IFS= read -r fingerprints; do
    [[ $fingerprints ]] || continue
    built=${fingerprints%/.fingerprint}
    # Cargo holds this lock while it writes, so a busy build is skipped.
    if flock -n -s "$built/.cargo-build-lock" \
        cp -a --reflink=auto -- "$built/.fingerprint" "$built/build" "$built/deps" "$staged/"; then
        # Cargo hashes this package by relative path, so another checkout's copy can look fresh here.
        rm -rf -- "$staged"/.fingerprint/deadlock-lab-* "$staged"/deps/*deadlock_lab-*
        chmod 755 "$staged"
        mv -T -- "$staged" target/debug
        echo "Assets ready. Reused compiled dependencies from $built."
        exit 0
    fi
    rm -rf -- "${staged:?}"/* "$staged"/.fingerprint
done <<<"$candidates"

echo "Assets ready. No matching build to reuse, so the first cargo command compiles everything."
