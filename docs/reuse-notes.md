# 既存実装の流用に関する考察

記録日: 2026-12-07

状態: retex等の流用候補は未導入。2026-12-07にPDF直列化の`pdf-writer` 0.15.0を導入し、ビルド・テストを実施した。dvipdfmxはGPLのためコードを導入していない。

## 1. 判断の前提

knutexの出発点と正しさの基準は、保存済みのKnuthのPascal WEBとする。既存Rust実装を流用しても、原典との対応と動作を説明できることを条件とする。

日本語対応や制限解消は、knutex自身の明示的なエンジン拡張として設計する。既存のLuaLaTeXやLaTeXパッケージを動かすための仕様を、流用に伴って暗黙に持ち込まない。

ユーザーが指定した確定方針:

- GPLのコードは採用しない。候補のコードだけでなく、取り込む依存関係の利用条件も確認する。
- RusTeXは今後の調査・閲覧・参照・流用対象から外す。設計参考としても使わない。

自作部分には [MIT License](../LICENSE) を適用する。原典・外部依存・第三者由来の部分には[それぞれの条件](../README.md#ライセンス)が適用される。

## 2. retexの位置づけ

調査対象コミット: `fd5aeabd4b0d2380754c271fa12ae43246a6387d`（Release 2.9.3）。以下の評価はこの版についてのもの。

retexはLuaLaTeX互換を目標とするRust実装であり、knutexと製品全体の方向は異なる。TeX Live未インストール時にTeX Liveのパッケージを取得する構成もあるため、その実行環境をそのまま採用しない。[対象版のREADME](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/README.md)

一方で、Knuthの原典の節番号との対応を示す小さな部品があり、原典をRustへ移す際の候補になる。エンジン全体の採用と、局所的な関数の流用を区別する。

| 部分 | 評価 | 採用前に必要な確認 |
| --- | --- | --- |
| `retex-arith`の純粋TeX部分 | 最優先の流用候補。`half`、`round_decimals`、`print_scaled`、`mult_and_add`、`badness`など | 原典の対応節、丸め、値域、異常時の戻り値とエラー状態を照合する。e-TeX等の追加処理は分ける |
| `retex-font/src/tfm.rs` | 原実装との互換検証用に有望 | 読込・寸法換算を照合し、エラー型等を分離する。TFMの文字枠を拡張メトリックの制約にしない |
| `retex-engine/src/eqtb.rs`の文字コード表 | Unicode向けの疎な表・ページ共有・書込時コピーの設計参考 | LuaTeXの複数catcode表仕様と、knutexで必要な状態識別・復元を区別する |
| `retex-arith/src/random.rs` | METAFONT由来の一部演算・乱数処理の候補 | 数値結果だけでなく、飽和・異常時の診断や`arith_error`相当の伝達も照合する |

根拠: [固定小数点演算](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-arith/src/lib.rs)、[TFM読込](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-font/src/tfm.rs)、[文字コード表](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-engine/src/eqtb.rs)、[MF由来の演算・乱数](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-arith/src/random.rs)。

## 3. retexから持ち込まないもの

- Lua介入、LuaLaTeX互換のための仕様、TeX Liveの資産取得・実行環境。
- 当面対象外のTTF・OTF対応と、そのためだけに必要な依存関係。
- LaTeX等の特定マクロ定義を認識してネイティブ実装へ置き換える仕組み。knutexの新機能は、自分たちの処理器の仕様として設計する。
- e-TeX・LuaTeX等の変更を含む改行処理の一括採用。Knuthの改行規則を移植した後で、拡張の必要性を個別に判断する。

根拠: [エンジンの対象範囲](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-engine/README.md)、[マクロのネイティブ置換](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-engine/src/native.rs)、[改行処理](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-engine/src/linebreak.rs)。

`retex-mp`はMetaPostの実装であり、METAFONT移植の代わりにはしない。METAFONT側の評価・描画・字形出力は、`mf.web`との対応で進める。[MetaPost部分の説明](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/crates/retex-mp/README.md)

## 4. 意味型追跡はknutexで設計する

文字のcategory、使用時の制御綴の意味、定義の版、展開による生成元、実行時のモードを分けて扱う。既存のトークン型や入力位置情報があるだけで、意味型追跡が完成すると考えない。

catcode変更は追跡の境界の一つとする。保持済み文字トークンの分類と、使用時に解決される制御綴の定義を区別し、局所変更・大域変更・グループ復元を記録する。展開を省略する高速化を入れる場合も、追跡に必要な観測情報を失わないことを条件とする。

このモデルの根拠はKnuthの原典と[開発計画](../PLAN.md)に置き、除外したプロジェクトを参照して設計を進めない。

## 5. RusTeXを除外した経緯

過去の調査では、型や状態管理の参考価値を認めた一方、組版の近似処理や展開履歴を保持しない最適化など、knutexの目的との違いを確認した。また、対象crateにGPL-3.0-or-laterの宣言があった。

その後、ユーザーがGPLを避け、RusTeXを今後見ないことを指定した。これにより以前の「設計参考・局所流用の候補」という評価は取り下げる。今後の実装・調査の候補として残さない。この節は経緯の記録であり、再調査を予定するものではない。

## 6. 採用の手順

1. 対象を小さな関数・モジュールへ絞り、コミットとファイルを固定する。
2. 対象ファイルと依存関係の利用条件を確認する。retexの対象版ではワークスペースにCC0-1.0が宣言されているが、同梱資産や外部依存まで一律に同じとみなさない。[宣言](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/Cargo.toml)、[LICENSE](https://gitlab.com/severin-lemaignan/retex/-/blob/fd5aeabd4b0d2380754c271fa12ae43246a6387d/LICENSE)
3. Knuth WEBの対応節、期待する入力・結果・エラー状態を記録する。
4. TeX Live・Lua・不要なフォント処理から分離し、knutexの基盤へ適合させる。
5. 原典との比較と意味追跡への影響を検証してから採用する。既存実装の自己申告やそのテスト通過だけで原典互換と判定しない。

当面は固定小数点演算を最初の比較候補とし、全面的な依存導入は行わない。

## 7. PDF出力の参考候補（2026-12-07追加）

PDF化の実装前に、候補の版と利用条件を確認した。確認はcrates.ioのメタデータ、各リポジトリの`Cargo.toml`・ライセンス本文、CTANの配布条件による。法的判断ではなく、依存導入時の記録である。

| 候補 | 版 | 条件 | 判断 |
| --- | --- | --- | --- |
| `pdf-writer`（Typst） | 0.15.0 | MIT OR Apache-2.0 | 最初のPDF出力に採用。依存は`bitflags`、`itoa`、`memchr`、`ryu`のみ。crateは`unsafe`を禁止 |
| `lopdf` | 0.48.0 | MIT（同梱Montserratフォントは例外） | PDFの読書き・編集が必要になった場合の候補。依存が多く、初回の書出しには使わない |
| `printpdf` | 0.13.1 | MIT AND BSD-3-Clause | 高水準だが依存が大きい。初回は採用しない |
| `typst-pdf` / Typst本体 | 0.15系 | Apache-2.0 | 参照実装としての価値はあるが、エンジン全体を取り込まない |
| dvipdfmx | TeX Live版 | GPL-2.0-or-later | コード・派生作品として取り込まない。仕様確認は公開のDVI・PDF仕様で行う |

`pdf-writer`の依存条件:

- `bitflags` 2.13.2: MIT OR Apache-2.0
- `itoa` 1.0.19: MIT OR Apache-2.0
- `memchr` 2.8.3: Unlicense OR MIT
- `ryu` 1.0.23: Apache-2.0 OR BSL-1.0

根拠: [pdf-writerのCargo.toml](https://github.com/typst/pdf-writer/blob/main/Cargo.toml)、[METADATA](https://crates.io/api/v1/crates/pdf-writer)、[LICENSE-MIT](https://github.com/typst/pdf-writer/blob/main/LICENSE-MIT)。dvipdfmxは[CTANの配布条件](https://ctan.org/tex-archive/systems/doc/dvipdfmx?lang=en)とTeX Liveの告知にGPL-2.0-or-laterと記載がある。

dvipdfmxは日本語DVIの処理やType3・CIDフォントの扱いを学ぶ材料になり得るが、GPLのコードを読んで独自実装へ移す範囲は法的リスクを別途評価する。現時点では、DVIは`tex.web`の仕様と自前の出力、PDFはPDF仕様と`pdf-writer`のAPIに基づいて実装する。

## 8. 意味型付きMetaPost（katametafun）の参照（2026-12-07追加）

型付きMetaFunの実装`katametafun`を確認した。MIT License（Copyright 2026 津茶利休）。LuaMetaTeX上のMetaFunへLua前処理で型付き層を載せ、型検査後に通常のMetaFunへ戻してMPLIBで描画する。経路計算・方程式・描画そのものは実装せず、MPLIBへ委譲する。

参照した記録:

- `書/単位次元設計.md`: `Length`・`Angle`・`Scalar`を分離し、加減算・乗除算の次元規則を定義する。単位付き座標`point(Length, Length)`、`Path scaled Length`、`rotated Angle`なども整理している。
- `書/型付きMetaFun最小仕様.md`: `Point`・`Vector`・`Path`・`ClosedPath`・`Pen`・`Transform`などの宣言、型付き`def`/`vardef`、`if`/`for`、`untyped`境界、識別子のsuffix規則、元入力位置付きの診断を定義する。
- `texmf/tex/context/third/katametafun/t-katametafun.lua`: 字句・型検査・型消去の実装。MPLIBの識別子境界に合わせる処理や、型付き構文を通常のMetaFunへ戻す処理を含む。

knutexへの示唆:

- 数値は少なくとも`Length`・`Scalar`・`Angle`を区別する意味型を持つべきである。この方針を`mf`の式へ取り込み、`w * w`や`長さ + スカラー`を診断するようにした。
- `Point`・`Path`・`ClosedPath`を分け、開いた経路への`fill`を型で拒否する方針は、knutexの意味型追跡（D-10）と整合する。このうち`path`/`closedpath`変数と`fill`の閉路検査、`point`/`vector`変数の宣言・加減算・スカラー倍・`shifted`への利用、`transform`型と`transformed`を`mf`へ取り込んだ。
- 宣言・型注釈・型消去・`untyped`境界・元入力位置の診断は、TeX側の意味型と共通化できる可能性がある。
- ただしkatametafunはMPLIBを実行系にしており、METAFONTの方程式・Hobby曲線・字形走査は持たない。knutexのMF実装の代替にはならない。
- katametafunは非公開プロジェクトであり、MIT表示はあるが、コードの取り込みは目的と版を固定して別途判断する。現時点では設計参考にとどめ、依存・同梱は行わない。
