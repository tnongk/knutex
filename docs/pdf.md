# dvitarからPDFへ（暫定実装）

2026-12-07時点。dvitarを読み、A4のPDFを書き出す。`--pdf-dvitar`はTFMの幅・高さ・深さを持つ灰色の枠をType3フォントの字形として配置する**仮表示**である。`--pdf-mf-dvitar`は、最小METAFONTサブセットから作った点描をType3の実字形として配置する。後者は現在、直線と3次ベジェで描いた試験字体だけに対応し、CMのMFソースはまだ評価できない。

## 使い方

```sh
cargo run --offline -- \
  --pdf-dvitar target/hello.dvitar \
  -o target/hello.pdf

cargo run --offline -- \
  --pdf-mf-dvitar target/simple.dvitar \
  -o target/simple.pdf
```

最短の確認には`examples/circle.*`を使う。O一つだけのMF・TFM・TeX入力で、1ページ・1文字の実字形PDFを作れる。

```sh
cargo run --offline -- \
  --dvitar target/circle.dvitar \
  --font-dir examples \
  --mf-dir examples \
  examples/circle.tex
cargo run --offline -- --pdf-mf-dvitar target/circle.dvitar -o target/circle.pdf
```

`-o`を省略すると、dvitarの拡張子を`.pdf`へ置き換えた経路へ書く。入力はdvitarだけであり、PDF生成時に外部のTFM・MF・PK・システムフォントを検索しない。`--pdf-mf-dvitar`の点描が不足する場合は、仮字形へ黙って置き換えずに失敗する。

## 現在のPDF構造

- 用紙はA4（595.2756×841.8898bp）。`manifest.json`の`page_size`は現状A4の既定値として扱う。
- DVIの原点はページ左上から1インチ。spをTeX pt、さらにbpへ換算し、PDFの左下原点へ反転する。
- 文字ごとにType3フォントの1文字を`Tm`で絶対配置し、`Tj`で表示する。フォントはDVIの字体番号ごとに作る。
- Type3の`FontMatrix`は`[0.001 0 0 0.001 0 0]`。`Widths`と`d0`の幅は、TFMの字幅を設計寸法で割って1000単位へ換算する。
- 仮字形の内容は`d0`の後に灰色の矩形を塗り、輪郭を描く。
- 実字形では、点描の黒画素を水平方向の連続区間にまとめ、`d0`の後に黒い矩形として塗る。
- フォントの`FontBBox`は、使用字形の最大幅・高さ・深さから作る。
- 文字番号に空きがあっても、`Widths`と`CharProcs`が連続するよう空の字形を補う。

## 依存とライセンス

PDFの直列化には[`pdf-writer`](https://crates.io/crates/pdf-writer) 0.15.0（MIT OR Apache-2.0）を使う。依存は`bitflags`、`itoa`、`memchr`、`ryu`で、いずれも寛容なライセンスである。確認内容は[既存実装の流用に関する考察](reuse-notes.md)に記録する。

dvipdfmxはGPL-2.0-or-laterのため、コードを取り込まない。PDFの構造はPDF仕様と`pdf-writer`のAPIに基づき、DVIの解釈は`tex.web`と自前の出力仕様に基づく。

## 2026-12-09 MF生成TFMからTeXへ（第1段）

`mf::メトリックを書き出す` が、METAFONTの評価結果からTFMを組み立てる。設計寸法はMFの `designsize`、検査値は `mf.web` の `fix_check_sum` に従って字幅から求める。字形の幅・高さ・深さに加え、`ligtable` の合字・カーニング、`fontdimen`、`headerbyte`、`boundarychar` を `mf.web` の TFM 出力に沿って書く。

第1段として、CMR10の `A` について次の経路を通した（`tests/mf_tfm.rs`。CMR10は重い試験）。

1. 同梱の `cmr10.mf`（`plain.mf`・`cmbase.mf`・`roman.mf`・`romanu.mf`）を評価し、TFMを生成する。
2. 生成TFMをTeXへ渡し、`\font\cm=cmr10\cm\shipout\hbox{A}\end` で `A` を字形番号65として配置する。
3. 同じMFソースをdvitarへ入れ、点描したType3実字形をPDFへ出す。
4. TFMの寸法が `cmr10.tfm` と1sp以内、DVIの文字幅がTFMと一致、MF字形の寸法がTFMと1sp以内であることを確かめる。

## 2026-12-10 MF生成TFMからTeXへ（第3段）

複数文字・複数字体の再生成と、DVIとPDFの文字位置の機械照合を通した（`tests/mf_tfm.rs`）。

- 試験字体 `simple.mf`（A,V,H,O）と `simple2.mf`（B,W,X）の全字形を `mf::メトリックを書き出す` でMFからTFMへ再生成し、1つのTeX入力で両方の字体を同じページに配置した。CMR10 でも A〜H をMFからTFMへ再生成し、各字形の幅・高さ・深さを `cmr10.tfm` と1sp以内で照合した（重い試験）。
- DVIを `版面::読み込む` で読み戻し、各文字の位置がTFMの字幅の累積と一致すること、文字列と字体の切替順が入力どおりであることを確かめた。
- PDFの内容ストリームから `Tf`・`Tm`・`Tj` を読み、各文字の絶対位置をDVIの位置と機械照合した。期待値はPDFの座標系の定義（1インチ原点、sp→TeX pt→bp、A4上端からの反転）から独立に計算し、`f32` の最短表現を読み戻して厳密に比較する。Type3字体の数がDVIの全字体の数と一致することも確認した。

合字・カーニングと `fontdimen`/`headerbyte` の出力は、CMR10 のメトリックを参照 TFM と照合する形で済み。

## 未実装・制約

- METAFONTは最小サブセットのみ。直線・3次ベジェ・多角形・円形ペン・`beginchar`/`endchar`を扱うが、Hobby曲線・方向指定・tension/curl・方程式・マクロ・`input`は未対応。CMの字形はまだ実字形にできない。
- 仮字形PDFは位置確認用であり、本文の可読な印刷物ではない。
- 文字列は1文字ずつ絶対配置する。カーニングや合字はDVIの位置に反映済みだが、PDFのテキスト抽出や検索用のToUnicodeは未実装。
- 用紙サイズはA4固定。DVIは紙面サイズを記録しないため、将来は入力設定またはマニフェストで指定する。
- 色、画像、罫線、PDFのしおり・メタデータは未対応。
- 日本語の多バイト文字番号やCIDフォントは未対応。現在のTFMは8ビット文字を前提とする。

## 次の段階

1. Hobby曲線・方向指定・tension/curlを導入し、METAFONTの曲線を原典に近づける（[最小METAFONT](mf.md)）。
2. `plain.mf`のマクロ展開と`input`解決を実装する。
3. CMの字形を点描し、`cmr10.tfm`の寸法と照合する。
4. `manifest.json`の`implementation`を更新し、仮字形と実字形を区別できるようにする。
5. ~~PDFのページ内容とDVIの文字位置を機械的に照合するテストを追加する。~~ 済み（上の第3段）。
