# KnuthのWEB原典、MF標準マクロ、TRIP/TRAP資料

Knuth配布物のCTANミラーから取得した、無改変のPascal WEBソース、MF標準マクロ、TRIP/TRAPの原典資料。
TeX Liveのソースツリーや派生エンジンからの取得ではない。

取得日: 2026-12-07（日本時間）

| ファイル | ソース内の版 | バイト数 | 取得元 |
| --- | --- | --- | --- |
| [tex.web](tex.web) | TeX 3.141592653 | 1,031,999 | [CTAN: tex/tex.web](https://tug.ctan.org/systems/knuth/dist/tex/tex.web) |
| [mf.web](mf.web) | METAFONT 2.71828182 | 919,408 | [CTAN: mf/mf.web](https://tug.ctan.org/systems/knuth/dist/mf/mf.web) |
| [lib/plain.mf](lib/plain.mf) | plain base 2.71 | 22,889 | [CTAN: lib/plain.mf](https://tug.ctan.org/systems/knuth/dist/lib/plain.mf) |

WEBの版は各ファイルの `banner` 定義、plain.mfの版は `base_version` で確認した。取得時のバイト列のSHA-256を
[SHA256SUMS](SHA256SUMS)に記録する。この値はローカルの保存内容を固定するためのもので、配布元の署名を検証したことを意味しない。

## TRIP/TRAPの原典資料

TRIPとTRAPの入力、フォントのプロパティリスト、参照ログ、参照出力、手順書を無改変で保存する。取得日は2026-12-07（日本時間）。版は手順書の記載とログ冒頭のbannerで確認した。

| ディレクトリ | 内容 | 版 |
| --- | --- | --- |
| [trip/](trip/) | TeXのTRIP（`trip.tex`、`trip.pl`、`tripin.log`、`trip.log`、`trip.typ`、`trip.fot`、`tripman.tex`） | TRIP Version 3, January 1990 / TeX 3.141592653 |
| [trap/](trap/) | METAFONTのTRAP（`trap.mf`、`trap.pl`、`trapin.log`、`trap.log`、`trap.typ`、`trap.fot`、`trapin.fot`、`trapman.tex`） | TRAP Version 2, January 1990 / METAFONT 2.71828182 |

参照ログと参照出力は、原典指定の容量・診断設定で作られたもの。比較の許容差分と実行条件は[TRIP/TRAPを互換性の目標にする](../../docs/trip.md)に記録する。DVI・TFM・GFのバイナリは保存せず、テキストの参照出力を比較の基準にする。

### 配布条件

[CTAN の knuth-dist](https://ctan.org/pkg/knuth-dist) は配布物全体について次の二区分を掲載している。TRIP・TRAP の各ファイルがどちらに該当するかは未特定である。

| CTAN の区分と出典 | 無改変での複製・再配布 | 改変版の再配布 |
| --- | --- | --- |
| [Knuth License](https://ctan.org/license/knuth) | 可能 | 改変したファイルやパッケージの改名が必要 |
| [Public Domain](https://ctan.org/license/pd) | 可能 | 著作権による改名の条件はない |

knutex では両区分に共通する範囲で、TRIP・TRAP の入力、参照出力、手順書などを既存の表示も含めて無改変で同梱・再配布する。これらの資料はルートの [MIT License](../../LICENSE) の対象外とする。

## 保存内容の検証

リポジトリのルートから次のコマンドで保存内容を検証できる。

```sh
(cd upstream/knuth && shasum -a 256 -c SHA256SUMS)
```

原典に記載のある著作権表示・利用条件はそのまま保持している。移植や拡張は別ファイルで行い、これらは参照用の原典として保つ。改行・空白・文字コードも変更しない。Gitの改行変換を避けるため、同じディレクトリの `.gitattributes` でWEB・MF・TRIP/TRAP資料のテキスト変換を無効にする。

最初にWEBの2ファイルを取得し、2026-12-07にComputer Modernの字形ソースを取り込む際にplain.mfを追加した。plain.mf冒頭には無改変の複製・再配布と、改名を伴う改変の許諾が記されている。

Computer Modernの字形ソースと検証用TFMは[../cm/](../cm/README.md)に保存している。TRIP/TRAPは[TRIP/TRAPを互換性の目標にする](../../docs/trip.md)に従い、2026-12-07に原典資料を取得・固定した。その他の補助プログラム、書籍原稿はまだ取り込んでいない。
