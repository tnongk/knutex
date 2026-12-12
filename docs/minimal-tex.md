# 極小TeXからDVIまで

2026-12-10時点の実装。最初のDVI出力に続き、TFMの合字・境界文字処理とマクロ展開の部分集合を追加した。Rust 1.100.1で検証。DVI出力の経路はRustの標準ライブラリだけで動き、Cargoの外部依存を持たない。dvitarの目録とハッシュに限り`serde_json`と`sha2`を使う。Rustのモジュール名・函数名・型名・主要な項目名は日本語を基本とする。

## 到達点

次の入力から、Computer ModernのTFMで求めた文字幅・高さ・深さ・空白幅・合字・カーニングを使い、標準DVI（id=2）を生成する。

```tex
\font\tenrm=cmr10
\tenrm
\shipout\hbox{Hello world!}
\end
```

```sh
cargo run --offline -- --font-dir upstream/cm -o target/hello.dvi examples/hello.tex
cargo run --offline -- --font-dir upstream/cm -o target/ligatures.dvi examples/ligatures.tex
cargo run --offline -- --font-dir upstream/cm -o target/macros.dvi examples/macros.tex
```

入力を省略できない。`-o`の既定値は入力の拡張子を`.dvi`へ置換したもの。`--font-dir`の既定値は入力ファイルのディレクトリ。フォントは指定ディレクトリの`名前.tfm`からのみ読み、検索ツリー・環境変数・外部コマンドを使わない。

DVIはフォント名・寸法・配置を記録し、字形そのものを埋め込まない。TFMとMF字形ソースを外部参照するため、DVI単体では再現できない。DVI・読込済みTFM・MFソース・生成条件はdvitar（tar）としてまとめられる。今回の完了条件はDVIの構造と配置データの読み戻し、およびdvitarの作成・検証であり、画面での字形表示や印刷確認は未実施。[Computer ModernのMF字形ソース](../upstream/cm/README.md)とplain.mfは取得済み。Rust版METAFONTによる字形生成と閲覧への接続は次の段階で整える。dvitarの形式と目標は[dvitarの実装記録](dvitar.md)を参照。

## 対応する範囲

- `\font\名前=フォント名`と、その制御綴によるフォント選択。`=`は省略可能。`at <dimen>`と`scaled <int>`で大きさを指定でき、TFMの寸法はその大きさで換算する（tex.web の `new_font`・`read_font_info`）。
- `\fontdimen`（字体パラメータの代入。番号は`scan_int`、字体は`\font`で定義した字体か`\nullfont`、値は`scan_normal_dimen`。足りないパラメータは最後に読み込んだ字体だけ増やせる）と`\nullfont`。字体情報は原典どおり常に大域で、グループ復元の対象にしない。`\the\fontdimen`の読み取りは未対応。
- フォント名は英数字・`-`・`_`のbasename。`at`は正で2048pt未満、`scaled`は1〜32768の倍率をtex.webの`new_font`と同じく検査する。拡張子・ディレクトリ・引用符は未対応。
- `\shipout\hbox{...}`と`\shipout\vbox{...}`。`to`/`spread`の寸法指定、入れ子の箱、単純な`{...}`グループを扱う。
- グルー（伸び・縮みとnormal/fil/fill/filllの次数）、`\kern`、罫（`\hrule`・`\vrule`）。`hpack`/`vpackage`が原典どおりに箱の寸法とグルー設定を決め、語間はfontdimen 2〜4のグルーになる。
- 縦箱の中の段落。文字が段落を始め、`\par`（空行）か縦箱の閉じる組で`line_break`する。`\hsize`・`\parindent`・`\parfillskip`・`\leftskip`・`\rightskip`・`\baselineskip`・`\parskip`・`\lineskip`・`\lineskiplimit`・`\pretolerance`・`\tolerance`・`\linepenalty`・`\hyphenpenalty`・`\exhyphenpenalty`・`\adjdemerits`・`\doublehyphendemerits`・`\finalhyphendemerits`・`\looseness`・`\clubpenalty`・`\widowpenalty`・`\interlinepenalty`・`\brokenpenalty`・`\emergencystretch`の代入とグループ復元、`\penalty`。
- 最上位の主垂直リストの改ページ。`build_page`と`fire_up`に沿って、`\vsize`・`\maxdepth`を最初の箱で固定し、`\topskip`の差し込み、深さの切詰め、badnessと罰金の費用の最小化、強制改行と`\end`の残余の排出を行う。`\vsize`・`\maxdepth`・`\topskip`の代入とグループ復元。挿入・マーク・利用者の出力ルーチンは未対応。
- 数式の基本。`$...$` の行内数式と `$$...$$` の表示数式を mlist へ読み、tex.web の `mlist_to_hlist` の部分集合で横リストへ変換する。原子・上付き・下付き・分数（`\over`・`\atop`・`\above`）・上線・下線・様式・mu グルー・mu カーン・罰金を扱い、8×8 間隔表の thin/med/thick グルーと二項演算子・関係の罰金を挿す。`\mathcode`・`\mathchar`・`\mathchardef`・`\mathord`〜`\mathinner`・`\textfont`/`\scriptfont`/`\scriptscriptfont`・`\thinmuskip`/`\medmuskip`/`\thickmuskip`・`\mathsurround`・表示数式の前後グルーと罰金を持つ。`\left`/`\right`・`\sqrt`（`\radical`）・`\mathaccent`・`\vcenter`・`\mathchoice`・`\eqno`/`\leqno`・区切り付き分数（`\overwithdelims` など）も扱い、表示数式の前後には行幅と直前の行に応じて短い跳びを選ぶ。数式フォントが足りないときの原典の診断は未対応。
- グループ内のフォント定義・選択は局所的で、終了時に復元する。
- `\def`による区切りなし引数`#1`〜`#9`と区切り付き引数（引数の前後の区切りトークン、部分一致の後退を含む）、`##`による引数印、`\let`、`\gdef`、`\global`、`\long`。マクロ・字体・原始命令を同じ定義表で扱う。詳細は[マクロ展開の実装記録](macro-expansion.md)を参照。
- `\expandafter`・`\noexpand`・`\csname`/`\endcsname`と、本文を展開して定義する`\edef`/`\xdef`（`\global\edef`を含む）。`\noexpand`は入力へ内部の抑制印を挿し、次のトークンを一度だけ展開しない。`\csname`は`\endcsname`までを展開して名前を作り、未定義名は局所に`\relax`として定義する。
- `\relax`、`\end`、ボックス内の制御空白`\ `。
- 条件分岐。`\if`・`\ifcat`・`\ifnum`・`\ifdim`・`\ifodd`・`\ifx`・`\iftrue`・`\iffalse`・`\ifcase`・`\ifvoid`・`\ifhbox`・`\ifvbox`と`\else`・`\or`・`\fi`。偽の枝はtex.webの`pass_text`と同じく展開せずに入れ子を数えて飛ばし、条件スタックは保存スタックと独立に持つ。`\ifdim`のem・exは読込済み字体の寸法を使う。
- レジスタ。`\count`・`\dimen`・`\skip`・`\muskip`・`\toks`・`\box`・`\copy`・`\setbox`・`\wd`・`\ht`・`\dp`と`\countdef`〜`\toksdef`、`\advance`・`\multiply`・`\divide`、`\the`。数・寸法・グルー・数式グルー・トークン・箱の各256個を局所復元・大域代入付きで持ち、数値・寸法・グルーの文脈で内部値として読む。箱の寸法変更と`\box`の取り出しは原典どおり復元しない。
- モード判定の条件`\ifvmode`・`\ifhmode`・`\ifmmode`・`\ifinner`と、`\ifeof`。現在のモードは主垂直リスト（vmode）、`\vbox`内（-vmode）、段落（hmode）、`\hbox`内（-hmode）、表示数式（mmode）、行内数式（-mmode）で決まり、`\ifinner`は箱や行内数式の中を真とする。`\ifeof`は読み込み流れの開閉を見るが、`\openin`・`\closein`・`\read`はまだないため流れは常に閉じている。
- 診断出力`\showthe`（`\the`と同じ内部値の表示）、`\show`（次のトークンの意味）、`\message`（引数を展開して表示）。`\showbox`・`\showlists`・`\errmessage`はまだない。
- `\noboundary`による、直前の文字列の右境界と直後の文字列の左境界の抑制。
- `\immediate`と`\openout`・`\write`・`\closeout`。流れ0〜15は出力ファイル、16はログ、17は端末。非即時の書き出しはshipoutと終了まで保留し、出力先は`書き出し先`の実装が決める。
- `\special{...}`。内容は tex.web の `scan_toks(false,true)` と同じく `\xdef`・`\mark` のように走査時に展開し、whatsit ノード（special_node）として段落・箱・主垂直リスト・数式の現在の位置へ置く。DVI には `special_out` と同じ `show_token_list` の表記の文字列を xxx1（256 バイト未満）か xxx4 で出す。`\immediate` は `\special` には効かない（原典の `do_extension` は `cur_chr<=close_node` のときだけ再帰する）。DVI を実行後に書くため、文字列化は走査時点の eqtb（退避文字・catcode）で行う。
- 文字と生成時のcategoryを区別したトークン、元入力のUTF-8バイト位置。字句処理は逐次行い、制御綴は使用時に解決する。
- 実行時のcatcode表による字句処理。`\catcode`の代入（文字番号は`` `\x ``形式を含む）と、グループ終了時の復元・大域代入の保持を行う。初期値はASCII英字、空白、`\`、`{`、`}`、`%`等。生成済みトークンは生成時の分類を保つ。空白の連続、制御語直後の空白、コメント、行末・空行を区別する。
- TFMの文字寸法、自然な語間空白、lig/kernプログラムの合字・kern命令と境界文字。DVIの移動量は整数のspで保持する。
- 明示的なshipoutごとに1ページ。ページカウンタは初期値0のままで、自動増分しない。

原実装を移植中の厳しい部分集合であり、TeX全体への互換性は主張しない。`\openin`・`\read`などの読み込み命令、`\showbox`・`\showlists`・`\errmessage`、`\number`・`\meaning`などの変換命令の残り、`^^`による文字コード短縮、段落のハイフネーション、数式の残りの機能、日本語組版は未対応であり、入力中の未対応命令や文字は診断する。

## 合字・境界文字の処理

`src/ligature.rs`は、`tex.web`の`main_lig_loop`を、左側の字形と右側の保留キューを持つカーソルとして表現する。8種類の合字命令（0・1・2・3・5・6・7・11）について、左右の保持・削除とカーソルの前進を区別する。その他の合字opcodeは、原典の`othercases`と同じ置換を行う。

生成された合字は新しい左側または右側の字形として再び処理される。例えばcmr10の`ff`→字形11、字形11と`i`→字形14という連鎖によって`ffi`を組む。最終字形のTFM寸法を箱へ加え、DVIには置換後の字形番号を出力する。合字の直後に指定されたkernも保持する。

合字ノードには、消費した元の文字と元入力のバイト位置、境界との結合情報を残す。保持された左右の文字はその合字の消費元には含めない。これは原典の`lig_ptr`に相当する元文字情報であり、完全な意味型・生成履歴グラフの実装ではない。

TFM先頭の境界文字宣言、末尾の左境界プログラム、文字プログラム先頭の再開命令を読み分ける。仮想の境界は表示文字として出力せず、右境界を消費した場合には新たな右境界を追加しない。宣言された境界コードと同じ実在文字も通常の文字として扱い、存在しない同一コードのリテラルを境界と誤認しない。

文字列の先読みはマクロを展開し、文字へ展開される制御綴や空マクロを越えて合字・カーニングを処理する。空白、グループ、フォント命令、`\relax`、箱などの展開後の非文字命令で区切る。`\noboundary`の前後では仮想境界を抑制できる。

不正な再開先・skip先、存在しない合字の置換先などはTFM読込時に拒否する。無限に書換えを続けるプログラムに対しては、文字列ごとの処理ステップ予算（入力文字数×64＋4096）を設け、超過を入力位置付きで診断する。これは試作段階の資源制限であり、長いが有限の特殊なプログラムにも制限がかかり得る。

## 原典との対応と実装判断

判断: 最初の縦切りは手作業でRustへ移す。Knuthの保存済み`tex.web`を根拠とし、他のRustエンジンのコードは取り込まない。これは開発計画D-03の最初の実験であり、大規模移植での変換支援の採否はまだ決めない。

| Rustの部分 | tex.webの対応箇所 | 今回の範囲 |
| --- | --- | --- |
| `src/scanner.rs` | Input stacks and states、`get_next` | 行の準備、字句状態とトークン生成の部分集合 |
| `src/tfm.rs` | Font metric data（§539–576）、`store_scaled`（§571–572） | TFM読込・検証、固定小数点の寸法換算、lig/kern命令・境界の検索、`at`/`scaled` の大きさ換算、fontdimen 1（slant）の純数読み |
| `src/pl.rs` | PL（プロパティリスト）からTFMへ。TFM形式はFont metric data、合字表の並びはmf.webのFinish the TFM file | PLの読み、fix_wordの換算、合字・カーン・拡張文字・境界ラベル |
| `src/ligature.rs` | `main_lig_loop`、Do ligature or kern command、`wrapup` | 左右の保持とカーソル前進、合字の再処理、消費元文字と境界情報 |
| `src/engine.rs` | `main_control`、`begin_box`、`package`、`hpack`、`vpackage`、`scan_dimen`、`scan_glue`、`scan_rule_spec`、`new_graf`、`end_graf`、`line_break`、`try_break`、`post_line_break`、`build_page`、`fire_up` | フォント状態、寸法指定つきのhbox/vbox、グルー・kern・罫、語間グルー、単位換算、局所復元、縦箱内の段落分割、主垂直リストの改ページ |
| `src/状態.rs` | `eqtb`、`eq_define`、`geq_define`、`unsave` | 定義の意味、局所復元、大域代入 |
| `src/展開.rs` | `scan_toks`、`macro_call`、`get_x_token` | 未展開の本文・引数の取得、引数代入、実行用の展開取得 |
| `src/dvi.rs` | Device-independent file format、`hlist_out`、`vlist_out`、`ship_out`、`movement`、`dvi_pop`、`dvi_font_def`、`special_out` | 文字・移動（最短形とw/x/y/zの再利用）・入れ子・縦リスト・罫・xxx（`\special`）の出力、グルー設定の適用、前書き・後書き |
| `src/版面.rs` | DVIの読み出し、`hlist_out`/`vlist_out`の位置復元 | BOP/EOP、push/pop、字体定義・選択、文字・移動・罫、TFM字幅による配置 |
| `src/pdf.rs` | PDFの書出し（`pdf-writer`）、Type3 | A4、原点換算、Type3仮字形・点描実字形、複数ページ |
| `src/mf.rs` | `mf.web`の小さな部分集合 | `beginchar`/`endchar`、式、長さ/スカラー/角度の次元、path/closedpath、point/vectorの宣言と演算、transform/transformed、経路変換・連結、input、def/let（#1〜#9、expr/text/suffix）、if/elseif/for（範囲・数値/点/経路の値リスト）、forsuffixes（空の接尾辞を含む）、vardef（トークン展開、括弧区切りのパラメータ群、suffix置換、@#自動接尾辞）、primarydef/secondarydefの数値演算子、begingroup/endgroup、forever/exitif、暗黙の乗算、数値関数、経路の括弧まとめ、plain/cmbase/cmr10定義の読み込み、直線・3次ベジェ・方向指定・tension近似・多角形、円形ペン、点描 |

TFMの`store_scaled`は、原典のバイト単位の演算順序と大きいサイズの縮小処理を保つ。浮動小数点で近似しない。DVI命令は原典の`movement`に従い、最短のright1〜4・down1〜4を選び、同じ移動はw/x/y/zで再利用する。字体番号はfnt_num_0〜63かfnt1、字体定義はfnt_def1で書く。`dvi_buf`の書込み済み範囲も模して、過去の命令を書き換えられる範囲を原典と同じに保つ。原実装とのDVIのバイト一致はTRIPで照合し、通常の試験では標準形式と配置値の一致を検証する。

ルートhboxの基準線はその高さだけ下げ、入れ子の箱はDVIのpush/popで位置を復元する。フォント選択はDVIのpush/popでは復元されないため、TeX側の局所状態と区別する。前書きの換算比、BOPの後方参照、後書きの最大寸法・スタック深度・ページ数、使用フォントの再定義、末尾パディングを出力する。

Rustコードの原典はDonald E. KnuthのTeXであり、完全なTeXという名称・互換性を主張しない。原典の著作権表示と条件は[保存済みWEB](../upstream/knuth/README.md)に保持する。自作部分には [MIT License](../LICENSE) を適用する。適用範囲は [README](../README.md#ライセンス) を参照。

## 検証

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --check
```

テストでは次を確認する。

- cmr10の既知の幅・高さ・空白幅・負のカーニングと、寸法換算の丸め。
- cmr10の`ff`・`fi`・`fl`・`ffi`・`ffl`、ダッシュ、引用符、合字に続くkernと元文字の位置情報。
- 独立に組み立てた小さなTFMで8種類の合字命令を区別し、境界処理・再開命令・`\noboundary`・循環の診断を確認する。
- TFMの全切詰め位置と不正なメトリック添字の拒否。
- DVIを独立の読み手で解析し、文字、移動量（最短形とw/x/y/zの再利用）、BOP参照、前書き／後書き、フォント定義、ページ数、最大寸法、スタック、末尾を確認。
- 入れ子でフォントを変えた後の復元、複数ページ、出力の決定性。
- マクロの遅延展開、引数・入れ子の定義、局所／大域代入、意味の複写、合字への接続、展開元の追跡。マクロ入力と直接入力のDVIの一致。
- catcodeの代入とグループ終了時の復元、大域代入の保持、生成済みトークンの分類保持、値域と文字番号の診断。
- 展開順序。入れ子の`\expandafter`、`\noexpand`の一度性と`\edef`での保存、`\edef`/`\xdef`の展開と局所・大域、`##`、`\csname`の入れ子・空名・未定義名、書き出し本文、誤りの診断（`tests/expansion.rs`）。
- 条件分岐。真偽と入れ子、飛ばし読み、整数・寸法・奇数の比較、場合分けと`\or`、`\ifx`の意味の比較、`\if`/`\ifcat`の文字と分類、`\edef`・`\csname`・`\expandafter`の文脈、閉じ忘れと余分な区切りの診断（`tests/conditionals.rs`）。
- レジスタ。六種の代入・読み取りと`\countdef`別名、グループ復元と大域代入、`\advance`のグルー次数、`\multiply`/`\divide`、`\the`の整数・寸法・グルー・トークン出力、トークン列の複写と空列、`\setbox`/`\box`/`\copy`/`\wd`/`\ht`/`\dp`、箱条件、形式への保存、範囲・単位・0除算の診断（`tests/registers.rs`）。
- `\immediate`の即時性と入力の戻し、`\openout`・`\write`・`\closeout`の流れの区別、`\write`本文の遅延展開、出力名と流れ番号の制限。
- 空のPATHかつTeX関連環境変数なしのCLI実行。コンパイル失敗時に既存出力を変更しないこと。
- dvitarのtar往復と不正な名前・切詰め・検査値・型・重複名・終端の拒否。DVI・TFM・MFソース・生成条件の同梱、資産ハッシュの照合、字形不足時の失敗と作業用の欠落明記、改竄の拒否、CLIでの作成・検証。
- 束内DVIの読み出し。カーンの前後を含む文字位置、入れ子箱のpush/pop、複数ページの後方参照、切詰め・後書き改竄・TFM不在の拒否。
- 箱・グルー・kern・罫の寸法と配置。自然寸法、指定幅への伸縮、無限次数の優先、累積値の丸め、不満度、縦箱の積み重ね、罫の走行寸法、寸法単位の換算（`tests/boxes.rs`）。
- 段落分割。手計算できる短い段落の改行位置、原典のbadness・demeritsを独立に再計算した全候補の最小値との一致、行幅・左右余白・行間グルー・罰金、パラメータのグループ復元、DVIへの往復（`tests/paragraphs.rs`）。
- 改ページ。手計算した badness の比較による区切りの選択、強制改行、トップスキップの差し込み、最大深さの切詰め、最初の箱での目標高さの固定、段落行間での分割、明示 shipout との順序、DVI への往復（`tests/pages.rs`）。
- 数式の基本。8×8 間隔表による thin/med/thick グルー、上付き・下付きの移動量、上下そろったスクリプトの縦箱、分数の寸法と罫、表示数式の中央寄せと前後グルー・罰金、`\mathcode` と `\fam` の族選択、DVI への往復、誤りの診断（`tests/math.rs`）。
- dvitarからのA4 PDF。Type3仮字形、文字位置、複数ページ、空ページ。
- 最小METAFONTサブセットの解析と点描。長さ/スカラー/角度の次元検査、path/closedpathと`fill`の閉路検査、`scaled`・`shifted`・`rotated`・`transformed`・`&`、point/vectorの宣言・加減算・スカラー倍、transform型、dvitar内のinput解決、def/let（#1〜#9、expr/text/suffix）のトークン展開、if/elseif/else、数値範囲・数値/点/経路の値リストのfor、forsuffixes（空の接尾辞を含む）、vardef（トークン展開、括弧区切りのパラメータ群、suffix置換）、primarydef/secondarydefの数値演算子、直線・3次ベジェ・方向指定・tension近似・多角形、ペン幅、範囲、CMソースがまだ未対応であることの診断。
- 未定義命令、数式の未対応機能、日本語、括弧不足、終了命令不足、深すぎるグループの診断。

TRIPは互換プロファイルで最初の不一致（76/448（76：51））まで実行した。knutexのDVIと参照DVIの比較は、knutexが成果物を出せるようになるまで未実施であり、上記の局所検証と区別する（[TRIP/TRAPを互換性の目標にする](trip.md)・[差分台帳](trip-ledger.md)）。

## 次に進める順序

1. catcodeの代入・復元は移植済み。catcode状態の識別と記録は意味型追跡（P4）で進める。
2. 区切り付き引数の基本、展開順序の基本（`\expandafter`・`\noexpand`・`\csname`・`\edef`/`\xdef`）、条件分岐の基本（`\if` 系と `\else`・`\or`・`\fi`）、レジスタの基本（六種のレジスタと`\the`）、モード判定と`\ifeof`、`\showthe`・`\show`・`\message`は移植済み。続いて`\openin`/`\read`と`\showbox`などの残りの表示・変換命令へ広げる。
3. 箱・グルー・kern・罫の基本は移植済み（第1段）。段落分割の基本（縦箱内の改行）も移植済み（第2段）。改ページの基本（主垂直リスト）も移植済み（第3段）、数式の基本（mlist の組立てと配置）も移植済み（第4段）。箱の移動（`\raise`・`\lower`・`\moveleft`・`\moveright`）も移植済み。残りはハイフネーション、数式の残りの機能、罫のPDF描画など。
4. METAFONT側のHobby曲線・tension/curlの完全な求解・マクロ展開を実装し、CMの字形を点描してType3実字形へつなぐ。scaled数値・直線・3次ベジェ・方向指定・tension近似の最小サブセットと点描・実字形PDFは実装済みである。

段落のハイフネーション、ページ挿入と出力ルーチン、日本語組版、レジスタ拡張、意味型の履歴モデルは後続の課題。今回、METAFONT側のRust移植はまだ始めていない。
