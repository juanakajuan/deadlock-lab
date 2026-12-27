# Shared by drive and offline screenshot replays.
contrast() {
    magick "$1" -colorspace gray -threshold 70% -negate -resize 200% png:-
}

zero() {
    local image=$1 text pass
    for pass in original enlarged contrast; do
        case $pass in
            original) text=$(tesseract "$image" stdout --psm 11) || return 2 ;;
            enlarged) text=$(magick "$image" -resize 150% png:- | tesseract stdin stdout --psm 11) || return 2 ;;
            contrast) text=$(contrast "$image" | tesseract stdin stdout --psm 11) || return 2 ;;
        esac
        if grep -Eq '(^|[^[:alnum:]])0([^[:alnum:]]|$)' <<<"$text"; then
            printf '%s\n' "$text"
            return 0
        fi
    done
    printf '%s\n' "$text"
    return 1
}

locate() {
    local image=$1 label=$2 nth=$3 xy suffix
    xy=$(tesseract "$image" stdout --psm 11 -c tessedit_create_tsv=1 |
        awk -v label="$label" -v nth="$nth" '$12 == label && ++n == nth {print int($7+$9/2), int($8+$10/2)}') || return 2
    if [[ $xy ]]; then
        echo "$xy"
    elif [[ $label == Track && $nth == 2 || $label == Add && $nth == 1 ]]; then
        suffix=account
        if [[ $label == Add ]]; then suffix=note; fi
        # Contrast can erase the heading. Require the unique button phrase.
        contrast "$image" | tesseract stdin stdout --psm 11 -c tessedit_create_tsv=1 |
            awk -v first="$label" -v second="$suffix" '
                $12 == second && pos && line == $2 FS $3 FS $4 FS $5 {hits++; xy=pos}
                {line=$2 FS $3 FS $4 FS $5; pos=($12==first ? int(($7+$9/2)/2) " " int(($8+$10/2)/2) : "")}
                END {if (hits==1) print xy}'
    elif [[ $label == Back && $nth == 1 ]]; then
        # Sparse OCR can fuse the arrow and the label into one token.
        tesseract "$image" stdout --psm 6 -c tessedit_create_tsv=1 |
            awk '$12=="Back" {hits++; xy=int($7+$9/2) " " int($8+$10/2)} END {if (hits==1) print xy}'
    fi
}
