#!/usr/bin/env bash
# Replay private screenshots in place. No app, network, mouse or keyboard.
set -euo pipefail
cd "$(dirname "$0")/.."
export OMP_THREAD_LIMIT=1
if [[ -s .audit/x/eng.traineddata ]]; then export TESSDATA_PREFIX=$PWD/.audit/x; fi
if [[ ${1:-} == --baseline ]]; then
    shift
    zero() {
        tesseract "$1" stdout --psm 11 | grep -Eq '(^|[^0-9])0([^0-9]|$)'
    }
    locate() {
        tesseract "$1" stdout --psm 11 -c tessedit_create_tsv=1 |
            awk -v label="$2" -v nth="$3" '$12==label && ++n==nth {print int($7+$9/2), int($8+$10/2)}'
    }
else
    source .claude/skills/verify/ocr.sh
fi
root=${1:?pass the absolute path to an existing .audit directory}
passed=0 total=0 controls=0 false_hits=0
for log in "$root"/verify.*/actions.log "$root"/*/.audit/verify.*/actions.log; do
    [[ -f $log ]] || continue
    dir=${log%/*}
    if grep -Fq "Missing '0' in typed" "$log"; then
        test_zero=true
    elif grep -Fq 'Cannot locate Track' "$log"; then
        label=Track nth=2 test_zero=false
    elif grep -Fq 'Cannot locate Add' "$log"; then
        label=Add nth=1 test_zero=false
    elif grep -Fq 'Cannot locate Back' "$log"; then
        label=Back nth=1 test_zero=false
    else
        continue
    fi
    ((++total))
    if $test_zero; then
        if zero "$dir/typed.png" >/dev/null; then ((++passed)); else echo "Miss: ${dir##*/} zero"; fi
    else
        xy=$(locate "$dir/$label-$nth-before.png" "$label" "$nth")
        read -r x y <<<"$xy"
        # Bounds measured on the original 1320x910 recordings.
        if { [[ $label == Track ]] && ((x>=746 && x<=864 && y>=537 && y<=570)); } ||
           { [[ $label == Add ]] && ((x>=608 && x<=678 && y>=131 && y<=154)); } ||
           { [[ $label == Back ]] && ((x>=70 && x<=130 && y>=17 && y<=45)); }; then
            ((++passed))
        else
            echo "Miss: ${dir##*/} $label"
        fi
    fi
done
for frame in "$root"/verify.*/cleared.png; do
    [[ -f $frame ]] || continue
    ((++controls))
    if zero "$frame" >/dev/null; then
        ((++false_hits))
    elif [[ $? != 1 ]]; then
        echo "Cannot read control frame" >&2
        exit 2
    fi
done
echo "$passed/$total recovered, $false_hits/$controls blank fields misread as zero"
(( total > 0 && controls > 0 && passed == total && false_hits == 0 ))
