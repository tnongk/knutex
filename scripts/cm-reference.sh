#!/bin/sh
# CMR10の参照ビットマップとknutexの実字形を同じ文字列・解像度で作り、
# glyph-compare.py で文字ごとに比べる。
#
#   nix-shell --run 'scripts/cm-reference.sh'
#   nix-shell --run 'scripts/cm-reference.sh ABCDEFGHI 600'
#
# 参照は本物のTeX/METAFONT（TeX Liveのcmr10）、knutexは同梱のCMソース。
# 比較は開発時の検証だけで、knutexのビルドや同梱物へは依存させない。
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
text=${1:-ABCDEFGHI}
dpi=${2:-600}
work=${3:-"$root/target/cm-reference"}

rm -rf "$work"
mkdir -p "$work"
cd "$work"

# 同じ入力を両方に渡す。knutexの最小TeXは明示的な \shipout\hbox を要求する。
printf '\\font\\cm=cmr10 \\cm\\shipout\\hbox{%s}\\end\n' "$text" > page.tex

echo "== 参照: TeX + cmr10 ==" >&2
tex -interaction=nonstopmode page.tex > tex.out 2>&1
dvipdfmx -q -o reference.pdf page.dvi
pdftoppm -r "$dpi" -png -singlefile reference.pdf reference

echo "== knutex: 同梱CMソース ==" >&2
(
    cd "$root"
    cargo run --offline --quiet -- \
        --dvitar "$work/ours.dvitar" \
        --dpi "$dpi" \
        --font-dir upstream/cm \
        --mf-dir upstream/cm/mf \
        --mf-dir upstream/knuth/lib \
        "$work/page.tex"
    cargo run --offline --quiet -- \
        --pdf-mf-dvitar "$work/ours.dvitar" \
        -o "$work/ours.pdf"
)
pdftoppm -r "$dpi" -png -singlefile ours.pdf ours

python3 "$root/scripts/glyph-compare.py" ours.png reference.png
