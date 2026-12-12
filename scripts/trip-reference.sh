#!/bin/sh
# TRIP/TRAPの参照実行を再現し、比較器のレポートを残す。
#
#   nix-shell
#   scripts/trip-reference.sh [作業ディレクトリ]
#
# 参照実行は合格判定ではない。原典と同じコンパイル時設定を持たない
# 配布バイナリでは、ログの行折り返しが unclassified として残る。
# レポートは作業ディレクトリの reports/ に置く。
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
work=${1:-"$root/target/trip-reference"}
src="$root/upstream/knuth"

# 原典と同じ診断行の設定（docs/trip.md §3）。kpathseaは環境変数をtexmf.cnfより
# 優先するので、配布バイナリでもログの折り返しを原典に合わせられる。
# screen_width/screen_depth/gf_buf_sizeは表示と書出しの緩衝にだけ関わり、
# 名前付きの環境変数にできないため、必要ならTEXMFCNFの上書きで与える。
error_line=64
half_error_line=32
max_print_line=72
export error_line half_error_line max_print_line

rm -rf "$work"
mkdir -p "$work/reference/trap" "$work/reference/trip" \
         "$work/trap" "$work/trip" "$work/reports"

cp "$src"/trap/* "$work/trap/"
cp "$src"/trip/* "$work/trip/"
cp "$src"/trap/*.log "$src"/trap/*.typ "$src"/trap/*.pl "$work/reference/trap/"
cp "$src"/trip/*.log "$src"/trip/*.typ "$src"/trip/*.pl "$work/reference/trip/"

compare() {
    name=$1
    reference=$2
    actual=$3
    python3 "$root/scripts/trip-compare.py" "$reference" "$actual" --limit 5 \
        > "$work/reports/$name.txt" 2>&1 || true
    printf '%s: %s\n' "$name" "$work/reports/$name.txt"
}

# TRAP: PLの往復、INIMF、本実行、TFM→PL、GF→TYP
(
    cd "$work/trap"
    pltotf trap.pl trap.tfm
    tftopl trap.tfm trap.roundtrip.pl
    diff -u trap.pl trap.roundtrip.pl > "$work/reports/trap-pl-roundtrip.diff" || true
    mf -ini -interaction=nonstopmode '\input trap' > inimf.stdout 2>&1 || true
    cp trap.log trap.initex.log
    mf -interaction=nonstopmode '&trap  trap' > main.stdout 2>&1 || true
    tftopl trap.tfm trap.actual.pl
    gftype -images -mnemonics trap.72270gf > trap.actual.typ 2>/dev/null || true
)
compare trap-initex "$work/reference/trap/trapin.log" "$work/trap/trap.initex.log"
compare trap-main "$work/reference/trap/trap.log" "$work/trap/trap.log"
compare trap-pl "$work/reference/trap/trap.pl" "$work/trap/trap.actual.pl"
compare trap-gf "$work/reference/trap/trap.typ" "$work/trap/trap.actual.typ"

# TRIP: PLの往復、INITEX、本実行、DVI→TYP
(
    cd "$work/trip"
    TEXINPUTS=.: TFMFONTS=.: export TEXINPUTS TFMFONTS
    pltotf trip.pl trip.tfm
    tftopl trip.tfm trip.roundtrip.pl
    diff -u trip.pl trip.roundtrip.pl > "$work/reports/trip-pl-roundtrip.diff" || true
    tex -ini -interaction=nonstopmode '\input trip' > initex.stdout 2>&1 || true
    cp trip.log trip.initex.log
    tex -interaction=nonstopmode '&trip  trip' > main.stdout 2>&1 || true
    dvitype -output-level=2 -dpi=72.27 -magnification=0 \
        -page-start='*.*.*.*.*.*.*.*.*.*' trip.dvi > trip.actual.typ 2>/dev/null || true
)
compare trip-initex "$work/reference/trip/tripin.log" "$work/trip/trip.initex.log"
compare trip-main "$work/reference/trip/trip.log" "$work/trip/trip.log"
compare trip-typ "$work/reference/trip/trip.typ" "$work/trip/trip.actual.typ"

printf '\nreports: %s\n' "$work/reports"
