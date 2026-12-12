#!/usr/bin/env python3
"""knutexの字形画像と参照ビットマップを文字ごとに比較する開発用ツール。

使い方:
    glyph-compare.py OURS.png REFERENCE.png [--limit N]

OURS.png は ``--pdf-mf-dvitar`` の出力を ``pdftoppm`` で画像化したもの、
REFERENCE.png は同じ解像度で組んだ参照（本物のMETAFONT/TeXの出力）の画像。
どちらも同じ行の文字列を含むことを前提にする。

参照画像の連結成分を文字とみなし、x座標で区切った領域へ
knutex側の成分を振り分ける。文字ごとに黒画素数とIoUを出す。

終了状態:
    0  常に（判定ではなく記録用）
    2  使い方の誤り
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

連結 = np.ones((3, 3), dtype=int)


def 読む(path: Path) -> np.ndarray:
    from PIL import Image

    return np.array(Image.open(path).convert("L")) < 128


def 成分(画像: np.ndarray) -> list[tuple[int, int, int, int, int]]:
    """(x0, x1, y0, y1, 画素数) をx順に返す。"""
    lab, n = ndimage.label(画像, structure=連結)
    out = []
    for i, s in enumerate(ndimage.find_objects(lab)):
        out.append((s[1].start, s[1].stop - 1, s[0].start, s[0].stop - 1, int((lab[s] == i + 1).sum())))
    out.sort()
    return out


def ずらして重ねる(ours: np.ndarray, ref: np.ndarray, 範囲: tuple[int, int, int, int]) -> int:
    """±4画素の平行移動で最大の交差を探し、その交差数を返す。"""
    x0, x1, y0, y1 = 範囲
    pad = 4
    r = ref[max(0, y0 - pad) : y1 + pad + 1, x0 : x1 + 1]
    best = 0
    for dy in range(-pad, pad + 1):
        for dx in range(-pad, pad + 1):
            o = ours[max(0, y0 - pad + dy) : y1 + pad + 1 + dy, x0 + dx : x1 + 1 + dx]
            if o.shape != r.shape:
                continue
            best = max(best, int((o & r).sum()))
    return best


def report(ours_path: Path, ref_path: Path, limit: int) -> int:
    ours = 読む(ours_path)
    ref = 読む(ref_path)
    if ours.shape != ref.shape:
        # ページ余白は同じはず。違うなら小さい方に合わせず、そのまま比べる。
        h = min(ours.shape[0], ref.shape[0])
        w = min(ours.shape[1], ref.shape[1])
        ours = ours[:h, :w]
        ref = ref[:h, :w]

    ref_components = 成分(ref)
    our_components = 成分(ours)
    if not ref_components:
        print("参照画像に黒画素がありません", file=sys.stderr)
        return 2

    # 参照の文字の境界で領域を切る。
    bounds = []
    for i, c in enumerate(ref_components):
        left = 0 if i == 0 else (ref_components[i - 1][1] + c[0]) // 2
        right = ref.shape[1] if i + 1 == len(ref_components) else (c[1] + ref_components[i + 1][0]) // 2
        bounds.append((left, right, c[2], c[3]))

    print(f"ours:      {ours_path}")
    print(f"reference: {ref_path}")
    print(f"components: ours {len(our_components)}, reference {len(ref_components)}")
    print()
    print(" idx  ref   ours  ratio   IoU  bbox(ref)")
    for i, (left, right, top, bottom) in enumerate(bounds):
        r = ref[top : bottom + 1, left:right]
        o = ours[top : bottom + 1, left:right]
        rn = int(r.sum())
        on = int(o.sum())
        inter = int((r & o).sum())
        union = int((r | o).sum())
        # 位置合わせした交差でIoUを補助表示
        shifted = ずらして重ねる(ours, ref, (left, right - 1, top, bottom))
        shifted_iou = shifted / union if union else 0.0
        iou = inter / union if union else 0.0
        ratio = on / rn if rn else float("nan")
        print(
            f" {i:3d} {rn:5d} {on:5d}  {ratio:5.2f}  {iou:5.2f}"
            f"  ({shifted_iou:5.2f} ずらし)  x{left}-{right} y{top}-{bottom}"
        )
        if i >= limit:
            break
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ours", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("--limit", type=int, default=100)
    args = parser.parse_args(argv)
    return report(args.ours, args.reference, args.limit)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
