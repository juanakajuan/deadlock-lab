#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

if [[ ! -s assets/eye.png ]]; then
    echo "Missing assets/eye.png. Run scripts/assets.py as described in README.md." >&2
    exit 1
fi
if ! command -v desktop-file-install >/dev/null; then
    echo "Install desktop-file-utils and run this script again." >&2
    exit 1
fi

target_dir=${CARGO_TARGET_DIR:-target}
data_dir=${XDG_DATA_HOME:-$HOME/.local/share}
binary="$HOME/.local/bin/deadlock-lab"
icon="$data_dir/icons/deadlock-lab.png"

cargo build --locked --release --target-dir "$target_dir"

mkdir -p "$HOME/.local/bin" "$data_dir/applications"
staged=$(mktemp "$binary.XXXXXXXX")
trap 'rm -f -- "$staged"' EXIT
install -m 755 "$target_dir/release/deadlock-lab" "$staged"
mv -fT -- "$staged" "$binary"
install -Dm 644 assets/eye.png "$icon"
desktop-file-install --dir="$data_dir/applications" \
    --set-key=Exec --set-value="\"${binary//%/%%}\"" \
    --set-key=Icon --set-value="$icon" deadlock-lab.desktop

echo "Installed Deadlock Lab. Open it from the application menu. If it is open, restart it."
