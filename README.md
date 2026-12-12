# knutex

KnuthのTeXとMETAFONTを出発点に、日本語などの多言語組版に対応する現代版をつくる企画。

## ライセンス

knutex の自作部分には [MIT License](LICENSE)（Copyright © 2026 津茶利休）を適用する。
`upstream/`、外部依存、他のファイルに転載・移植した第三者の著作物は対象外とし、それぞれの著作権表示と配布条件を維持する。

| 対象 | 配布・改変時の注意 |
| --- | --- |
| [TeX・METAFONT 原典](upstream/knuth/README.md) | `tex.web`・`mf.web`・`plain.mf` は無改変で複製・再配布できる。改変版は別名にし、`plain.mf` は `base_version` も変更する。 |
| [TRIP・TRAP 資料](upstream/knuth/README.md#配布条件) | [CTAN の knuth-dist](https://ctan.org/pkg/knuth-dist) が掲げる [Knuth License](https://ctan.org/license/knuth) と [Public Domain](https://ctan.org/license/pd) は、どちらも無改変での再配布が可能。個別の区分は未特定のため、原典のまま同梱する。 |
| [Computer Modern](upstream/cm/README.md) | MF 字形ソースと TFM は [Knuth License](https://ctan.org/license/knuth?lang=en) に従う。無改変で複製・再配布でき、改変版には別名を付ける。 |

## 基本原則

### KnuthのPascal WEBをRustへ移植する

開発は、KnuthがPascal WEBで記述したTeXおよびMETAFONTをRustへ移植することから始める。元の実装を理解し、その設計と組版の考え方を引き継いだうえで、現代の要求に合わせて処理器を発展させる。

### TeXとMETAFONTを現代化する

METAFONTを企画の中核に含める。TeXとMETAFONTの文字数制限やカウンタ制限など、従来の実装に由来する制約を解消する。具体的な文字表現、数値表現、上限は、移植と設計の過程で定める。

### 日本語を含む多言語を組版する

欧文だけでなく、日本語（縦組み含む）なども組める処理器を目指す。多言語への対応はエンジンの設計対象として扱う。

### Rustの識別子は日本語を基本とする

Rustの函数名・型名・モジュール名・変数名などは日本語を基本に記述する。原典との対応はコメントや設計記録に残し、TeXの原始命令名・外部ファイル形式・標準ライブラリのAPI名はそれぞれの仕様に従う。

### TeX Liveは使わない

TeX Liveを開発・実行の基盤や必須依存としない。Knuthの原実装を出発点とし、この企画自身の処理器を構築する。

ただし、本物のMETAFONTとの出力を比べるための道具は`shell.nix`に閉じ込める。`nix-shell`で`mf`・`gftopk`・`pk2bm`・`pdftoppm`・`magick`・`python3`（numpy/scipy/pillow）を用意し、比較は開発時の検証だけに使い、実装の依存や同梱物には含めない。

### 機能拡張はエンジンの変更で行う

Luaの介入や、LaTeXのようにTeX言語上へ機能を積み重ねる方式を拡張の中心にしない。新しい機能が必要になった場合は、Rustで実装する処理器そのものを変更して対応する。

### TTF・OTF対応は当面扱わない

TrueType（TTF）やOpenType（OTF）への対応は、初期段階の対象に含めない。まずTeXとMETAFONTの移植および基本設計に集中する。

### GPLを避ける。

GPLのコードは採用しない。流用候補とその依存関係の利用条件を確認し、GPLへの依存を持ち込まない。

RusTeXは参照しない。RusTeXは今後の調査・閲覧・参照・流用対象から外す。設計参考としての利用も行わない。過去の調査は除外に至った経緯としてのみ記録する。

### TeX言語とMETAFONT言語を意味型で追跡する

TeX言語の処理を、catcodeの変更単位などを捉えながら、意味型で追跡できるようにする。文字の見た目や固定的な構文だけで意味を決めず、catcodeの状態と変化を踏まえて扱う。

「意味型」の具体的なモデルと、追跡の単位・表現方法は、今後の設計課題とする。

METAFONT言語はkatametafunを参照。


## 設計資料

[開発計画・設計判断項目](PLAN.md)に移植の段階と設計判断を、[実装チェックリスト](docs/implementation-checklist.md)に直近の着手項目と各段階の残件をまとめる。

互換性の中心目標として、TeX側のTRIPとMETAFONT側のTRAPを置く。現行エンジンに原典入力を渡し、最初の停止位置を記録した。2026-12-12時点ではTRIP 76/448（76：51）、TRAP 25/170（25：1）、TRAPのINIMF 22/170（22：5）で止まる（trip.texは全448行、trap.mfは全170行）。専用プロファイルは実装済みで、参照出力と比べる互換性検証は今後行う。[TRIP/TRAPを互換性の目標にする](docs/trip.md)に実行条件と比較規則を記す。

[KnuthのWEB原典](upstream/knuth/README.md)に、取得したTeX・METAFONTのソースと取得情報を保存する。

[Computer ModernのMF字形ソース](upstream/cm/README.md)も取得済み。METAFONT側の移植・字形生成の基準にする。本物のMETAFONTのビットマップとの差は[Computer Modern字形の実器比較](docs/cm-comparison.md)に記録する。

[既存実装の流用に関する考察](docs/reuse-notes.md)に、流用候補と採否の判断基準をまとめる。

## 最初のDVI出力

Rustの標準ライブラリだけで動く極小のTeX部分集合を実装している。

```sh
cargo run --offline -- --font-dir upstream/cm -o target/hello.dvi examples/hello.tex
```

`\font`と`\shipout\hbox{...}`から、TFMの寸法・合字・境界文字・カーニングを使ってDVIを生成する。合字の例は[examples/ligatures.tex](examples/ligatures.tex)。対応範囲、原典との対応、未実装部分、検証方法は[極小TeXの実装記録](docs/minimal-tex.md)を参照。

`\def`の区切りなし・区切り付き引数、`\let`、局所／大域代入にも対応している。[マクロ展開の実装記録](docs/macro-expansion.md)と[examples/macros.tex](examples/macros.tex)を参照。

```sh
cargo run --offline -- --font-dir upstream/cm -o target/macros.dvi examples/macros.tex
```

## 日本語の命令名

TeXの制御綴とMETAFONTの識別子には、日本語を含むUnicodeの名前を使える。日本語名のマクロを自分で定義でき、一部の組み込み命令には日本語の別名もある。

```tex
\字体\本文=cmr10
\定義\挨拶#1{Hello, #1!}
\本文\出力\横箱{\挨拶{world}}\終了
```

```metafont
変数定義 幅を倍にする(expr 長さ) = 2*長さ 定義終わり;
字形開始("A", 6pt, 5pt, 0pt);
ペン選択 pencircle scaled .5pt;
描く (0,0)--(幅を倍にする(2pt),0);
字形終了;
```

TeXの別名は `\字体`、`\空字体`、`\字体寸法`、`\出力`、`\横箱`、`\縦箱`、`\横跳び`、`\縦跳び`、`\カーン`、`\横罫`、`\縦罫`、`\終了`、`\形式出力`、`\定義`、`\大域定義`、`\別名`。METAFONTでは例にある命令に加え、`定義`（`def`）、`数値`（`numeric`）、`塗る`（`fill`）を使える。名前はUnicode正規化を行わず、入力された文字列で照合する。本文の組版と字形番号は現行の8ビット字体の範囲に従う。

## dvitar（DVIと依存の束）

DVIはTFMの寸法を参照し、字形はMFソースから生成する。そのためDVI単体では再現できず、書体の検索先に依存する。DVI・読込済みTFM・MF字形ソース・生成条件を一つのtar（dvitar）にまとめ、外部の字体検索なしで後段へ渡せるようにしている。

出力名を `.dvitar.gz` にするとgzipで圧縮する。`.dvitar` は非圧縮tarで保存する。検証・表示・PDF変換はファイルの内容から両形式を判別する。

```sh
cargo run --offline -- \
  --dvitar target/hello.dvitar.gz \
  --font-dir upstream/cm \
  --mf-dir upstream/cm/mf \
  --mf-dir upstream/knuth/lib \
  examples/hello.tex

cargo run --offline -- --verify-dvitar target/hello.dvitar.gz
cargo run --offline -- --inspect-dvitar target/hello.dvitar.gz
cargo run --offline -- --pdf-dvitar target/hello.dvitar.gz -o target/hello.pdf
cargo run --offline -- --pdf-mf-dvitar target/simple.dvitar.gz -o target/simple.pdf
```

`--pdf-dvitar`はdvitarだけからA4のPDFを書き出す。現段階の字形はTFMの寸法を持つType3の仮表示で、METAFONTの点描字形に置き換える前の位置確認用である。`--pdf-mf-dvitar`は最小METAFONTサブセットで作った点描をType3の実字形として使う。現在は直線・3次ベジェ・Hobby曲線と明示制御点、経路の反転・部分切り出し・変換を使う試験字体に対応し、CMのMFソース全体はまだ評価できない。PDFの構成とライセンスは[PDF出力の記録](docs/pdf.md)、MFの対応範囲は[最小METAFONT](docs/mf.md)を参照。

### 最短の1文字PDF

`examples/circle.mf`はO一つだけの最小字形である。専用のTFMとTeX入力を使い、dvitarからPDFまでを最短で通せる。

```sh
cargo run --offline -- \
  --dvitar target/circle.dvitar.gz \
  --font-dir examples \
  --mf-dir examples \
  examples/circle.tex

cargo run --offline -- \
  --pdf-mf-dvitar target/circle.dvitar.gz \
  -o target/circle.pdf
```

`target/circle.pdf`は1ページ・1文字で、Oの点描字形が表示される。

`--verify-dvitar`はDVIを実際に読み、目録のTFMで文字位置を復元できることまで確認する。`--inspect-dvitar`はページ・文字・位置を表示する。字形ソースが不足する通常の作成は失敗し、`--allow-missing-mf`を付けたときだけ、欠落を明記した作業用の束を作る。形式、目録、検証範囲、dvitarからPDFまでの当面の目標は[dvitarの実装記録](docs/dvitar.md)を参照。

[経路操作の試験字形](examples/path-operations.mf)では、曲線の切り出し、反転、軸変形、傾斜、直接評価の逆変換、端点取得を組み合わせている。この字形もdvitarから実字形PDFまでの統合テストで検証する。

[方程式の試験字形](examples/equations.mf)では、スカラーの連立一次方程式を局所マクロで解き、点と経路を戻り値として描画する。dvitarの点描は、束内の基礎マクロと生成ジョブを順に評価する。

[装置単位の試験字形](examples/device-units.mf)では、生成ジョブのモード・解像度を使い、設計寸法を画素座標へ換算して描く。解像度を変えても物理寸法を保つ経路を検証している。


## 最初の取り組み

KnuthのPascal WEBによるTeXとMETAFONTを読み解き、Rustへの移植に着手する。本書を実装や設計の判断基準とし、未確定の詳細は原則と区別して順次文書化する。
