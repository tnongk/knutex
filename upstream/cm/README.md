# Computer Modernの字形ソースと検証用メトリック

取得日: 2026-12-07（日本時間）

- ファイル: `cmr10.tfm`（1,296バイト、無改変）
- 取得元: [CTAN fonts/cm/tfm/cmr10.tfm](https://tug.ctan.org/fonts/cm/tfm/cmr10.tfm)
- 書体: Donald E. KnuthのComputer Modern Roman、設計サイズ10pt
- 利用条件の確認元: [CTAN CM](https://ctan.org/pkg/cm)、[Knuth Licenseの説明](https://ctan.org/license/knuth)

## MF字形ソース

2026-12-07に、Computer ModernのMFソース一式を追加取得した。

- 保存先: [mf/](mf/)。`.mf` 115本と配布物の原文[README](mf/README)を無改変で保存。
- 取得元: [CTAN fonts/cm/mf.zip](https://tug.ctan.org/fonts/cm/mf.zip)
- 配布版: 2021-02-05（[CTAN cm-mf](https://ctan.org/pkg/cm-mf)の表記）
- 取得アーカイブ: 249,739バイト
- アーカイブのSHA-256: `b22c69034d9f3f7a9bf22673544bdeaace5656973cf7fb1a395a857148943076`

CTANはCMとcm-mfをKnuth Licenseとして配布している。無改変の複製・再配布を認め、改変物には改名を求める条件である。全115本のMFファイルの冒頭にも、原典を改変する場合には改名する旨の表示がある。GPLのコード・資産はこの取得に含めていない。原典は別ディレクトリへ無改変で保持し、独自の書体へ変更する際は名前を変える。

入口となるファイル:

| ファイル | 内容 |
| --- | --- |
| [cmr10.mf](mf/cmr10.mf) | Roman 10ptの寸法・太さ等を指定し、romanを生成する |
| [cmbase.mf](mf/cmbase.mf) | Computer Modern共通の作図マクロ |
| [roman.mf](mf/roman.mf) | 欧文Romanの字形部品と合字・カーニング表を読み込むドライバ |
| [romanu.mf](mf/romanu.mf) | 大文字。`H`の作図定義もここにある |
| [romanl.mf](mf/romanl.mf) | 小文字 |
| [romlig.mf](mf/romlig.mf) | f系の合字 |

基礎となるMF標準マクロ[plain.mf](../knuth/lib/plain.mf)も、Knuthの配布物から別途取得している。

TeX Liveからの取得ではない。TFMは字形の寸法等を含み、MFソースは字形の作図方法を記述する。Rust版METAFONTによるTFM・ビットマップの生成と、既存の`cmr10.tfm`との照合はまだ行っていない。

## 保存内容の検証

MFソース・原文README・TFMのSHA-256を[SHA256SUMS](SHA256SUMS)に記録する。Gitのテキスト変換を無効にし、空白・改行・文字コードを取得時のまま保持する。

ルートから保存内容を確認する:

```sh
(cd upstream/cm && shasum -a 256 -c SHA256SUMS)
```

SHA-256は取得時のバイト列を固定するための記録であり、配布元の署名検証ではない。
