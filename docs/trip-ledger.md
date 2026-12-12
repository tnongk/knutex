# TRIP/TRAP の照合と差分台帳

2026-12-10 時点（2026-12-12 に §6 の停止位置を再確認）。TRIP のログ・DVI と TRAP のログ・GF・TFM を、固定した参照出力と照合した記録である。対象は[実装チェックリスト](implementation-checklist.md)の「照合と差分台帳の保存」の部分だけで、互換動作を製品に残す方針（D-02）は判断待ちのまま扱わない。合格条件と比較の手順は[trip.md](trip.md)に従う。

## 1. 実行条件

| 項目 | 値 |
| --- | --- |
| 日時 | 2026-12-10（日本時間） |
| knutex の版 | 枝 `oc-queue/trip-trap-crosscheck`、`18e4454` |
| 参照実行の道具 | TeX Live 2025（Nix）。TeX 3.141592653、Metafont 2.71828182、DVItype 3.6、GFtype 3.1、TFtoPL 3.3、PLtoTF 3.6 |
| 診断の設定 | `error_line=64`、`half_error_line=32`、`max_print_line=72`。環境変数で与え、`scripts/trip-reference.sh` が設定する |
| 変えられない設定 | `mem_top=mem_max=3000` などの容量と MF の画面表示ルーチン。配布バイナリのコンパイル時定数なので、差は容量などとして台帳に残す。`screen_width.mf`・`screen_depth.mf`・`gf_buf_size` は名前付きの環境変数にできないが、`TEXMFCNF` の上書きで与えられる（今回の照合結果には影響しなかった） |
| 参照資料 | [`upstream/knuth/`](../upstream/knuth/README.md)の TRIP/TRAP 資料。SHA-256 を `shasum -a 256 -c SHA256SUMS` で検証し、全件一致 |
| 比較器 | [`scripts/trip-compare.py`](../scripts/trip-compare.py)。`--self-test` が通る |
| 作業場所 | `target/trip-reference/`。レポートは `target/trip-reference/reports/` に残る（リポジトリ内） |

手順は原典の TRIP/TRAP 手順書の骨子に従う。TRIP は `pltotf trip.pl`→`tex -ini '\input trip'`（INITEX）→`tex '&trip  trip'`（本実行）→`dvitype`、TRAP は `mf -ini '\input trap'`（INIMF）→`mf '&trap  trap'`（本実行）→`tftopl`・`gftype`。

## 2. 照合の結果

許容分類は原典の Appendix A の項目（TRIP は a〜g、TRAP は a〜g）に対応する。`unclassified` が0の行だけが許容内で、それ以外は未解決として台帳に残す。

| 比較 | 参照行数 | 実測行数 | date | build | invocation | rounding | capacity | capsule | unclassified |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| TRIP ログ（INITEX、`tripin.log`） | 465 | 465 | 1 | 1 | 1 | 0 | 4 | 0 | 0 |
| TRIP ログ（本実行、`trip.log`） | 7306 | 7308 | 0 | 1 | 4 | 8 | 22 | 0 | 1 |
| TRIP DVI→`trip.typ` | 1214 | 1214 | 1 | 1 | 0 | 3 | 0 | 0 | 0 |
| TRAP ログ（INIMF、`trapin.log`） | 179 | 179 | 2 | 0 | 0 | 0 | 3 | 0 | 0 |
| TRAP ログ（本実行、`trap.log`） | 4266 | 4231 | 1 | 0 | 1 | 0 | 10 | 39 | 37 |
| TRAP GF→`trap.typ` | 210 | 482 | 1 | 1 | 0 | 0 | 0 | 0 | 299 |
| TRAP TFM→`trap.pl` | 490 | 490 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

行数以外の一致も確かめた。

- TRIP の DVI は 16ページ・2920バイトで、参照ログの「Output written on trip.dvi (16 pages, 2920 bytes)」と一致する。
- TRAP の GF は5文字・1028バイトで、参照ログの「Output written on trap.72270gf (5 characters, 1028 bytes)」と一致する。
- TRAP の TFM を `tftopl` した出力は `trap.pl` と完全に一致する。
- TRAP の GF は、GFtype の画像表示を除いて命令列（paint・skip・newrow・special）が参照と一致する。正規化後の残差は3か所だけで、いずれも表示の制限に由来する（§4.2）。

## 3. 差分台帳: 許容内

原典の Appendix A が明示的に許す差。判定を変えた理由も残す。

| 分類 | 例 | 原典の項目 |
| --- | --- | --- |
| date・build・invocation | 日時、`(TeX Live 2025/nixos.org)`、`**` 行の空白、ファイル名 | TRIP (a)・TRAP (a) |
| rounding | `\vbox(...), glue set 16342.0fil` 対 `16341.99998fil`、DVI の座標、アクセント用カーン | TRIP (b)(c)・TRAP (g) |
| capacity | メモリ・文字列・カプセル以外の容量統計（`words of memory`、`multiletter control sequences`、`stack positions`、`words of font info`、`Hyphenation trie` の上限など） | TRIP (d)(f)(g)・TRAP (b)(d)(e) |
| capsule | `%CAPSULE1370` 対 `%CAPSULE1495`。依存変数の名前と式の形は同じ | TRAP (f) |

`errors` の回復表示や `l.NN ...` の文脈行の差は、`max_print_line` を原典の72に合わせたことで消えた。残る capacity 行は、配布バイナリの容量が原典と違うためである。

## 4. 差分台帳: 未解決（`unclassified`）

### 4.1 一覧

| # | 比較 | 件数 | 差 | 原因 | 措置 |
| --- | --- | --- | --- | --- | --- |
| 1 | TRIP ログ本実行 | 1行 | 断行例外が参照 2 に対し 1 | 未確定。TeX Live 2025 の `\hyphenation` の扱いの差と見られる | 未解決。P2 で調査する |
| 2 | TRAP ログ本実行 | 10ハンク | `Calling BLANKRECTANGLE(...)`・`Calling PAINTROW(...)`・`Calling UPDATESCREEN` が実測に無い | trapman 手順1の change file（画面ルーチンをログへ記録する）を入れた MF でないと出ない | 原典指定の MF を用意するまで記録 |
| 3 | TRAP ログ本実行 | 1ハンク | カプセル番号の桁数が違い、行の折り返し位置がずれる | 桁数が変わると `max_print_line` の切れ目が動く | 実質は (f) の範囲。展開して番号を正規化すると内容は一致する |
| 4 | TRAP GF→TYP | 299行（12ハンク） | 大きい字形の画像行が実測に出て、参照は「too large to be displayed in full」で抑制 | GFtype の `top_pixel` などのコンパイル時定数が違う。trapman 手順5は「通常の値」を仮定する | 同じ定数の GFtype を用意するまで記録 |

### 4.2 補足

1. 断行例外は、参照が最終統計で「2 hyphenation exceptions out of 307」、実測が「1 hyphenation exception out of 8191」とする。後半は容量なので TRIP (d) の範囲だが、前半の使用数は動作の差であり、容量として隠さない。
2. 画面ルーチンの記録は、参照にあって実測に無い。MF の計算結果ではなく表示の記録なので、GF・TFM・ログの実質内容には影響しない。
3. GF の比較では、画像行・「too large」の行・空行を除いて日時を正規化すると、残差は空行・隅の座標・special 文字列の折り返しの3か所だけになる。GF の命令列は一致し、special 文字列も内容は一致する（折り返しだけが違う）。GF ファイルも参照と同じ1028バイトである。
4. DVItype の出力は、TRIP の手順書が許す日時・ビルド表示・丸め3行だけが異なる。

## 5. 解消した差

2026-12-08 の記録（[trip.md](trip.md#8-参照実行の記録2026-12-08)）では、ログの `unclassified` が TRAP 本実行527、TRIP 本実行583などだった。原因は `max_print_line` などの診断設定が配布バイナリの既定と違うことだった。

| 段階 | TRAP INIT | TRAP 本実行 | TRIP INIT | TRIP 本実行 | TRAP GF |
| --- | --- | --- | --- | --- | --- |
| 設定なし・旧比較器 | 24 | 527 | 31 | 583 | 303 |
| 原典の診断設定・旧比較器 | 0 | 81 | 3 | 18 | 303 |
| 原典の診断設定・現比較器 | 0 | 37 | 0 | 1 | 299 |

診断設定は `error_line=64`、`half_error_line=32`、`max_print_line=72` を環境変数で与えた。比較器の変更は、原典が許す差（小数の `glue set`、カプセル番号、容量統計）の分類と、末尾の空行の除去だけである。実質的な差を消す変更はしていない（`--self-test` が実質差の検出を確かめる）。

## 6. knutex 側の状態

差分を取るには knutex が TRIP/TRAP の成果物を出す必要があるが、現時点では出せない。

| 段階 | 最初の不一致 |
| --- | --- |
| TRIP 本実行 | 76/448（76：51） `未定義または未対応の制御綴です: 制御綴("hbadness")`（73行目の `\patterns` は tex.web の new_patterns（言語コードを根にした三分木・演算表・重複の診断。INITEX 以外では診断して右括弧まで読み飛ばす）として移植して通過した。72行目の `\hyphenation` は tex.web の new_hyph_exceptions（例外辞書）として移植して通過した。61行目の `\badness` の単独出現は tex.web の forbidden case（any_mode(last_item)）で、report_illegal_case（you_cant の診断とトークンの無視。非停止モードの error は表示だけ）として移植して通過した。診断の文面・誤り回復を製品に残すかは D-02 の判断待ちのまま。67行目以降の `\mag`・`\righthyphenmin`・`\showboxbreadth`・`\showboxdepth`・`\tracingstats`・`\tracinglostchars`・`\tracingparagraphs`・`\tracingpages`・`\language` は tex.web の int_par、`\chardef` は shorthand_def（char_given）、`\hyphenchar` は assign_font_int として移植した。55行目の `\everypar`・`\output` などのトークン列表パラメタは assign_toks に沿って移植し、段落開始時に `\everypar` を積む所まで入れた。60行目の `\message` の中の `\string` は convert の string_code として移植した。`\font`の`at`/`scaled`とtrip.plのTFM化で22:16、対話程度で26:3、`\lccode`で26:15、`\mathchardef`で26:27、拡大率の誤り回復で27:13、scan_intの「Missing number」の回復で28:20、scan_eight_bit_intの「Bad register code」の回復で29:14、ident_val の字体識別子で30:11、ページ寸法の読み書きで30:25、filll の頭打ちで32:3、大陸式小数点で40:3を通過した） |
| TRAP 本実行 | 25/170（25：1） `未定義のMETAFONT変数です: ÿ`（23行目の `exitif p` は get_boolean の回復で未定義の条件を偽にして通過。24行目の `scantokens` が実行した `char-1` の文字は、mf.web では不正文字として読み飛ばすが、knutex の字句は ASCII の外を識別子文字として受け入れるため未定義の変数になる。文字列をバイト列にするか Unicode のままにするかは判断が要る。[D-05 入力・Unicode](decisions/d-05-input-unicode.md)） |
| TRAP INIMF | 22/170（22：5） `METAFONTのbase保存（dump）はD-08の判断待ちです`（4行目の `++` は bad_binary、5行目の `let=,` は等号挿入、8行目の `forever` はコロン挿入、12行目の `$:=x` は内部量への未知の代入として無視、16行目の `(-.5;` は右括弧の不足を挿入、でそれぞれ警告。16行目の `foo begintext ... endtext;` は呼出し側の区切りで text 引数を読んで通過し、22行目の `next\;` で `dump` を実行する所で止まる。base の保存形式は D-08 の判断待ち。[D-08 base/format](decisions/d-08-format-base.md)） |

2026-12-12 に `cargo test --offline --test trip_probe -- --ignored --nocapture` を実行し、上の3つの位置（TRIP 76/448（76：51）・TRAP 25/170（25：1）・INIMF 22/170（22：5））が `src/互換プロファイル.rs` と `tests/trip_probe.rs` の記録に一致することを再確認した（TRIP は 45/448（45：3）から 54/448（54：19）、55/448（55：3）、60/448（60：29）、61/448（61：41）、67/448（67：3）、72/448（72：14）を経て 73/448（73：71）、76/448（76：51）へ前進、TRAP・INIMF は後退なし）。

そのため TRIP のログ・DVI、TRAP のログ・GF・TFM は未生成で、比較器に掛けられない。`cargo test --offline --test trip_probe -- --ignored --nocapture` が上の3つの位置をプロファイルの記録と照合して通る。knutex が成果物を出せるようになったら、同じ比較器と参照資料で照合する。

## 7. D-02

互換動作を製品に残すかどうか（D-02）は判断待ちである。この記録は照合の結果と差分の分類を残すだけで、方針を決めない。現在の状態・選択肢・影響は [D-02 互換性の目標と互換動作の保持](decisions/d-02-compatibility.md) に集めた。

## 8. 再現

Nix の TeX Live 道具立てがある環境で、リポジトリの根から次を実行する。

```sh
nix-shell --run 'scripts/trip-reference.sh'
python3 scripts/trip-compare.py --self-test
cargo test --offline --test trip_probe -- --ignored --nocapture
```

`scripts/trip-reference.sh` は作業ディレクトリを `target/trip-reference/` に作り、各比較のレポートを `reports/` へ残す。参照資料の検証は `(cd upstream/knuth && shasum -a 256 -c SHA256SUMS)`。
