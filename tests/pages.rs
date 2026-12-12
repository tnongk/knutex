//! ページ分割を tex.web の規則から確かめる。
//!
//! 期待値は都合で変えず、build_page の badness・費用の式を手計算した値と、
//! 強制改行・トップスキップ・最大深さ・凍結した目標高さの原典の規則で固定する。
use knutex::{
    処理::{self, ノード},
    出力,
    字幅::フォント,
    版面,
};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const PT: i32 = 65536;

fn 組版する(入力: &str) -> 処理::文書 {
    処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap()
}

fn 字体() -> フォント {
    フォント::読み込む("cmr10".into(), CM).unwrap()
}

fn 行文字列群(縦箱: &処理::箱) -> Vec<String> {
    let mut 行群 = Vec::new();
    for 節 in &縦箱.節群 {
        let ノード::箱(箱) = 節 else { continue };
        // 終了時の強制改行が足す空箱は行ではない。
        if 箱.種 != 処理::箱種::横 || 箱.節群.is_empty() {
            continue;
        }
        let mut 行 = String::new();
        for 節 in &箱.節群 {
            match 節 {
                ノード::文字 { 文字, .. } => 行.push(*文字),
                ノード::合字 { 字形, .. } => 行.push(char::from(字形.文字)),
                _ => {}
            }
        }
        行群.push(行.trim_end().to_owned());
    }
    行群
}

fn ページ行群(文書: &処理::文書) -> Vec<String> {
    文書
        .ページ群
        .iter()
        .map(|ページ| 行文字列群(ページ).join(" "))
        .collect()
}

fn 最初のグルー(箱: &処理::箱) -> 処理::グルー仕様 {
    箱.節群
        .iter()
        .find_map(|節| match 節 {
            ノード::グルー(g) => Some(*g),
            _ => None,
        })
        .expect("グルーがありません")
}

#[test]
fn ページ寸法を内部値として読み書きする() {
    // tex.web の set_page_dimen と alter_page_so_far。
    // 空のページでは \pagegoal は max_dimen で、代入しても読むと max_dimen のまま。
    let 文書 = 組版する(concat!(
        r"\vsize=100pt \maxdepth=20pt ",
        r"\message{\the\pagegoal|\the\pagetotal|\the\pageshrink}",
        r"\pagegoal=50pt \message{\the\pagegoal}",
        r"\hbox{}",
        r"\message{\the\pagegoal}",
        r"\pagegoal=90pt \pageshrink=5pt ",
        r"\message{\the\pagegoal|\the\pageshrink}",
        r"\end",
    ));
    let 診断: Vec<&str> = 文書.診断.iter().map(|診断| 診断.内容.as_str()).collect();
    assert_eq!(
        診断,
        [
            "16383.99998pt|0.0pt|0.0pt",
            "16383.99998pt",
            "100.0pt",
            "90.0pt|5.0pt",
        ]
    );
}

#[test]
fn 改ページは不満度の小さい区切りを選ぶ() {
    // 一行目後の区切りは伸び0で不満度10000（費用100000）。
    // 二行目後は不足207532sp・伸び327680spで不満度25。三行目後は過大で
    // awful になるので、最良の二行目後で切る。
    let 文書 = 組版する(
        r"\font\a=cmr10\a
          \hsize=200pt \vsize=30pt \topskip=10pt \maxdepth=4pt
          \hbox{H}\vskip 10pt plus 5pt
          \hbox{H}\vskip 10pt plus 5pt
          \hbox{H}\vskip 10pt plus 5pt
          \hbox{H}
          \penalty-10000
          \end",
    );
    assert_eq!(ページ行群(&文書), ["H H", "H H"]);
    for ページ in &文書.ページ群 {
        assert_eq!(ページ.高さ, 30 * PT);
    }
}

#[test]
fn 強制改行の罰金ごとにページを出す() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=100pt \topskip=10pt
          \hbox{H}\penalty-10000
          \hbox{H}\penalty-10000
          \hbox{H}\penalty-10000
          \end",
    );
    assert_eq!(ページ行群(&文書), ["H", "H", "H"]);
    assert!(文書.ページ群.iter().all(|ページ| ページ.高さ == 100 * PT));
}

#[test]
fn トップスキップは最初の箱の高さを引いて入る() {
    let 高さ = 字体().字形寸法を得る('H').unwrap().高さ;
    let 大きい =
        組版する(r"\font\a=cmr10\a \vsize=100pt \topskip=10pt \hbox{H}\penalty-10000\end");
    assert_eq!(最初のグルー(&大きい.ページ群[0]).幅, 10 * PT - 高さ);

    // 箱がトップスキップより高ければ、上端は箱の高さで決まる。
    let 小さい =
        組版する(r"\font\a=cmr10\a \vsize=100pt \topskip=1pt \hbox{H}\penalty-10000\end");
    assert_eq!(最初のグルー(&小さい.ページ群[0]).幅, 0);
}

#[test]
fn ページの深さは最大深さで切る() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=100pt \topskip=5pt \maxdepth=4pt
          \hbox{\vrule height 20pt depth 6pt width 1pt}\penalty-10000
          \end",
    );
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.高さ, 100 * PT);
    assert_eq!(ページ.深さ, 4 * PT);
    // はみ出した深さ2ptは高さへ回るので、自然高は20pt+2ptになる。
    assert_eq!(ページ.節群.len(), 2);
}

#[test]
fn 最初の箱より前のグルーと罰金は捨てる() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=100pt \topskip=10pt
          \vskip 10pt \penalty 100 \hbox{H}\penalty-10000
          \end",
    );
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ行群(&文書), ["H"]);
    assert!(
        !ページ
            .節群
            .iter()
            .any(|節| matches!(節, ノード::グルー(g) if g.幅 == 10 * PT))
    );
    assert!(
        !ページ
            .節群
            .iter()
            .any(|節| matches!(節, ノード::ペナルティ(100)))
    );
}

#[test]
fn 段落の行間でページを分ける() {
    // 二行で高さ1441792sp。\vsize=25ptに対し次の段落前グルーで不足196608sp、
    // 伸びは\parskipの393216spなので不満度12。三行目は過大になる。
    let 文書 = 組版する(
        r"\font\a=cmr10\a
          \hsize=200pt \vsize=25pt \topskip=10pt \baselineskip=12pt
          \parfillskip=0pt plus 1fil \parskip=0pt plus 6pt
          H\par H\par H\par H\par
          \end",
    );
    assert_eq!(ページ行群(&文書), ["H H", "H H"]);
}

#[test]
fn ページ目標は最初の箱で固定される() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=25pt \topskip=10pt
          \hbox{H}\vsize=100pt\hbox{H}\penalty-10000\end",
    );
    assert_eq!(文書.ページ群.len(), 1);
    assert_eq!(文書.ページ群[0].高さ, 25 * PT);
}

#[test]
fn 終了の残余はフィルグルーでページ高さに詰める() {
    let 文書 = 組版する(r"\font\a=cmr10\a \vsize=50pt \topskip=10pt \hbox{H}\end");
    assert_eq!(文書.ページ群.len(), 1);
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.高さ, 50 * PT);
    assert_eq!(ページ.グルー符号, 処理::グルー符号::伸び);
    assert_eq!(ページ.グルー次数, 処理::次数::fill);
}

#[test]
fn 明示的な出力とページ組立の出力を順に積む() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=100pt \topskip=10pt
          \hbox{H}\penalty-10000 \shipout\hbox{H}\end",
    );
    assert_eq!(文書.ページ群.len(), 2);
    assert_eq!(ページ行群(&文書)[0], "H");
    assert_eq!(文書.ページ群[1].種, 処理::箱種::横);
    assert!(matches!(
        文書.ページ群[1].節群.as_slice(),
        [ノード::文字 { 文字: 'H', .. }]
    ));
}

#[test]
fn 改ページした文書をDVIへ往復する() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a \vsize=100pt \topskip=10pt
          \hbox{H}\penalty-10000
          \hbox{H}\penalty-10000
          \hbox{H}\penalty-10000
          \end",
    );
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    let 読み = 版面::読み込む(&バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap();
    assert_eq!(読み.ページ群.len(), 3);
    for ページ in &読み.ページ群 {
        assert_eq!(ページ.文字群.len(), 1);
        // トップスキップ10ptで一行目の基線は上端から10pt。
        assert_eq!(ページ.文字群[0].位置.y, 10 * PT);
    }
}
