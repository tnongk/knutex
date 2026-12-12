//! 箱・グルー・kern・罫の寸法と配置を tex.web の規則から確かめる。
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

fn 読む(入力: &str) -> 版面::文書 {
    let バイト列 = 出力::版面を書き出す(&組版する(入力)).unwrap();
    版面::読み込む(&バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap()
}

fn 字体() -> フォント {
    フォント::読み込む("cmr10".into(), CM).unwrap()
}

fn グルー群(箱: &処理::箱) -> Vec<処理::グルー仕様> {
    箱.節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::グルー(g) => Some(*g),
            _ => None,
        })
        .collect()
}

#[test]
fn 横箱の自然な寸法は字形と入れ子から決まる() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 文書 = 組版する(r"\font\a=cmr10\a\shipout\hbox{H\hbox{x}H}\end");
    let 箱 = &文書.ページ群[0];
    assert_eq!(箱.種, 処理::箱種::横);
    assert_eq!(箱.幅, 2 * h.幅 + x.幅);
    assert_eq!(箱.高さ, h.高さ.max(x.高さ));
    assert_eq!(箱.深さ, 0);
    assert_eq!(箱.グルー符号, 処理::グルー符号::通常);
    assert_eq!(箱.グルー比, 0.0);
}

#[test]
fn 語間は字体パラメータの伸縮つきグルーになる() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 文書 = 組版する(r"\font\a=cmr10\a\shipout\hbox{H x}\end");
    let 箱 = &文書.ページ群[0];
    assert_eq!(箱.幅, h.幅 + f.語間() + x.幅);
    assert_eq!(
        グルー群(箱),
        [処理::グルー仕様 {
            幅: f.語間(),
            伸び: f.語間伸び(),
            縮み: f.語間縮み(),
            伸び次数: 処理::次数::通常,
            縮み次数: 処理::次数::通常,
        }]
    );
}

#[test]
fn 指定幅へグルーを伸ばし縮める() {
    let 伸ばす = 組版する(r"\shipout\hbox to 20pt{\hskip 5pt plus 5pt}\end");
    let 箱 = &伸ばす.ページ群[0];
    assert_eq!(箱.幅, 20 * PT);
    assert_eq!(箱.グルー符号, 処理::グルー符号::伸び);
    assert_eq!(箱.グルー次数, 処理::次数::通常);
    assert_eq!(箱.グルー比, 3.0);

    let 縮める = 組版する(r"\shipout\hbox to 0pt{\hskip 5pt minus 5pt}\end");
    let 箱 = &縮める.ページ群[0];
    assert_eq!(箱.幅, 0);
    assert_eq!(箱.グルー符号, 処理::グルー符号::縮み);
    assert_eq!(箱.グルー比, 1.0);

    let 広げる = 組版する(r"\shipout\hbox spread 10pt{\hskip 5pt}\end");
    assert_eq!(広げる.ページ群[0].幅, 15 * PT);
}

#[test]
fn 無限次数は最上位だけを使う() {
    let 文書 = 組版する(r"\shipout\hbox to 10pt{\hskip 1pt plus 1fil\hskip 2pt plus 2pt}\end");
    let 箱 = &文書.ページ群[0];
    assert_eq!(箱.幅, 10 * PT);
    assert_eq!(箱.グルー次数, 処理::次数::fil);
    assert_eq!(箱.グルー符号, 処理::グルー符号::伸び);
    assert_eq!(箱.グルー比, 7.0);

    let 縮む = 組版する(r"\shipout\hbox to 0pt{\hskip 5pt minus 1fil\hskip 5pt minus 1pt}\end");
    let 箱 = &縮む.ページ群[0];
    assert_eq!(箱.グルー次数, 処理::次数::fil);
    assert_eq!(箱.グルー符号, 処理::グルー符号::縮み);
    assert_eq!(箱.グルー比, 10.0);

    // fillはfilより優先する。
    let 高い =
        組版する(r"\shipout\hbox to 10pt{\hskip 0pt plus 1fil\hskip 0pt plus 1fill}\end");
    assert_eq!(高い.ページ群[0].グルー次数, 処理::次数::fill);
    assert_eq!(高い.ページ群[0].グルー比, 10.0);

    // hssは伸びも縮みもfil。
    let 対称 = 組版する(r"\shipout\hbox to 0pt{\hskip 5pt\hss}\end");
    assert_eq!(対称.ページ群[0].グルー次数, 処理::次数::fil);
    assert_eq!(対称.ページ群[0].グルー符号, 処理::グルー符号::縮み);
}

#[test]
fn グルーの丸めは累積値に対して行う() {
    // 二つのグルーへ 0.5sp ずつ配るとき、個別の丸めなら H は 131074 に来る。
    // 原典は累積値 cur_glue を丸めるので、合計はちょうど +1sp の 131073 になる。
    let 文書 = 読む(
        r"\font\a=cmr10\a\shipout\hbox to 622594sp{\hskip 65536sp plus 65536sp\hskip 65536sp plus 65536sp H}\end",
    );
    assert_eq!(文書.ページ群[0].文字群[0].位置.x, 131073);
}

#[test]
fn 過不足のある箱は不満度を記録する() {
    let 過剰 = 組版する(r"\shipout\hbox to 0pt{\hskip 10pt minus 1pt}\end");
    assert_eq!(過剰.ページ群[0].不満度, 1_000_000);
    assert_eq!(過剰.ページ群[0].グルー比, 1.0);

    let きつい = 組版する(r"\shipout\hbox to 0pt{\hskip 10pt minus 20pt}\end");
    assert_eq!(きつい.ページ群[0].不満度, 12);
    assert_eq!(きつい.ページ群[0].グルー比, 0.5);

    let 緩い = 組版する(r"\shipout\hbox to 12pt{\hskip 10pt plus 10pt}\end");
    assert_eq!(緩い.ページ群[0].不満度, 1);
}

#[test]
fn 縦箱は高さと深さを積み重ねる() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\vbox{\hbox{H}\vskip 10pt\hbox{x}}\end");
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.文字群.len(), 2);
    assert_eq!(ページ.文字群[0].位置.y, h.高さ);
    assert_eq!(ページ.文字群[1].位置.y, h.高さ + 10 * PT + x.高さ);

    let 箱 =
        &組版する(r"\font\a=cmr10\a\shipout\vbox{\hbox{H}\vskip 10pt\hbox{x}}\end").ページ群[0];
    assert_eq!(箱.種, 処理::箱種::縦);
    assert_eq!(箱.幅, h.幅.max(x.幅));
    assert_eq!(箱.高さ, h.高さ + 10 * PT + x.高さ);
    assert_eq!(箱.深さ, 0);

    let 縦カーン =
        &組版する(r"\font\a=cmr10\a\shipout\vbox{\hbox{H}\kern 10pt\hbox{H}}\end").ページ群[0];
    assert_eq!(縦カーン.高さ, 2 * h.高さ + 10 * PT);
}

#[test]
fn 縦箱の指定高さへグルーを伸ばす() {
    let 文書 = 組版する(r"\shipout\vbox to 20pt{\vskip 0pt plus 10pt}\end");
    let 箱 = &文書.ページ群[0];
    assert_eq!(箱.高さ, 20 * PT);
    assert_eq!(箱.グルー符号, 処理::グルー符号::伸び);
    assert_eq!(箱.グルー比, 2.0);
}

#[test]
fn 罫は走行寸法を箱に合わせる() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\vbox{\hrule height 2pt depth 1pt\hbox{H}}\end");
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.規則群.len(), 1);
    let 規則 = &ページ.規則群[0];
    // put_ruleの参照点は矩形の右下。太さは高さ+深さ。
    assert_eq!(規則.位置, 版面::文字位置 { x: 0, y: 3 * PT });
    assert_eq!(規則.高さ, 3 * PT);
    // 走行幅はvboxの幅（Hの字幅）になる。
    assert_eq!(規則.幅, 491521);

    let 箱 =
        &組版する(r"\font\a=cmr10\a\shipout\vbox{\hrule height 2pt depth 1pt\hbox{H}}\end")
            .ページ群[0];
    assert_eq!(箱.高さ, 3 * PT + 447828);
    assert_eq!(箱.幅, 491521);
}

#[test]
fn 横箱の縦罫は基線から深さだけ下がる() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{\vrule width 3pt height 2pt depth 1pt H}\end");
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.規則群.len(), 1);
    let 規則 = &ページ.規則群[0];
    assert_eq!(
        規則.位置,
        版面::文字位置 {
            x: 0,
            y: 447828 + PT
        }
    );
    assert_eq!(規則.高さ, 3 * PT);
    assert_eq!(規則.幅, 3 * PT);
    // set_ruleは横位置を幅だけ進める。
    assert_eq!(ページ.文字群[0].位置.x, 3 * PT);

    let 箱 =
        &組版する(r"\font\a=cmr10\a\shipout\hbox{\vrule width 3pt height 2pt depth 1pt H}\end")
            .ページ群[0];
    assert_eq!(箱.幅, 3 * PT + 491521);
    assert_eq!(箱.高さ, 447828);
    assert_eq!(箱.深さ, PT);
}

#[test]
fn 寸法の単位を原典どおり換算する() {
    let 文書 = 組版する(
        r"\shipout\hbox{\hskip 1in\hskip 1pc\hskip 1.5pt\hskip -2.5pt\hskip 1sp\hskip 1.5sp\hskip 1cm}\end",
    );
    let 幅群: Vec<i32> = グルー群(&文書.ページ群[0]).iter().map(|g| g.幅).collect();
    assert_eq!(
        幅群,
        [4_736_286, 786_432, 98_304, -163_840, 1, 1, 1_864_679]
    );
    assert_eq!(文書.ページ群[0].幅, 幅群.iter().sum::<i32>());

    let f = 字体();
    let 文書 = 組版する(r"\font\a=cmr10\a\shipout\hbox{\hskip 1em\hskip 1ex}\end");
    let 幅群: Vec<i32> = グルー群(&文書.ページ群[0]).iter().map(|g| g.幅).collect();
    assert_eq!(幅群, [f.全角幅(), f.x高さ()]);
}

#[test]
fn 大陸式の小数点も読む() {
    // tex.web の scan_dimen は `,` を小数点として扱う（continental point）。
    let 文書 = 組版する(r"\shipout\hbox{\hskip ,5pt\hskip 1,5pt}\end");
    let 幅群: Vec<i32> = グルー群(&文書.ページ群[0]).iter().map(|g| g.幅).collect();
    assert_eq!(幅群, [32768, 98304]);
}

#[test]
fn 無限次数の単位はfilllで頭打ちにする() {
    // tex.web は「Illegal unit of measure (replaced by filll)」を出して続行する。
    let 文書 = 組版する(r"\shipout\hbox{\hskip 0pt plus 1fillll}\end");
    let グルー = グルー群(&文書.ページ群[0])[0];
    assert_eq!(グルー.伸び次数, 処理::次数::filll);
    assert!(
        文書
            .診断
            .iter()
            .any(|診断| 診断.内容.contains("Illegal unit of measure")),
        "{:?}",
        文書.診断
    );
}

#[test]
fn 横箱の中の縦箱と縦箱の中の横箱を配置する() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let a = f.字形寸法を得る('A').unwrap();
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{A\vbox{\hbox{H}}}\end");
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.文字群.len(), 2);
    assert_eq!(ページ.文字群[0].位置, 版面::文字位置 { x: 0, y: a.高さ });
    // vboxは基線に参照点を置くので、中身は高さだけ上から始まる。
    assert_eq!(
        ページ.文字群[1].位置,
        版面::文字位置 {
            x: a.幅, y: h.高さ
        }
    );
}

#[test]
fn 箱とリストの未対応の組み合わせを診断する() {
    for 入力 in [
        r"\shipout\hbox{\hrule}\end",
        r"\shipout\vbox{\vrule}\end",
        r"\shipout\vbox{\hskip 1pt}\end",
        r"\shipout\hbox{\vskip 1pt}\end",
        r"\shipout\vbox{H}\end",
        r"\shipout\hbox{H\end",
    ] {
        assert!(
            処理::組版する(入力, |_| Ok(CM.to_vec())).is_err(),
            "誤って受理した入力: {入力}"
        );
    }
    // 空の箱は中身がなくても指定幅を持つ。
    let 文書 = 組版する(r"\shipout\hbox to 10pt{}\end");
    assert_eq!(文書.ページ群[0].幅, 10 * PT);
}

#[test]
fn 上げ下げは箱の寸法を移動量で広げる() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    // tex.web の hpack は shift_amount を高さ・深さへ回す。
    let 上げ = 組版する(r"\font\a=cmr10\a\shipout\hbox{\raise 2pt\hbox{H}H}\end");
    assert_eq!(上げ.ページ群[0].高さ, h.高さ + 2 * PT);
    assert_eq!(上げ.ページ群[0].深さ, 0);
    let 上げ位置 = 読む(r"\font\a=cmr10\a\shipout\hbox{\raise 2pt\hbox{H}H}\end");
    assert_eq!(
        上げ位置.ページ群[0].文字群[0].位置.y + 2 * PT,
        上げ位置.ページ群[0].文字群[1].位置.y
    );

    let 下げ = 組版する(r"\font\a=cmr10\a\shipout\hbox{\lower 3pt\hbox{H}H}\end");
    assert_eq!(下げ.ページ群[0].高さ, h.高さ);
    assert_eq!(下げ.ページ群[0].深さ, 3 * PT);
    let 下げ位置 = 読む(r"\font\a=cmr10\a\shipout\hbox{\lower 3pt\hbox{H}H}\end");
    assert_eq!(
        下げ位置.ページ群[0].文字群[0].位置.y,
        下げ位置.ページ群[0].文字群[1].位置.y + 3 * PT
    );
}

#[test]
fn 左右移動は縦リストの箱を横へずらす() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 入力 =
        r"\font\a=cmr10\a\shipout\vbox{\moveleft 2pt\hbox{H}\moveright 3pt\hbox{x}}\end";
    let 文書 = 読む(入力);
    assert_eq!(文書.ページ群[0].文字群[0].位置.x, -2 * PT);
    assert_eq!(文書.ページ群[0].文字群[1].位置.x, 3 * PT);
    // tex.web の vpackage は shift_amount を幅へ回す。
    assert_eq!(組版する(入力).ページ群[0].幅, (h.幅 - 2 * PT).max(x.幅 + 3 * PT));
}

#[test]
fn 主垂直リストでも左右移動が働く() {
    let 文書 = 読む(r"\font\a=cmr10\a\moveright 4pt\hbox{H}\end");
    assert_eq!(文書.ページ群[0].文字群[0].位置.x, 4 * PT);
}

#[test]
fn 上下移動は数式の中でも働く() {
    let f = 字体();
    let a = f.字形寸法を得る('A').unwrap();
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{A$\raise 2pt\hbox{H}$}\end");
    assert_eq!(文書.ページ群[0].文字群.len(), 2);
    // 上げた箱が外側の高さを2pt増し、HはAの基線から2pt上に来る。
    assert_eq!(
        文書.ページ群[0].文字群[1].位置.y + 2 * PT,
        文書.ページ群[0].文字群[0].位置.y
    );
    assert_eq!(文書.ページ群[0].文字群[0].位置.y, a.高さ + 2 * PT);
}

#[test]
fn モードに合わない移動命令は診断して無視する() {
    let 縦 = 組版する(r"\font\a=cmr10\a\shipout\vbox{\raise 2pt\hbox{H}}\end");
    assert!(
        縦.診断
            .iter()
            .any(|診断| 診断.内容.contains("You can't use `\\raise' in internal vertical mode")),
        "{:?}",
        縦.診断
    );

    let 横 = 組版する(r"\font\a=cmr10\a\shipout\hbox{\moveleft 2pt\hbox{H}}\end");
    assert!(
        横.診断
            .iter()
            .any(|診断| 診断.内容.contains("You can't use `\\moveleft' in restricted horizontal mode")),
        "{:?}",
        横.診断
    );

    let 数式 = 組版する(r"\font\a=cmr10\a\shipout\hbox{$\moveright$}\end");
    assert!(
        数式
            .診断
            .iter()
            .any(|診断| 診断.内容.contains("You can't use `\\moveright' in math mode")),
        "{:?}",
        数式.診断
    );
}

#[test]
fn 文字番号と文字定義は文字として読み直される() {
    // tex.web の main_control の char_num と char_given は、どちらも
    // 番号を文字として処理する（vmode では段落を始める）。
    let 文書 = 組版する(r"\font\a=cmr10\a\shipout\hbox{\char65 \chardef\b=66 \b}\end");
    let 文字群: Vec<char> = 文書.ページ群[0]
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::文字 { 文字, .. } => Some(*文字),
            _ => None,
        })
        .collect();
    assert_eq!(文字群, ['A', 'B']);
}
