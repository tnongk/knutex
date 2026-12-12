# dvitar v1: DVIと依存をまとめたtar

2026-12-07時点の実装。DVIはTFMの寸法を参照し、TFMに対応する字形はMFソースから生成する。そのためDVI単体では再現できず、書体の検索先に依存する。dvitarは、DVI・読込済みTFM・MF字形ソース・生成条件を一つのtarに収め、外部の字体検索なしで後段の変換器へ渡せるようにする。

当面の到達目標は、**dvitarだけを入力に、外部の字体検索なしでPDFを生成すること**である。既成のPK字形を必須にせず、独自変換器がTFMとMFを解釈して点描字形を作る経路を目指す。現時点では束の作成・検証、束内DVIから文字・位置を読み出すところまで、仮字形によるA4 PDF、最小METAFONTサブセットからの点描と実字形PDFを実装している。CMのMFソース全体の解釈は未実装である。

## 使い方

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

`--mf-dir`は複数指定でき、各ディレクトリ直下の`.mf`をすべて`fonts/mf/`へ同梱する。MFの`input`は実行時に動的に決まり得るため、静的解析で依存を推測せず、指定された資産群をそのまま保存する。同名で内容の異なる資産があれば失敗する。解像度の既定値は600dpiで、`--dpi`で変更する。

字形ソースが不足する場合、通常の作成は失敗する。欠落を認識した作業用の束だけを作る場合は`--allow-missing-mf`を付ける。

```sh
cargo run --offline -- \
  --dvitar target/working.dvitar.gz \
  --font-dir upstream/cm \
  --allow-missing-mf \
  examples/hello.tex
```

`--verify-dvitar`は、tarの構造、全資産のSHA-256と長さ、目録との件数一致、DVI識別子、TFMの再読込と寸法・検査値、欠落一覧の整合を確認する。さらにDVIを実際に読み、目録のTFMで文字位置を復元できることまで確かめる。完全な束なら`完全`、欠落を明記した束なら`作業用`と表示する。作業用の束は構造としては読めるが、字形生成には不足資産の補充が必要である。

`--inspect-dvitar`は、復元したページ・文字・位置を表示する。位置はDVIの座標（sp、原点はページ左上、yは下向き）で、文字の直前の横位置と縦位置を示す。

`--pdf-dvitar`はTFMの寸法を持つ灰色の仮字形をType3で並べる。`--pdf-mf-dvitar`は目録の`base`を評価した後で`job`を実行し（ジョブが`mf_entry`を入力する）、最小METAFONTサブセットで、点描を黒いType3字形として配置する。MFの`input`は同じ束の`fonts/mf/`から解決する。点描が不足する場合は失敗する。対応するMF構文と制限は[最小METAFONT](mf.md)を参照。

```text
target/hello.dvitar.gz: 1ページ、1字体、換算比 25400000/473628672、倍率 1000
ページ 0: 文字 11、前ページ -1
  0: cmr10 'H' x=0 y=455111 幅=491521 高さ=447828 深さ=0
  ...
```

## 収録内容

| 名前 | 内容 |
| --- | --- |
| `manifest.json` | 形式版、入口、資産目録、字体目録、生成条件、完成状態 |
| `document.dvi` | 極小TeXが出力したDVI（id=2） |
| `source.tex` | 組版入力 |
| `fonts/tfm/<sha256>.tfm` | DVIが参照するTFMのバイト列。内容のハッシュを名前に使う |
| `fonts/mf/<name>.mf` | 同梱したMF字形ソースと標準マクロ |
| `fonts/jobs/<dvi_id>.mf` | 解像度・mode・入口を記録した生成用ジョブ |

`manifest.json`の例（抜粋）:

```json
{
  "format": "knutex-dvitar",
  "version": 1,
  "entrypoint": "document.dvi",
  "assets": {
    "document.dvi": {"sha256": "…", "bytes": 192, "kind": "dvi"},
    "fonts/mf/cmr10.mf": {"sha256": "…", "bytes": 3821, "kind": "metafont-source"}
  },
  "fonts": [{
    "dvi_id": 0,
    "name": "cmr10",
    "checksum": 1274110073,
    "design_size_sp": 655360,
    "size_sp": 655360,
    "tfm": "fonts/tfm/….tfm",
    "mf_entry": "fonts/mf/cmr10.mf",
    "base": "fonts/mf/plain.mf",
    "job": "fonts/jobs/0.mf",
    "available": true,
    "missing": []
  }],
  "completeness": {"complete": true, "missing": []},
  "render": {
    "glyph_source": "metafont",
    "dpi": 600,
    "magnification": 1000,
    "page_size": "A4",
    "origin": "one-inch",
    "lookup": "archive-only"
  },
  "implementation": {"mf_interpreter": false, "pdf_writer": false}
}
```

`lookup: archive-only`は、後段が束の外から字体を検索しない意図を表す。`implementation`は現時点の変換器の能力を示し、MF解釈とPDF出力を実装した時点で更新する。`page_size`は現時点の既定値A4であり、DVIは紙面サイズを記録しない。変換器が入力や設定で指定するまでの暫定値である。

## tarの制約

v1は通常ファイルだけのPOSIX ustar部分集合を使う。

- 圧縮しない。必要なら外側で圧縮するが、その場合はdvitarではなくなるため版と手順を分ける。
- ファイル名はUTF-8で100バイト以内。絶対パス、`..`、`.`、空の要素、バックスラッシュ、NULを拒む。
- シンボリックリンク、ディレクトリ、拡張ヘッダ、PAXは扱わない。
- 日時・所有者・モードを固定し、同じ入力から同じバイト列を作る。
- 読み込み時に512バイト境界、検査値、型、重複名、終端を確認する。展開せずメモリ上で読む。

## DVIの読み出し

`src/版面.rs`は、極小TeXが出力するDVI id=2の部分集合を読む。

- 前書きの換算比・倍率、BOP/EOP、ページ後方参照、後書きのページ数・最大スタック・末尾パディングを検証する。
- `push`/`pop`で横・縦位置を保存・復元する。フォント選択はDVIの仕様どおりスタックに含めない。
- `set_char`と`set1`〜`set4`、`right1`〜`right4`、`down1`〜`down4`、`fnt`/`fnt_num`、`fnt_def`を扱う。
- `set_char`の後、現在の字体のTFM字幅だけ横位置を進める。文字の配置は「直前の横位置・縦位置」とTFMの幅・高さ・深さで表す。
- 目録のTFMとDVIの検査値・設計寸法を照合する。DVIの字体倍率（使用寸法と設計寸法が異なる場合）は未対応として拒否する。
- `w`/`x`/`y`/`z`移動、`set_rule`、`put_char`、`xxx`特殊命令は未対応として診断する。極小TeXの出力には現れない。
- 切詰め、未定義字体の選択、スタックの不一致、後書きの改竄を拒否する。

## 配布時の扱い

v1はMFソースを同梱するが、配布条件の文書を自動収録しない。Computer ModernのMFソースはKnuth Licenseの条件に従うため、dvitarを配布する場合は[保存済みの取得記録](../upstream/cm/README.md)や[Knuth配布物の記録](../upstream/knuth/README.md)を別途添付する。ライセンス文書を束へ含める形式と範囲はD-01で決める。

## 検証

- ユニットテスト: 通常ファイルの往復、危険な名前、切詰め、検査値、終端、ディレクトリ型、未知のmagic、重複名。
- 統合テスト: TFM・MF・生成条件の同梱、DVIとTFMの一致、欠落時の失敗と作業用の明示、資産改竄の拒否、CLIでの作成・検証。
- DVI読み出し: カーンの前後を含む文字位置、入れ子箱のpush/pop、複数ページの後方参照、切詰め・後書き改竄・TFM不在の拒否。
- `--verify-dvitar`による自己検証は、作成直後にも実行する。
- PDF出力: A4のType3仮字形、複数ページ、空ページ、DVIの文字位置との対応。詳細は[PDF出力](pdf.md)を参照。
- MF点描: 最小サブセットの解析、直線・多角形の点描、dvitarからDVI使用文字だけを点描、Type3実字形PDF、CMソースがまだ未対応であることの診断。詳細は[最小METAFONT](mf.md)を参照。
- CMR10の小文字: `cmr10.mf` の末尾を `generate romanl` に替えた束から a〜f を点描し、実字形PDFへ出す（`tests/pdf_mf.rs`）。romanu の Y が未確定の y0 で止まるため、小文字は romanl を直接評価する。
- CMR10の数字と記号: 同じく `generate romand`、`generate punct`、`generate comlig` に替えた束から 0〜9 と `! ' ( )`・`- |` を点描し、実字形PDFへ出す（`tests/pdf_mf.rs`）。

## 次の段階

1. 最小METAFONTサブセットをHobby曲線・tension/curlの完全な求解・`plain.mf`のマクロ展開へ広げる。
2. CMの`cmr10.mf`を評価し、`cmr10.tfm`の寸法と照合する。
3. `implementation`の能力表示を更新し、参照結果（文字、位置、画像）の検証を追加する。
4. 必要になった時点で、DVIの字体倍率、8ビットを超える文字番号、rule・特殊命令の扱いを拡張する。

### 同梱のCMR10から「A」を生成する

```sh
cargo run --offline -- --dvitar target/cmr10-A.dvitar.gz \
  --font-dir upstream/cm --mf-dir upstream/cm/mf --mf-dir upstream/knuth/lib \
  examples/cmr10-A.tex
cargo run --offline -- --pdf-mf-dvitar target/cmr10-A.dvitar.gz -o target/cmr10-A.pdf
```

実字形PDFの変換では、版面が使う文字の字形が揃った時点で、その字体のMFプログラムの実行を終了する。結果は字体全体の評価や互換性の検証には使えない。

「A」と「B」を同じPDFに出すには、上記手順の入力を `examples/cmr10-AB.tex` にし、束とPDFの出力名を `cmr10-AB` に替える。

`examples/cmr10-ABCD.tex` を使うと「A」から「D」までを一つの実字形PDFに出力できる。
