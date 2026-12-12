# TRIP/TRAPを互換性の目標にする

2026-12-12時点。TeX側のTRIPとMETAFONT側のTRAPを、原典との互換性を判断する中心的な目標に置く。参照実行の確認、knutexの互換プロファイルによる最初の不一致の再現、参照出力との照合と差分台帳の保存まで進んだ（[差分台帳](trip-ledger.md)）。この文書は、対象版、実行条件、比較規則、許容差分の記録方法を先に決め、通過を後から宣言しないためのものである。

## 1. 位置づけ

TRIPとTRAPは、KnuthがTeX82とMETAFONTの開発で使った拷問テストである。通常の利用例では通らない境界・誤り回復・容量・入出力を一つの入力に詰め、正しいログ、DVI、GF、TFMと比較する。原典の配布物に、入力、参照ログ、参照出力が含まれている。

- TeX: [systems/knuth/dist/tex/](https://www.ctan.org/tex-archive/systems/knuth/dist/tex/)
- METAFONT: [systems/knuth/dist/mf/](https://www.ctan.org/tex-archive/systems/knuth/dist/mf/)

この目標は、D-02（互換性の目標）とP2（原実装の移植検証）の判断材料にする。通過だけで全入力への完全互換を証明したとは扱わない。TRIP/TRAPは原典の版に依存するため、版・設定・差分を記録と一緒に保存する。

## 2. 合格条件

### 2.1 TRIP

入力と参照資料:

| ファイル | 用途 |
| --- | --- |
| `trip.tex` | テスト入力 |
| `trip.pl` | 専用字体`trip`のプロパティリスト |
| `tripin.log` | INITEX実行時の正しいログ |
| `trip.log` | 本実行の正しいログ |
| `trip.typ` | 本実行のDVIをDVItypeした正しい出力 |
| `trip.fot` | 端末出力の参照 |
| `tripman.tex` | 手順と許容差分の原典 |

手順の骨子は次のとおり。

1. `pltotf trip.pl trip.tfm`と`tftopl trip.tfm`で往復し、`trip.pl`と一致することを確かめる。
2. 原典の指定どおりにビルドしたINITEXで`trip.tex`を読み、`tripin.log`と比較する。
3. `trip.tfm`を使う本実行で`trip.log`、`trip.dvi`、`tripos.tex`を作る。
4. `trip.log`を参照ログと比較する。
5. `dvitype`で`trip.dvi`を`trip.typ`相当へ変換し、参照と比較する。

参照ログとの差分は、原典のAppendix Aが許す範囲だけを許容する。

- 日時とファイル名。
- `\hbox`・`\vbox`表示の`glue set`の端数。
- アクセント用カーニングの端数。
- `stack_size`などの容量値。
- 英語以外のヘルプメッセージ。
- 文字列の総数・長さ。
- メモリ配置に由来する使用量統計。

### 2.2 TRAP

入力と参照資料:

| ファイル | 用途 |
| --- | --- |
| `trap.mf` | テスト入力 |
| `trap.pl` | 専用字体のプロパティリスト |
| `trapin.log` | INIMF実行時の正しいログ |
| `trap.log` | 本実行の正しいログ |
| `trap.typ` | GFをGFtypeした正しい出力 |
| `trap.fot` | 端末出力の参照 |
| `trapman.tex` | 手順と許容差分の原典 |

手順の骨子は次のとおり。

1. 原典の指定どおりにビルドしたINIMFで`trap.mf`を読み、`trapin.log`と比較する。
2. 本実行で`trap.log`、`trap.72270GF`、`trap.tfm`を作る。
3. `trap.log`を参照ログと比較する。
4. `gftype`でGFを`trap.typ`相当へ変換し、参照と比較する。
5. `tftopl`でTFMを`trap.pl`相当へ変換し、参照と比較する。

TRAPの許容差分はTRIPと似ているが、整数除算の負数処理、カプセル番号、スクリーン記録の設定も対象になる。原典のAppendix Aに従う。

## 3. 実行条件を固定する

TRIP/TRAPは、容量と診断行の設定がログに現れる。比較のたびに変えない。

- TRIP: `mem_min=1`、`mem_bot=1`、`mem_top=mem_max=3000`、`error_line=64`、`half_error_line=32`、`max_print_line=72`、その他は`tex.web`の標準値。
- TRAP: `mem_top=mem_max=3000`（`mem_min`が0でなければ`mem_min+3000`）、`error_line=64`、`half_error_line=32`、`max_print_line=72`、`screen_width=100`、`screen_depth=200`、可能なら`gf_buf_size=8`、`debug`/`gubed`を無効化、スクリーン出力をログへ記録する変更を入れる。

Rust版では、これらの値を通常の字形生成とは別の**互換プロファイル**として持つ。通常運用の容量拡張と混ぜない。プロファイル名、設定値、原典の版を実行記録に残す。

実装は `src/互換プロファイル.rs` に置く。`TRIP` と `TRAP` の二つのプロファイルが、原典の版、入力と参照資料の経路と SHA-256、容量、診断・画面設定、段階ごとの最初の不一致を持つ。入力と参照資料のハッシュは `upstream/knuth/SHA256SUMS` と同じ値で、`tests/trip_probe.rs` が保存内容を照合するので、版や入力が入れ替われば最初の不一致の再現を信じない。TRAPの容量は `mem_min=0` を選び、原典の「`mem_min` が0でなければ `mem_min+3000`」の規則に対して `mem_top=mem_max=3000` とした（METAFONTには`mem_bot`がないため記録は`None`）。設定の整合検査は `tex.web`・`mf.web` の「定数の整合を確かめる」節に対応させ、`error_line`/`half_error_line`、`max_print_line≥60`、`mem_top≥下端+1100`、`mem_max<max_halfword`、`gf_buf_size` が8の倍数、TRIPの `mem_top≥267` を確かめる。現行エンジンはまだ容量を数えないため、容量値は記録と設定の整合検査に使い、最初の不一致の再現は入力・実行段階・停止位置と診断で確かめる。

## 4. 比較の作り方

比較は目視ではなく、正規化と差分の記録で行う。

1. **取得と固定**: 原典のファイルを`upstream/knuth/trip/`と`upstream/knuth/trap/`へ無改変で保存し、SHA-256を記録する。取得元、取得日、原典内の版も残す。完了。
2. **正規化**: 日時、絶対パス、実行ファイル名など、原典が許容する差分だけを正規化する。許容外の差を正規化で隠さない。比較器は[`scripts/trip-compare.py`](../scripts/trip-compare.py)に置く。
3. **差分台帳**: 参照と一致しない行を、原典の許容項目（a〜g）と、未実装・未一致の別に分類する。判定を変えた理由も残す。
4. **成果物の比較**: TRIPはログと`dvitype`出力、TRAPはログ、`gftype`出力、`tftopl`出力を別々に比較する。一つが一致しても他を省略しない。
5. **再実行**: 同じ版・設定・入力から同じ結果を再生成できることを確かめる。

比較器は次の区別を出す。許容差を黙って消さず、`unclassified`が残る限り合格にしない。

- `date`: 日時とbase/formatの作成日。
- `build`: 配布物が付けるビルド表示（`(TeX Live ...)`など）。
- `invocation`: `**`行の空白など、起動方法で変わる部分。
- `rounding`: `glue set`、アクセント用カーネング、DVIの座標値の端数。
- `capacity`: メモリ・文字列・容量の統計。
- `capsule`: TRAPの`%CAPSULE`番号。依存変数の名前と式の形が同じときだけ許す（TRAP Appendix A (f)）。
- `unclassified`: 上記以外。原典の許容外であり、未実装・不一致として扱う。

```sh
nix-shell
python3 scripts/trip-compare.py --self-test
python3 scripts/trip-compare.py REFERENCE.log ACTUAL.log
```

現時点のRust版は最小TeX/METAFONTサブセットであり、TRIP/TRAPの先頭付近で未対応構文に当たる可能性が高い。最初の実行では合格を目指さず、**最初に一致しなくなった位置**を記録し、未対応項目をP2の作業へ分解する。

## 5. 参照実装の扱い

比較の基準は原典に含まれる参照ログと参照出力であり、TeX Liveの実行結果ではない。ただし、比較器自身が正しいことを確かめるために、`shell.nix`の本物のTeX/METAFONTを参照実行に使う。

- 参照実行は開発時の検証だけに使い、knutexのビルド・実行・同梱物へ依存させない。
- 本物のINITEX/INIMFを原典指定の容量で用意できない場合は、参照ログを基準にし、比較器の動作確認だけを別の小さな入力で行う。
- 参照実行のバイナリ、変更ファイル、設定、取得元を記録する。

`shell.nix`は`mf`、`gftopk`、`gftype`、`pk2bm`、`dvitype`、`pltotf`、`tftopl`、画像比較用のツールを提供する。

## 6. 段階

1. **資料の固定**: `trip.*`と`trap.*`を取得し、SHA-256と版を`upstream/knuth/`へ記録する。完了。
2. **比較器**: 正規化・差分・台帳出力を`scripts/trip-compare.py`に置き、`--self-test`で検証する。完了。
3. **参照実行**: 原典指定の容量を持つINITEX/INIMFは用意できず、配布バイナリの本物のTeX/METAFONTを原典の診断設定（`error_line=64`・`half_error_line=32`・`max_print_line=72`）で実行し、参照ログを基準にした（2026-12-10。[差分台帳](trip-ledger.md)）。容量など変えられない設定の差は台帳の許容項目に分類する。
4. **最初の実行**: knutexの互換プロファイルで`trip.tex`と`trap.mf`を実行し、最初の不一致を記録する。完了（2026-12-09）。`\immediate`・`\catcode`・整数パラメタと行末処理・`\outer`の移植後、TRIPは`\badness`（20:3）で止まった。last_itemの内部値（`\badness`・`\inputlineno`）の移植後は`\fontdimen`（21:3）で止まった。`\fontdimen`と`\nullfont`の移植後（2026-12-11）は22行目の`\font\trip`（22:16）で止まった。`\font`の`at`/`scaled`とtrip.plのTFM化（`プロパティ`）の移植後は、26行目の`\nonstopmode`（26:3）で止まった。対話程度（`\batchmode`・`\nonstopmode`・`\scrollmode`・`\errorstopmode`）の移植後は、同じ26行目の`\lccode`（26:15）で止まった。`\lccode`（tex.web の def_code と scan_char_num の範囲外の回復）の移植後は、同じ26行目の`\mathchardef`（26:27）で止まった。`\mathchardef`（tex.web の shorthand_def と scan_fifteen_bit_int の範囲外の回復）、数値定数の八進・十六進（scan_int）、キーワードの大文字照合（scan_keyword）の移植後は、27行目の`\font\rip=trip\a`が読む拡大率の範囲検査（27:13）で止まった。拡大率の誤り回復（tex.web の new_font は範囲外を1000に直して続行する）の移植後は、28行目の`\countdef\countz`がレジスタ番号を読む所（28:20）で止まった。scan_intの「Missing number, treated as zero」の回復（読み過ぎたトークンを入力へ戻して0で続行する）を移植した後は、29行目の`\toksdef\tokens=256`がレジスタ番号を読む所（29:14）で止まった。scan_eight_bit_intの「Bad register code」の回復（範囲外を0に直して続行する）を移植した後は、30行目の`\showthe\font`が字体識別値を内部値として読む所（30:11）で止まった。`\the\font`の字体識別子（ident_val）を移植した後は、同じ30行目の`\showthe\pageshrink`がページ寸法を内部値として読む所（30:25）で止まった。ページ寸法（page_so_far）の読み書きと`\pagegoal`などの内部値を移植した後は、32行目の無限次数超過（32:3）と40行目の大陸式小数点（40:3）の回復を経た。45行目の`\splittopskip`（分割トップのグルー）・`\splitmaxdepth`・`\boxmaxdepth`（寸法）を tex.web の glue_par・dimen_par として移植し、49行目の`\belowdisplayshortskip -\count33sp plus 46pt`は scan_glue が整数の内部値の後に単位を読む（scan_dimen(mu,false,true)）ように直して通過した。54行目の`\floatingpenalty`・`\holdinginserts`を tex.web の int_par（floating_penalty_code=42、holding_inserts_code=53）として移植した。55行目の`\everypar`は tex.web の assign_toks に沿って、`\output`・`\everypar` などのトークン列表パラメタ（代入・グループ復元・`\the` 読み取り）として移植し、新しい段落の開始時に `\everypar` を入力へ積むところまで入れた。60行目の `\message` の中の `\string` は tex.web の convert の string_code として移植し、引数のトークンを展開せずに表記へ変える（制御綴は退避文字と名前、空名は `\csname\endcsname`、`\outer` も読める）。61行目の `\badness` の単独出現は、原典の forbidden case（any_mode(last_item)）として report_illegal_case（you_cant の診断とトークンの無視）を移植し、次に67行目以降の `\mag`・`\righthyphenmin`・`\showboxbreadth`・`\showboxdepth`・`\tracingstats`・`\tracinglostchars`・`\tracingparagraphs`・`\tracingpages`・`\language` を tex.web の int_par、`\chardef` を shorthand_def（char_given）、`\hyphenchar` を assign_font_int として移植した。72行目の `\hyphenation` は tex.web の new_hyph_exceptions（例外辞書）として移植し、語中の `\char`（char_num）と char_given も文字として扱うようにして通過した。73行目の `\patterns` は tex.web の new_patterns（言語コードを根にしたパターンの三分木と演算表。INITEX 以外では診断して右括弧まで読み飛ばす）として移植した（2026-12-12）。次は76行目の `\hbadness`（76:51、int_par 未移植）で止まる。TRAPの本実行とINIMF側はその後の移植で進み、2026-12-12現在は本実行が25/170（25：1）、INIMF側が22/170（22：5）で止まる（INIMF は `dump` の base 保存が D-08 の判断待ち）。
5. **差分の解消**: 未対応の展開・数値・入出力・診断をP2の項目へ分け、許容差分だけを残す。一部: 参照実行側は原典の診断設定で照合し、残る未分類を[差分台帳](trip-ledger.md)へ記録した。knutex 側は最初の不一致で止まるため未着手。
6. **合格の記録**: TRIP/TRAPそれぞれの実行記録、差分台帳、未対応範囲を保存し、P2の完了条件と照合する。一部: 実行条件と照合結果、差分台帳を[差分台帳](trip-ledger.md)へ保存した。合格の判定は未着手。

## 7. 現状

- 原典のテスト資料は2026-12-07に`upstream/knuth/trip/`と`upstream/knuth/trap/`へ無改変で固定した。版とSHA-256は[upstream/knuth/README.md](../upstream/knuth/README.md)に記録した。
- 比較器`scripts/trip-compare.py`を作り、同一ファイル、許容差分、実質差分の`--self-test`を通した。
- TRAPの`trap.pl`は`pltotf`→`tftopl`の往復で完全に一致した。
- 参照実行はNixシェルの本物の`mf`/`tex`で確認した。TRIPのDVItype出力は日時・ビルド表示・丸め3行だけで、TRAPのTFM→PLも完全に一致した。ログはコンパイル時設定の違いで行折り返しが残る。TRAPのGF→TYPは未一致。
- knutex側のTRIP/TRAP互換プロファイルを追加し、原典入力の最初の不一致を再現した（現在はTRIP 76/448（76：51）、TRAP 25/170（25：1）、TRAPのINIMF 22/170（22：5））。プロファイルの設定と資料のSHA-256は`tests/trip_probe.rs`の通常試験で検査する。
- 2026-12-10に参照実行を原典の診断設定（`error_line=64`、`half_error_line=32`、`max_print_line=72`）でやり直し、照合と差分台帳を[差分台帳](trip-ledger.md)へ保存した。TRIPのDVItype出力、TRAPのINIMFログ、TRAPのTFM→PLは`unclassified`が0。TRIPのINITEXログも0。残る未分類は、TRIP本実行の断行例外数1行、TRAP本実行の画面ルーチンの記録とカプセル番号による折り返し、TRAPのGFtype画像表示である。

## 8. 参照実行の記録（2026-12-08）

Nixシェルの本物のTeX/METAFONTで参照実行を確認した。目的は比較器と素材の確認であり、合格判定ではない。

### 8.1 比較器

[`scripts/trip-compare.py`](../scripts/trip-compare.py)を作った。原典が許容する日時・パス・容量・丸め・起動行・ビルド表示を分類し、それ以外を`unclassified`として残す。`--self-test`で同一ファイル、許容差分、実質差分を確認済み。

参照実行と比較をまとめて再現するには、Nixシェルで次を実行する。

```sh
nix-shell --run 'scripts/trip-reference.sh'
```

レポートは`target/trip-reference/reports/`に残る。

### 8.2 TRAP

`mf`（Metafont 2.71828182）で実行した。

- `mf -ini '\input trap'`は179行のログを作った。参照`trapin.log`（179行）との差は、日時2、容量3、`unclassified`24（行折り返しと表示長）。
- `mf '&trap  trap'`は`trap.log`（4219行）、`trap.72270gf`、`trap.tfm`を作った。参照`trap.log`（4266行）との差は、容量5と`unclassified`527（行折り返しとエラー回復の表示）。
- `tftopl trap.tfm`（MFが生成したTFM）の出力は参照`trap.pl`と完全一致した。これがTRAPの手順6の比較である。
- `pltotf trap.pl trap.tfm`→`tftopl`の往復は、入力PLのコメントと省略された既定ヘッダのため一致しない。TRAPの手順はこの往復を要求せず、上記のMF生成TFM→PLを比較する。
- `gftype -images -mnemonics trap.72270gf`の出力は参照`trap.typ`と一致しなかった（482行対210行）。GFの内容ではなく、GFtypeの`top_pixel`などのコンパイル時表示設定の違いによる可能性が高い。同じ設定のGFtypeを用意して分けて確認する。

### 8.3 TRIP

`tex`（TeX 3.141592653）で実行した。

- `tex -ini '\input trip'`は`trip.fmt`と465行のログを作った。参照`tripin.log`（465行）との差は、容量1と`unclassified`31（行折り返し）。
- `tex '&trip  trip'`は`trip.log`（7286行）、`trip.dvi`、`tripos.tex`を作った。参照`trip.log`（7306行）との差は、行折り返しとエラー回復の表示が中心。
- `dvitype -output-level=2 -dpi=72.27 -magnification=0 -page-start='*.*.*.*.*.*.*.*.*.*' trip.dvi`の出力は1214行で参照`trip.typ`と一致した。比較器の結果は日時1、ビルド表示1、丸め3だけで、`unclassified`は0だった。

### 8.4 差分の原因

ログの`unclassified`は、原典が`max_print_line=72`、`error_line=64`、`mem_top=3000`などで作られているのに対し、配布バイナリのコンパイル時設定が異なるため、行の折り返しとエラー回復の表示がずれることによる。TRIPのDVItype出力とTRAPのTFMは、丸めを除いて一致しており、参照パイプライン自体は正しく動いている。

TRIP/TRAPのログ合格には、原典と同じコンパイル時設定を持つ実行系を用意するか、knutex側の互換プロファイルでその設定を再現する必要がある。TRAPのGF出力は、GFtypeの`top_pixel`などの設定も含めて別に確認する。

## 9. knutexの最初の実行（2026-12-08）

2026-12-09に互換プロファイルを追加した。現在の最小サブセットへ原典入力を渡し、最初に止まる位置を確認した。合格判定ではない。

- TRIP: `trip.tex`の2行目は`\immediate\catcode `{ = 1 \endlinechar=13`である。`\immediate`・`\catcode`（代入と復元、`` `\x ``形式の文字番号）に続き、整数パラメタ`\endlinechar`と行末処理、`\outer`（プレフィクスと外側マクロの扱い）、`^^`による文字コードの短縮、`\defaulthyphenchar`/`\defaultskewchar`、`\the\catcode`などの文字コード表の読み取りを移植した。20行目の`\badness`（20:3）は、tex.webのlast_itemとして`last_badness`を内部値で返すようにした（`\inputlineno`も同じ段で扱う）。21行目の`\fontdimen`は、tex.webの`find_font_dimen`・`assign_font_dimen`に沿って移植した（2026-12-11）。番号を`scan_int`で、字体を`scan_font_ident`の範囲（`\font`で定義した字体と`\nullfont`）で読み、`=`は任意、値は`scan_normal_dimen`で読む。足りないパラメータは最後に読み込んだ字体だけ0で埋めて増やし、それ以外は診断する。字体情報は原典どおり常に大域で、グループ復元の対象にしない。`\nullfont`は文字を持たず七つのパラメータが0の空字体として、読み込んだ字体群とは別に持つ。これで21行目を通過した。22行目の`\font\trip`は診断が`trip.tfm`を用意しないため22:16で止まっていたが、`\font`の`at`/`scaled`（tex.webの`new_font`・`read_font_info`）と、trip.plをTFMへ変換する`プロパティ`（PLの十進値を有理数で読み、合字表はmf.webの「Finish the TFM file」の並びで書く）を移植した。変換したtrip.tfmは参照のtrip.tfmと字形寸法・fontdimen・合字カーン・拡張文字が一致する（開発時の照合）。26行目の`\nonstopmode`（26:3）は、tex.webの`new_interaction`に沿って`\batchmode`・`\nonstopmode`・`\scrollmode`・`\errorstopmode`を大域変数（`対話程度`）へ設定する原始命令として移植した。原典と同じくグループ復元の対象にせず、形式には保存する。その後、`\lccode` を tex.web の def_code に沿って移植した（scan_char_num の範囲外は診断して0に直す回復も含む。lc_code の形式への保存・読戻しは D-08 の判断待ちなので触れていない）。26行目の`\mathchardef`（26:27）は、tex.web の shorthand_def に沿って制御綴に math_given の意味を与える原始命令として移植した。番号は scan_fifteen_bit_int（0〜32767。範囲外は診断して0に直す。`"8000`=32768 は原典どおり「Bad mathchar」の回復になる）で読み、数式では `\mathchar` と同じ原子、内部値としては chr をそのまま返す。あわせて scan_int の数値定数に八進（`'`）と十六進（`"`）を入れ（十六進の A〜F は原典どおり大文字だけ）、scan_keyword を原典どおり大文字も小文字に一致するようにした。`\font\rip=trip\a`の`\a`は` SCALED 3~2769`へ展開され、`SCALED`がキーワードとして一致した後に`3~2769`（=32769）を拡大率として読む。原典は「Illegal magnification has been changed to 1000」として続行する。tex.webのnew_fontと同じく範囲外を1000に直して続行する回復を移植した。次の28行目の`\countdef\countz`はレジスタ番号を読む所（28:20）で止まっていたが、原典のscan_intの「Missing number, treated as zero」の回復（読み過ぎたトークンを入力へ戻して0で続行する。診断は`展開器`に溜めて実行結果へまとめる）を移植して通過した。次の29行目の`\toksdef\tokens=256`はレジスタ番号を読む所（29:14）で止まっていたが、原典のscan_eight_bit_intの「Bad register code」の回復（範囲外を0に直して続行する）を移植して通過した。次の30行目の`\showthe\font`は字体識別値を内部値として読む所（30:11）で止まった。`\the\font` は tex.web の scan_something_internal の <Fetch a token list or font identifier, provided that level=tok_val> に沿って移植した。`\the` の水準が tok_val のとき、`\font` は現在の字体、`\nullfont` は空字体、`\textfont` などは4ビットの族番号を読んだ数式字体を ident_val として返し、the_toks が凍結字体識別子の制御綴トークンへ変える。字体の識別子の名前は font_id_text と同じくその字体に最後に付いた `\font` の名前にする（`src/状態.rs` の `字体識別名`）。font_id_text は形式に保存しない（D-08 の判断待ち）。同じ名前・大きさの字体を再利用する new_font の同一性判定は未移植なので、参照の `\rip` ではなく現在の字体に付いた名前を表示する（[マクロ展開](macro-expansion.md)）。その後の30:25の`\showthe\pageshrink`は、page_so_far を`状態`の大域変数に移し、`\pagegoal`などの内部値と alter_page_so_far の代入を移植して通過した。32行目の`5fil`の後の`lll`は、tex.webと同じく filll で頭打ちにして診断を残す回復を移植して通過し、40行目の`,00152587890625in`は大陸式の小数点`,`を`.`として読む規則を移植して通過した。あわせて print_scaled の丸め（@'100000-50000 の 50000 は十進）を原典に直した。現在の最初の不一致は 76/448（76：51、`\hbadness` が未定義）である。55行目の `\everypar` は tex.web の assign_toks に沿って、`\output`・`\everypar` などのトークン列表パラメタとして移植した（代入・グループ復元・`\the` 読み取り、および新しい段落の開始時に `\everypar` を入力へ積む所まで）。60行目の `\message` の中の `\string` は convert の string_code として移植した。61行目の `\badness` の単独出現は原典の forbidden case（any_mode(last_item)）で、report_illegal_case（you_cant の診断とトークンの無視）として移植した。互換動作を製品に残すかは D-02 の判断待ちのままである。72行目の `\hyphenation` は tex.web の new_hyph_exceptions（例外辞書）として移植した（2026-12-12。左括弧の走査、lc_code による小文字化、語中のハイフン位置、語尾の言語コード、hyph_size=307 の順序付きハッシュ表。「Not a letter」と「Improper \hyphenation」の回復も入れた）。同段で `\char`（char_num）と main loop の char_given を文字として扱った。続く73行目の `\patterns` は tex.web の new_patterns（言語コードを根にした三分木・演算表・重複の診断。INITEX 以外では右括弧まで読み飛ばす）として移植し、76行目の `\hbadness`（76:51）で止まる（67行目以降の `\mag` などの int_par、`\chardef`、`\hyphenchar` は移植した。`\mag` は `true` 単位と DVI の倍率にも使う）。その前に54行目の `\floatingpenalty`・`\holdinginserts` を tex.web の int_par として移植し、45行目の `\splittopskip`・`\splitmaxdepth`・`\boxmaxdepth` と49行目の整数内部値の単位読みも移植して通過した。1行目はコメントである。
- TRAP: 4行目の`|`をシンボリックトークンとして受理し、26行目の`10000000000000000`はi64超過のリテラルとして`el_gordo`へ飽和させた。`inimf`を偽で初期化してINIMF専用の枝を飛ばした後は、21行目27列の`` `'pass[131072] ``で、baseに定義済みの`` `' ``を未定義の変数として止まった（当時）。2026-12-12現在のTRAP本実行は25/170（25：1）である。

TRAPの`|`、`` ` ``、`!`、`^`、`~`、`#`は字句解析で受理するようにした。リテラルの飽和は、i64に収まらない値だけを`el_gordo`へ丸め、i64内の値は保つ。`inimf`を偽にするのは、TRAPの本実行が`&trap`のbaseを使う通常の評価だからである。これで最初の不一致は数値から条件分岐の構文解析へ進んだ。

当時（2026-12-08）は、21行目は条件文としては処理できたが、選択された`elseif`の枝の先頭にある`` `' ``（一つのシンボリックトークン）で止まった。この枝は、INIMFの初回実行が作る`trap.base`に定義済みのマクロ（`` `' ``、`` '` ``、`next`など）を前提にしている。単一パスの評価器にはbase/formatの仕組みがないため、これは構文の一字修正ではなく、base/format（D-08）とMF機能の不足として扱った。この停止はその後の`find_variable`と誤り回復の移植で解消し、2026-12-12現在のTRAP本実行は25/170（25：1）で止まる（[差分台帳](trip-ledger.md) §6）。検討は[D-08 base/format](decisions/d-08-format-base.md)に置く。

飽和は演算側でも`el_gordo`で行い、警告は`mf::警告を取る()`で取り出せる。TRAPの26行目のリテラル飽和も警告として出る。数値の検討と実験は[D-04 数値モデル](decisions/d-04-numeric-model.md)に置く。

`\immediate`はtex.web §53に合わせ、次の展開済みトークンが`\openout`・`\write`・`\closeout`なら直ちに実行し、それ以外なら入力を戻す。三つの書き出し命令は流れ番号と本文を読み、`\write`の本文は保存時に展開せず、実行時にその時点の定義で展開する。非即時の書き出しはshipout（と終了時）まで保留するので、`\immediate`だけがその場で書く。原典のwhatsitノードはまだ持たないため、箱の中で保留された書き出しもshipout時にまとめて処理する近似である。出力先は`src/書き出し.rs`の`書き出し先`が決め、`記録`はメモリへ、`ディレクトリ`はディレクトリ直下のファイルへ書く。

行末処理はtex.webの`input_ln`・`firm_up_the_line`・`get_next`に合わせ、行を読む時点の`\endlinechar`を`buffer[limit]`へ置き、ほかの文字と同じくcatcodeで処理する。0〜255の外（原典の`end_line_char_inactive`）なら付けない。`\endlinechar`・`\escapechar`・`\newlinechar`は名前付き整数パラメタとして代入・グループ復元・`\the`読み取りを持ち、`\write`の表示は`print_esc`（退避文字）と`print_char`（改行文字）に従う。`\showthe`・`\show`・`\message`の診断出力は`文書.診断`へ記録し、`\openin`/`\read`の行と読み込み流れの開閉はまだ扱わない。`tests/parameters.rs`と`src/scanner.rs`の単体試験で、代入と復元、行末文字が付く・付かない境界（255と256、負の値）、英字の行末文字が制御語へ取り込まれる規則、行を読む時の値を使う規則を検証した。

最初の不一致は次の診断で再確認できる。通常評価とINIMF側の両方を出す。この診断は節目の全件（`cargo test --offline -- --include-ignored`）にも含まれる。

```sh
cargo test --offline --test trip_probe -- --ignored --nocapture
```

現在の出力:

```
TRIP プロファイル: TRIP Version 3, January 1990 / TeX 3.141592653; 入力 upstream/knuth/trip/trip.tex; 容量 mem_min=1 mem_bot=1 mem_top=3000 mem_max=3000; 診断 error_line=64 half_error_line=32 max_print_line=72
TRIP: 未定義または未対応の制御綴です: 制御綴("hbadness") (76:51)
TRAP プロファイル: TRAP Version 2, January 1990 / METAFONT 2.71828182; 入力 upstream/knuth/trap/trap.mf; 容量 mem_min=0 mem_top=3000 mem_max=3000; 診断 error_line=64 half_error_line=32 max_print_line=72 screen_width=100 screen_depth=200 gf_buf_size=8 画面をログへ
watch this
TRAPの警告: 数値リテラルが上限を超えたため 2147483647 へ飽和しました（655360000000000000000）
TRAPの警告: Missing symbolic token inserted（mf.webのget_symbolと同じく INACCESSIBLE を挿入）
TRAPの警告: Extra tokens will be flushed（mf.webと同じく文末まで読み飛ばす）
TRAPの警告: 式を始められないトークンです。0を挿入して続行します（mf.webのbad_expと同じ）
TRAPの警告: Missing ` INACCESSIBLE' has been inserted（mf.webのcheck_delimiterと同じ）
TRAPの警告: Extra `endgroup'（mf.webのmain_controlと同じく無視します）
TRAPの警告: Undefined condition will be treated as `false'（mf.webのget_booleanと同じ）
TRAPの警告: exitifの後にセミコロンが必要です。挿入して続行します（mf.webのmissing_errと同じ）
TRAPの警告: No loop is in progress（mf.webのexit_testと同じ）
TRAPの警告: Extra `endfor'（mf.webのmain_controlと同じく無視します）
TRAP: 未定義のMETAFONT変数です: ÿ (25:1)
TRAP プロファイル: TRAP Version 2, January 1990 / METAFONT 2.71828182; 入力 upstream/knuth/trap/trap.mf; 容量 mem_min=0 mem_top=3000 mem_max=3000; 診断 error_line=64 half_error_line=32 max_print_line=72 screen_width=100 screen_depth=200 gf_buf_size=8 画面をログへ
TRAP(INIMF)の警告: 数値リテラルが上限を超えたため 2147483647 へ飽和しました（655360000000000000000）
TRAP(INIMF)の警告: ++の両辺の型が合わないため、右辺を返して続行します（mf.webのbad_binaryと同じ）
TRAP(INIMF)の警告: letには=が必要です。等号を挿入して続行します（mf.webのmissing_errと同じ）
TRAP(INIMF)の警告: foreverの後に:が必要です。挿入して続行します（mf.webのmissing_errと同じ）
TRAP(INIMF)の警告: METAFONTの数値演算が上限を超えたため 2147483647 へ飽和しました（4294967296）
TRAP(INIMF)の警告: METAFONTの数値演算が上限を超えたため 2147483647 へ飽和しました（4294967296）
TRAP(INIMF)の警告: METAFONTの加算が上限を超えたため 2147483647 へ飽和しました（2147483648）
TRAP(INIMF)の警告: 内部量`$'は既知の値しか受け取れません。代入を無視します（mf.webと同じ）
TRAP(INIMF)の警告: Missing `)' has been inserted（mf.webのcheck_delimiterと同じ）
TRAP(INIMF): METAFONTのbase保存（dump）はD-08の判断待ちです (22:5)
```

試験は並列に走るため、表示の順序は固定しない。上の抜粋は各診断を個別に実行したときの出力である。`watch this` は `message` の出力で、実際は先頭に `char0` の NUL 文字が付く（端末では見えない）。診断はプロファイルに記録した位置・説明と照合し、食い違えば試験を失敗させる。

INIMF側は、点を字句解析で読み捨てる原典の規則に加え、数値の直後の識別子を暗黙の乗算として読む等式の評価と、未使用の名前を未知数として作る処理（mf.web の `find_variable`）、接尾辞の連結を入れた。これで2〜3行目の`.inimf.=.0.`と次行の`inimf;`（原典では`inimf = 0 inimf`）を評価でき、3行目の`nonstopmode`などのモード命令と`day`・`year`の内部量も通る。次の停止は4行目3桁の先頭`<<`だった。その後、mf.webの`get_next`に合わせて同じ文字クラスの連続を一つのシンボリックトークンにまとめ、tagトークンを接尾辞として連結するようにした（2026-12-11）。4行目は`<<==>>:::||``''--!!??##&&@@$$[[]]{{}}((5.5.5))`という一つの変数名になり、直後の`++`で止まった。その後、`++`の右辺が文字列のときはmf.webの`bad_binary`と同じく右辺を返して続行し（誤り回復の代わりに警告として記録）、`let`の左辺は`get_symbol`と同じく任意の記号トークンを受けるようにした。さらに`let`の等号が無いときは、mf.webの`do_let`と同じく等号を挿入したことにして読み過ぎたトークンを右辺として読む（警告として記録）。INIMFは5行目の`let=,`を通過し、`let=,`が`=`を`,`に再定義した後の`newinternal $=,`も通った（2026-12-11）。knutexは`mf.web`のeqtbと同じく、記号トークンも`let`で変わる意味を持てるようにし、宣言名は`get_symbol`と同じく記号を受け、`cycle`は経路以外なら偽を返すようにした。次は8行目の`if not cycle "":1.1 forever;`（8:61）で、mf.webは`forever`の後に`:`が無いことを診断して回復するが、knutexは代入の文末にセミコロンを要求して止まっていた（参照ログの4行目は`++`の`Not implemented`が最初の誤りである）。その後、mf.webと同じくセミコロンを文の区切りとして扱い（代入の文末で必須にしない）、`forever`の後のコロンが無ければ挿入して`endfor`までを本文とし、`exitif`が脱出するときはセミコロンを要求しないようにした。あわせて`ASCII`を原始演算として読む。INIMFは8行目を通過し、12/170（12：65）で止まった（12行目の`$:=x`）。`x`は未定義で、mf.webは`find_variable`で未知数を作って内部量への代入を無視するが、knutexの`:=`の右辺は既知の値を要求していた。その後、`newinternal`で作った内部量の名前を集合に持ち、`:=`の右辺が未知なら未知数を方程式系に残したまま警告を記録して代入を捨てるようにした（mf.webの`do_assignment`と同じ。普通の変数なら`名前=式`を方程式へ登録する）。INIMFは12行目を通過し、16/170（16：7）で止まった。16:7は16行目の`foo begintext interim ... endtext;`の先頭で、13行目の`vardef foo(text t)=t enddef;`と`delimiters begintext endtext;`の後の呼出しである。mf.webは呼出し側の区切り（`begintext`/`endtext`）でtext引数を読み、`(`の欠落を診断して回復するが、knutexはvardefのパラメータに定義時の`(` `)`を固定の区切りとして保存していた。その後、macro_callと同じく呼出し側の左区切りを読み、テキスト引数は同じ区切り対だけを数えるようにした。あわせて条件の枝を入力の流れの中で実行し（枝の中の`for`が`fi`の後の`endfor`と対になる）、宣言名にtag接尾辞を連結し（`path p~;`）、`delimiters ()`の後の括弧式で右括弧の不足をcheck_delimiterと同じく回復するようにした（2026-12-12）。INIMFは22/170（22：5）で止まる。22:5は22行目の`next\;`で、20行目の`let next=dump`により`dump`を実行する所である。base保存はD-08の判断待ちなので、`dump`を実行する位置でその旨を診断して止める。

TRIPには整数パラメタなどのレジスタ、フォント読み込み、DVI出力など、TRAPには数値・方程式、base/format、GF/TFM出力など、P2の広い範囲が必要になる。互換プロファイルはできたので、次はbase/formatの扱い（D-08）とTRAP 25/170（25：1）の文字列の扱い（D-05）を決め、停止位置を先へ進める。

## 10. 照合と差分台帳（2026-12-10）

参照実行を原典の診断設定でやり直し、TRIPのログ・DVIとTRAPのログ・GF・TFMを固定した参照出力と照合した。実行条件、比較ごとの分類、残る未分類の原因と措置、knutex側の停止位置は[差分台帳](trip-ledger.md)に保存した。

- 解消: ログの行折り返しは`error_line=64`、`half_error_line=32`、`max_print_line=72`を環境変数で与えることで消えた。比較器は小数の`glue set`、カプセル番号、容量統計を原典の許容項目として分類する。
- 残る未分類: TRIP本実行の断行例外数（2 対 1）、TRAP本実行の画面ルーチンの記録（trapman手順1のchange fileが必要）とカプセル番号による折り返し、TRAPのGFtype画像表示（コンパイル時定数）。
- knutex は TRIP 76/448（76：51）・TRAP 25/170（25：1）・INIMF 22/170（22：5、`dump` は D-08 の判断待ち）で止まり、六つの成果物をまだ出せない。TRIP の76:51は76行目の`\hbadness`（int_par 未移植）で、その前の73行目の`\patterns`は new_patterns（三分木と演算表。INITEX 以外では右括弧まで読み飛ばす）として、72行目の`\hyphenation`は new_hyph_exceptions として移植済みで、その前の61行目の`\badness`の単独出現は原典のforbidden case（any_mode(last_item)）としてreport_illegal_case（you_cantの診断と続行）を移植して通過した（60行目の`\message`の中の`\string`はconvertのstring_codeとして移植した）。55行目の`\everypar`は tex.web の assign_toks に沿ってトークン列表パラメタとして移植し、段落開始時に積むところまで入れた。54行目の`\floatingpenalty`と`\holdinginserts`は tex.web の int_par として移植した。45行目の`\splittopskip`・`\splitmaxdepth`・`\boxmaxdepth`は glue_par・dimen_par として移植し、49行目の`-\count33sp`は scan_glue が整数の内部値の後に単位を読む形に直して通過した（`\font`の`at`/`scaled`とtrip.plのTFM化で22:16、対話程度で26:3、`\lccode`で26:15、`\mathchardef`と数値定数の基数・キーワードの大文字照合で26:27、拡大率の誤り回復で27:13、scan_intの「Missing number」の回復で28:20、scan_eight_bit_intの「Bad register code」の回復で29:14、ident_val の字体識別子で30:11、ページ寸法の読み書きで30:25、filll の頭打ちで32:3、大陸式小数点で40:3を通過した）。一般的な誤り回復を製品に残すかは D-02 の判断に関わる。
- D-02（互換動作を製品に残す方針）は判断待ちのまま。現在の状態・選択肢・影響は [D-02 互換性の目標と互換動作の保持](decisions/d-02-compatibility.md) に集めた。
- TRAP 25/170（25：1）の文字列の扱い（バイト列か Unicode か）は D-05 の判断待ちである。材料は [D-05 入力・Unicode](decisions/d-05-input-unicode.md) に置く。
