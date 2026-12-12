#!/usr/bin/env python3
"""TRIP/TRAPのログ・参照出力を比較する開発用ツール。

原典が許容する差分（日時、パス、容量、丸め、起動行、TRAPのカプセル番号）
だけを分類し、それ以外の差分を unclassified として残す。許容外の差を
黙って消さない。

使い方:
    trip-compare.py REFERENCE ACTUAL [--kind trip|trap] [--limit N]
    trip-compare.py --self-test

終了状態:
    0  未分類の差分なし
    1  未分類の差分あり
    2  使い方の誤り
"""

from __future__ import annotations

import argparse
import difflib
import re
import sys
from dataclasses import dataclass, field
from itertools import zip_longest
from pathlib import Path

DATE = re.compile(r"\b\d{1,2} [A-Z]{3} \d{4} \d{2}:\d{2}\b")
BUILD_DATE = re.compile(r"\b\d{4}\.\d{1,2}\.\d{1,2}\b")
DVI_DATE = re.compile(r"\b\d{4}\.\d{2}\.\d{2}:\d{4}\b")
BANNER = re.compile(r"\s+\((?:TeX Live|Metafont|NixOS)[^)]*\)")
FILE_TOKEN = re.compile(
    r"(?:/[^\s()]*/)([A-Za-z0-9_.-]+\.(?:tex|mf|log|dvi|gf|tfm|pl|base|fmt))"
)
GLUE_SET = re.compile(r"(glue set )(-?\d+(?:\.\d+)?)")
ACCENT_KERN = re.compile(r"(for accent)([^\n]*)")
DVI_COORD = re.compile(r"^(\d+: )((?:right|down|w|x|y|z)[0-4] )(-?\d+)(.*)$")
# TRAPの手順書 Appendix A(f): 記憶域の割当が違えばカプセル番号は変わるが、
# 依存変数として選ばれる変数と表示順は同じでなければならない。
CAPSULE = re.compile(r"%CAPSULE\d+")
MEMORY_LINE = re.compile(
    r"^(Memory usage|String usage|Hash extra|Hyphenation.*|"
    r".*(stack_size|buf_size|mem_top|mem_max|font_max|hash_size|"
    r"pool_size|save_size|max_in_open|param_size|nest_size|"
    r"max_strings|strings|still untouched|string characters out of|"
    r"memory locations dumped|multiletter control sequences|"
    r"words of memory out of|words of font info|stack positions out of|"
    r"symbolic tokens out of|out of \d+w,).*)$"
)


def normalize(text: str) -> str:
    text = DATE.sub("<DATE>", text)
    text = DVI_DATE.sub("<DATE>", text)
    text = BUILD_DATE.sub("<BUILD_DATE>", text)
    text = BANNER.sub("", text)
    text = re.sub(r"(?<![\w/])\./", "", text)
    text = FILE_TOKEN.sub(r"\1", text)
    # 対話の**行は起動方法で空白が変わる。
    text = re.sub(r"^\*\*\s*", "** ", text)
    return text


def lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8", errors="surrogateescape").splitlines()


@dataclass
class Hunk:
    ref_start: int
    ref_end: int
    act_start: int
    act_end: int
    ref_lines: list[str]
    act_lines: list[str]
    categories: list[str] = field(default_factory=list)

    def classify(self) -> None:
        self.categories = []
        # 末尾の空行は実質的な差ではない（容量の表示の後に付くことがある）。
        ref = list(self.ref_lines)
        act = list(self.act_lines)
        while ref and not ref[-1].strip():
            ref.pop()
        while act and not act[-1].strip():
            act.pop()
        if len(ref) != len(act):
            self.categories = ["unclassified"] * max(len(ref), len(act))
            return
        for r, a in zip(ref, act):
            self.categories.append(行の分類(r, a))


def 行の分類(ref: str, act: str) -> str:
    if 日時だけ(ref) == 日時だけ(act) and (DATE.search(ref) or DVI_DATE.search(ref) or BUILD_DATE.search(ref)):
        return "date"
    if (BANNER.search(ref + act)
            and BANNER.sub("", 日時だけ(ref)) == BANNER.sub("", 日時だけ(act))):
        return "build"
    if normalize(ref) == normalize(act):
        return "invocation"
    if "glue set" in ref + act and GLUE_SET.sub(r"\1<N>", ref) == GLUE_SET.sub(r"\1<N>", act):
        return "rounding"
    if "for accent" in ref + act and ACCENT_KERN.sub(r"\1<N>", ref) == ACCENT_KERN.sub(r"\1<N>", act):
        return "rounding"
    if (DVI_COORD.match(ref) and DVI_COORD.match(act)
            and DVI_COORD.sub(r"\1\2<N>\4", ref) == DVI_COORD.sub(r"\1\2<N>\4", act)):
        return "rounding"
    if ref.strip() and act.strip() and MEMORY_LINE.match(ref) and MEMORY_LINE.match(act):
        return "capacity"
    if CAPSULE.search(ref + act) and CAPSULE.sub("%CAPSULE<N>", ref) == CAPSULE.sub(
        "%CAPSULE<N>", act
    ):
        return "capsule"
    if not ref and not act:
        return "blank"
    return "unclassified"


def 日時だけ(x: str) -> str:
    x = DVI_DATE.sub("<DATE>", x)
    return BUILD_DATE.sub("<BUILD_DATE>", DATE.sub("<DATE>", x))


def build_hunks(ref: list[str], act: list[str]) -> list[Hunk]:
    matcher = difflib.SequenceMatcher(a=ref, b=act, autojunk=False)
    hunks: list[Hunk] = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            continue
        h = Hunk(i1, i2, j1, j2, ref[i1:i2], act[j1:j2])
        h.classify()
        hunks.append(h)
    return hunks


def report(ref_path: Path, act_path: Path, limit: int) -> int:
    ref = lines(ref_path)
    act = lines(act_path)
    hunks = build_hunks(ref, act)
    counts: dict[str, int] = {}
    for h in hunks:
        for category in h.categories:
            counts[category] = counts.get(category, 0) + 1

    print(f"reference: {ref_path} ({len(ref)} lines)")
    print(f"actual:    {act_path} ({len(act)} lines)")
    print("differences:")
    order = ("invocation", "date", "build", "rounding", "capacity", "capsule", "blank", "unclassified")
    for key in order:
        if counts.get(key):
            print(f"  {key:12s} {counts[key]}")
    extra = set(counts) - set(order)
    for key in sorted(extra):
        print(f"  {key:12s} {counts[key]}")

    bad = [h for h in hunks if "unclassified" in h.categories or not h.categories]
    if bad:
        print()
        print(f"unclassified hunks: {len(bad)}")
        for h in bad[:limit]:
            print(f"  ref {h.ref_start + 1}-{h.ref_end}, act {h.act_start + 1}-{h.act_end}")
            for x in h.ref_lines[:4]:
                print(f"    - {x}")
            for x in h.act_lines[:4]:
                print(f"    + {x}")
        if len(bad) > limit:
            print(f"  ... {len(bad) - limit} more")

    return 1 if bad else 0


def self_test() -> int:
    import tempfile

    ref = (
        "This is METAFONT, Version 2.71828182 (preloaded base=trap 1776.7.4)  "
        "4 JUL 1776 12:00\n"
        "** &trap  trap\n"
        "Memory usage 291&41 (4998921 still untouched)\n"
        " 2897 words of memory out of 3001\n"
        "glue set 3\n"
        "### 4000o1 = -xpart %CAPSULE604+8000o2+1000o3+9\n"
        "This line is substantive.\n"
    )
    same = ref
    allowed = ref.replace("1776.7.4", "2026.12.8").replace(
        "4 JUL 1776 12:00", "8 DEC 2026 00:12"
    ).replace("Memory usage 291&41 (4998921 still untouched)",
              "Memory usage 300&50 (5999999 still untouched)").replace(
        " 2897 words of memory out of 3001", " 4556 words of memory out of 5000000"
    ).replace("glue set 3", "glue set 16341.99998").replace(
        "%CAPSULE604", "%CAPSULE1441"
    )
    bad = ref.replace("This line is substantive.", "This line changed.")
    bad_capsule = ref.replace("4000o1", "4000o2")

    def run(text: str) -> int:
        with tempfile.TemporaryDirectory() as d:
            a = Path(d) / "ref.log"
            b = Path(d) / "act.log"
            a.write_text(ref, encoding="utf-8")
            b.write_text(text, encoding="utf-8")
            return report(a, b, 5)

    ok = True
    if run(same) != 0:
        print("self-test: identical files were not accepted", file=sys.stderr)
        ok = False
    if run(allowed) != 0:
        print("self-test: allowed differences were not accepted", file=sys.stderr)
        ok = False
    if run(bad) != 1:
        print("self-test: substantive difference was not detected", file=sys.stderr)
        ok = False
    if run(bad_capsule) != 1:
        print("self-test: changed dependent variable was not detected", file=sys.stderr)
        ok = False
    print("self-test:", "ok" if ok else "failed")
    return 0 if ok else 1


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", nargs="?", type=Path)
    parser.add_argument("actual", nargs="?", type=Path)
    parser.add_argument("--kind", choices=("trip", "trap"))
    parser.add_argument("--limit", type=int, default=10)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if not args.reference or not args.actual:
        parser.error("REFERENCEとACTUALが必要です（または--self-test）")
    return report(args.reference, args.actual, args.limit)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
