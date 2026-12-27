#!/usr/bin/env bash
# Exercise the real bootstrap and driver with disposable checkouts and a Cargo spy.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp"/{main/assets,feature/assets,bin,feature/scripts,feature/.claude/skills/verify}
cp scripts/worktree.sh "$tmp/feature/scripts/"
cp .claude/skills/verify/{drive,ocr.sh} "$tmp/feature/.claude/skills/verify/"
cd "$tmp/feature"
export PATH="$tmp/bin:$PATH"
cat >"$tmp/bin/git" <<'SH'
#!/usr/bin/env bash
[[ $* == 'worktree list --porcelain' ]] || exit 2
printf 'worktree %s\n\n' "$(dirname "$PWD")/main" "$PWD"
SH
cat >"$tmp/bin/cargo" <<'SH'
#!/usr/bin/env bash
echo "${CARGO_TARGET_DIR:-target} $*" >called
exit 73
SH
chmod +x "$tmp/bin/"*
failures=0
if scripts/worktree.sh >output 2>&1 || ! grep -q 'assets/heroes.json' output; then
    echo "Empty main was not diagnosed: $(cat output)"
    ((++failures))
fi
for name in heroes ranks upgrades shop; do echo '{}' >"$tmp/main/assets/$name.json"; done
scripts/worktree.sh
test -s assets/heroes.json
status=0
CARGO_TARGET_DIR="$tmp/main/target" .claude/skills/verify/drive validation || status=$?
[[ $status == 73 ]]
if ! grep -Eq -- '--target-dir target( |$)|^target build ' called; then
    echo "Driver used a sibling target: $(cat called)"
    ((++failures))
fi
echo "$((3-failures))/3 preflight checks passed"
exit "$failures"
