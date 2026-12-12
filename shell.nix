# 実器比較用のNixシェル。
#
# 実装の基盤やビルド依存にTeX Liveを持ち込まない。ここで入れるのは、
# 本物のMETAFONT（mf）と、そのGF/PKビットマップを自前の点描と比べるための
# 画像処理ツールだけである。
#
#   nix-shell
#   mf -version
#   gftopk -version
#   pk2bm -version
#   pdftoppm -v
#   python3 -c 'import numpy, scipy, PIL; print("ok")'
{ pkgs ? import <nixpkgs> { } }:

let
  # scheme-basicはcollection-basic経由でmfware（gftopk, gftype）を含むが、
  # mf本体（core-big）とpk2bm（ps2pk）は明示する。fontwareはpltotf/tftopl、
  # texwareはdvitypeをTRIP/TRAPの比較に使う。
  texlive = pkgs.texlive.combine {
    inherit (pkgs.texlive) scheme-basic metafont mfware fontware texware ps2pk;
  };
  python = pkgs.python3.withPackages (ps: [
    ps.numpy
    ps.scipy
    ps.pillow
  ]);
in
pkgs.mkShell {
  packages = [
    texlive
    pkgs."poppler-utils"
    pkgs.imagemagick
    pkgs.qpdf
    python
  ];

  shellHook = ''
    echo "knutex 実器比較シェル"
    echo "  mf:       $(command -v mf)"
    echo "  gftopk:   $(command -v gftopk)"
    echo "  pk2bm:    $(command -v pk2bm)"
    echo "  dvitype:  $(command -v dvitype)"
    echo "  tftopl:   $(command -v tftopl)"
    echo "  pdftoppm: $(command -v pdftoppm)"
    echo "  magick:   $(command -v magick)"
    echo "  python3:  $(command -v python3)"
  '';
}
