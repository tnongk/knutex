//! 段落分割を tex.web の規則から確かめる。
//!
//! 期待値は都合で変えず、原典の badness・demerits の式を独立に再計算した
//! 全候補の最小値と照合する。手計算できる例は改行位置をそのまま固定する。
use knutex::{
    字幅::フォント,
    処理::{self, ノード, 箱, 次数, グルー符号},
    出力, 版面,
};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const PT: i32 = 65536;

fn 組版する(入力: &str) -> 処理::文書 {
    処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap()
}

fn 字体() -> フォント {
    フォント::読み込む("cmr10".into(), CM).unwrap()
}

fn 段落入力(本文: &str, 設定: &str) -> String {
    format!(r"\font\a=cmr10\a\shipout\vbox{{{設定} {本文}\par}}\end")
}

fn 行箱群(縦箱: &箱) -> Vec<&箱> {
    縦箱
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::箱(箱) if 箱.種 == 処理::箱種::横 => Some(箱),
            _ => None,
        })
        .collect()
}

fn 文字列(行: &箱) -> String {
    let mut 出力 = String::new();
    for 節 in &行.節群 {
        match 節 {
            ノード::文字 { 文字, .. } => 出力.push(*文字),
            ノード::合字 { 字形, .. } => 出力.push(char::from(字形.文字)),
            ノード::グルー(_) => 出力.push(' '),
            ノード::箱(箱) => 出力.push_str(&文字列(箱)),
            ノード::カーン { .. }
            | ノード::罫(_)
            | ノード::ペナルティ(_)
            | ノード::特別 { .. } => {}
        }
    }
    出力.trim_end().to_owned()
}

fn 行文字列群(縦箱: &箱) -> Vec<String> {
    行箱群(縦箱).iter().map(|行| 文字列(行)).collect()
}

#[test]
fn 短い段落を原典の最適な改行位置で分ける() {
    // "H H" の自然幅は 2*491521+218453 = 1201495sp ちょうど。
    // 行幅をそれに合わせると、各2語ずつの行が不満度0で唯一最適になる。
    let 文書 = 組版する(&段落入力(
        "H H H H H",
        r"\hsize=1201495sp \parfillskip=0pt plus 1fil",
    ));
    let 縦箱 = &文書.ページ群[0];
    assert_eq!(行文字列群(縦箱), ["H H", "H H", "H"]);
    let 行群 = 行箱群(縦箱);
    assert!(行群.iter().all(|行| 行.幅 == 1201495));
    assert_eq!(行群[0].グルー符号, グルー符号::通常);
    assert_eq!(行群[0].グルー比, 0.0);
    assert_eq!(行群[1].グルー符号, グルー符号::通常);
    // 最終行は \parfillskip の fil で伸びる。
    assert_eq!(行群[2].グルー符号, グルー符号::伸び);
    assert_eq!(行群[2].グルー次数, 次数::fil);
}

#[test]
fn 行幅を狭めると語ごとに分かれる() {
    let 文書 = 組版する(&段落入力(
        "aa aa aa",
        r"\hsize=873815sp \parfillskip=0pt plus 1fil",
    ));
    assert_eq!(行文字列群(&文書.ページ群[0]), ["aa", "aa", "aa"]);
}

#[test]
fn 改行位置は全候補の最小不満度と一致する() {
    // 語は1文字ずつにして合字・カーニングの影響を避ける。
    let 語 = ['a', 'm', 'i', 'w', 'b', 'c'];
    let f = 字体();
    let 語幅: Vec<i64> = 語
        .iter()
        .map(|&文字| i64::from(f.字形寸法を得る(文字).unwrap().幅))
        .collect();
    let 空白幅 = i64::from(f.語間());
    let 空白伸び = i64::from(f.語間伸び());
    let 空白縮み = i64::from(f.語間縮み());
    let 行幅 = 1_400_000_i64;
    let 行罰 = 10_i64;
    let 隣接 = 10_000_i64;
    let 本文: String = 語
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    let 文書 = 組版する(&段落入力(
        &本文,
        &format!(
            r"\hsize={行幅}sp \parfillskip=0pt plus 1fil \linepenalty={行罰} \adjdemerits={隣接}"
        ),
    ));
    let 行群 = 行文字列群(&文書.ページ群[0]);

    // 原典の式を独立に再計算する全候補の動的計画。
    const 無限: i64 = 1 << 60;
    let k = 語幅.len();
    let mut 距離 = vec![[無限; 4]; k + 1];
    let mut 前 = vec![[None; 4]; k + 1];
    let mut 行の数 = vec![[0usize; 4]; k + 1];
    距離[0][2] = 0;
    for j in 1..=k {
        for i in 0..j {
            let 間 = (j - i - 1) as i64;
            let 幅: i64 = 語幅[i..j].iter().sum::<i64>() + 間 * 空白幅;
            let 伸び = 間 * 空白伸び;
            let 縮み = 間 * 空白縮み;
            let (b, 適合) = if 幅 <= 行幅 {
                // 最終行は \parfillskip の fil で伸びるので不満度0。
                if j == k {
                    (0, 2)
                } else {
                    let b = 不満度(行幅 - 幅, 伸び);
                    let 適合 = if b > 12 {
                        if b > 99 { 0 } else { 1 }
                    } else {
                        2
                    };
                    (b, 適合)
                }
            } else {
                let t = 幅 - 行幅;
                if t > 縮み {
                    continue;
                }
                let b = 不満度(t, 縮み);
                (b, if b > 12 { 3 } else { 2 })
            };
            for 前適合 in 0..4 {
                if 距離[i][前適合] == 無限 {
                    continue;
                }
                let mut d = 行罰 + b;
                if d.abs() >= 10000 {
                    d = 100_000_000;
                } else {
                    d *= d;
                }
                if (適合 as i64 - 前適合 as i64).abs() > 1 {
                    d += 隣接;
                }
                d += 距離[i][前適合];
                if d < 距離[j][適合] {
                    距離[j][適合] = d;
                    前[j][適合] = Some((i, 前適合));
                    行の数[j][適合] = 行の数[i][前適合] + 1;
                }
            }
        }
    }
    let 最適 = (0..4).map(|適合| 距離[k][適合]).min().unwrap();
    assert!(最適 < 無限, "改行の候補がありません");

    // エンジンが選んだ区切りを同じ式で評価し、最適値と比べる。
    let 語数群: Vec<usize> = 行群
        .iter()
        .map(|行| 行.split_whitespace().count())
        .collect();
    assert_eq!(語数群.iter().sum::<usize>(), k);
    let mut 合計 = 0_i64;
    let mut 前適合 = 2_usize;
    let mut 始 = 0;
    for (番号, &語数) in 語数群.iter().enumerate() {
        let 終 = 始 + 語数;
        let 間 = (語数 - 1) as i64;
        let 幅: i64 = 語幅[始..終].iter().sum::<i64>() + 間 * 空白幅;
        let (b, 適合) = if 番号 + 1 == 語数群.len() {
            (0, 2)
        } else if 幅 <= 行幅 {
            let b = 不満度(行幅 - 幅, 間 * 空白伸び);
            let 適合 = if b > 12 {
                if b > 99 { 0 } else { 1 }
            } else {
                2
            };
            (b, 適合)
        } else {
            let b = 不満度(幅 - 行幅, 間 * 空白縮み);
            (b, if b > 12 { 3 } else { 2 })
        };
        let mut d = 行罰 + b;
        if d.abs() >= 10000 {
            d = 100_000_000;
        } else {
            d *= d;
        }
        if (適合 as i64 - 前適合 as i64).abs() > 1 {
            d += 隣接;
        }
        合計 += d;
        前適合 = 適合;
        始 = 終;
    }
    assert_eq!(合計, 最適, "行群: {行群:?}");
}

fn 不満度(t: i64, s: i64) -> i64 {
    if t == 0 {
        return 0;
    }
    if s <= 0 {
        return 10000;
    }
    let r = if t <= 7_230_584 {
        t * 297 / s
    } else if s >= 1_663_497 {
        t / (s / 297)
    } else {
        t
    };
    if r > 1290 {
        10000
    } else {
        (r * r * r + 131_072) / 262_144
    }
}

#[test]
fn 段落パラメータはグループで復元される() {
    let 文書 = 組版する(&段落入力(
        r"aa bb cc dd\par
          {\hsize=800000sp \parfillskip=0pt plus 1fil aa bb cc\par}
          aa bb cc dd",
        r"\hsize=1529177sp \parfillskip=0pt plus 1fil",
    ));
    assert_eq!(
        行文字列群(&文書.ページ群[0]),
        ["aa bb", "cc dd", "aa", "bb", "cc", "aa bb", "cc dd"]
    );
}

#[test]
fn 段落の行間グルーと罰金を縦リストへ積む() {
    let 文書 = 組版する(&段落入力(
        "H H H H",
        r"\hsize=1201495sp \parfillskip=0pt plus 1fil
          \baselineskip=12pt \interlinepenalty=50
          \clubpenalty=100 \widowpenalty=200",
    ));
    let 縦箱 = &文書.ページ群[0];
    let 種類群: Vec<&str> = 縦箱
        .節群
        .iter()
        .map(|節| match 節 {
            ノード::箱(_) => "箱",
            ノード::グルー(_) => "グルー",
            ノード::ペナルティ(_) => "罰金",
            _ => "他",
        })
        .collect();
    assert_eq!(種類群, ["箱", "罰金", "グルー", "箱"]);
    // 最初の行は club と widow（2行段落なので両方）と interline の和。
    match &縦箱.節群[1] {
        ノード::ペナルティ(p) => assert_eq!(*p, 50 + 100 + 200),
        _ => panic!("罰金ではありません"),
    }
    // 行間グルーは baselineskip - 前の深さ - 行の高さ。
    let 行高 = 字体().字形寸法を得る('H').unwrap().高さ;
    match &縦箱.節群[2] {
        ノード::グルー(g) => assert_eq!(g.幅, 12 * PT - 行高),
        _ => panic!("グルーではありません"),
    }
}

#[test]
fn 左余白と右余白を各行へ詰める() {
    let 文書 = 組版する(&段落入力(
        "aa bb cc dd",
        r"\hsize=1529177sp \parfillskip=0pt plus 1fil
          \leftskip=5pt \rightskip=0pt plus 1fil",
    ));
    for 行 in 行箱群(&文書.ページ群[0]) {
        match &行.節群[0] {
            ノード::グルー(g) => assert_eq!(g.幅, 5 * PT),
            _ => panic!("左余白のグルーがありません"),
        }
        // 改行点のグルーは右余白（fil）に置き換わる。
        assert!(
            行.節群
                .iter()
                .any(|節| matches!(節, ノード::グルー(g) if g.伸び次数 == 次数::fil)),
            "右余白がありません"
        );
    }
}

#[test]
fn 段落をDVIへ書き出して読み戻す() {
    let 文書 = 組版する(&段落入力(
        "H H H H H",
        r"\hsize=1201495sp \parfillskip=0pt plus 1fil \baselineskip=12pt",
    ));
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    let 読み = 版面::読み込む(&バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap();
    let 文字群 = &読み.ページ群[0].文字群;
    assert_eq!(文字群.len(), 5);
    let 縦位置: Vec<i32> = 文字群.iter().map(|文字| 文字.位置.y).collect();
    // 3行あり、行の先頭の縦位置はbaselineskipずつ増える。
    let mut 行頭: Vec<i32> = Vec::new();
    for &y in &縦位置 {
        if 行頭.last() != Some(&y) {
            行頭.push(y);
        }
    }
    assert_eq!(行頭.len(), 3);
    assert_eq!(行頭[1] - 行頭[0], 12 * PT);
    assert_eq!(行頭[2] - 行頭[1], 12 * PT);
}

#[test]
fn 空の段落と連続する段落記号は行を作らない() {
    let 文書 = 組版する(&段落入力("a\\par\\par b", ""));
    assert_eq!(行文字列群(&文書.ページ群[0]), ["a", "b"]);
    let 空 = 組版する(r"\shipout\vbox{\par}\end");
    assert!(行箱群(&空.ページ群[0]).is_empty());
}

#[test]
fn 予備許容度を無効にしても同じ改行位置になる() {
    let 設定 = r"\hsize=1529177sp \parfillskip=0pt plus 1fil";
    let 通常 = 組版する(&段落入力("aa bb cc dd ee", 設定));
    let 二度目 = 組版する(&段落入力(
        "aa bb cc dd ee",
        &format!(r"{設定} \pretolerance=-1"),
    ));
    assert_eq!(行文字列群(&通常.ページ群[0]), 行文字列群(&二度目.ページ群[0]));
}

#[test]
fn 縦箱の閉じる組でも段落を終える() {
    let 文書 = 組版する(
        r"\font\a=cmr10\a\shipout\vbox{\hsize=1201495sp \parfillskip=0pt plus 1fil H H H}\end",
    );
    assert_eq!(行文字列群(&文書.ページ群[0]), ["H H", "H"]);
}

#[test]
fn 段落字下げは最初の行の先頭の空箱になる() {
    let 文書 = 組版する(&段落入力(
        "H H H",
        r"\hsize=1856855sp \parfillskip=0pt plus 1fil \parindent=10pt",
    ));
    let 縦箱 = &文書.ページ群[0];
    assert_eq!(行文字列群(縦箱), ["H H", "H"]);
    match &行箱群(縦箱)[0].節群[0] {
        ノード::箱(箱) => {
            assert!(箱.節群.is_empty());
            assert_eq!(箱.幅, 10 * PT);
        }
        _ => panic!("段落字下げの空箱がありません"),
    }
}

#[test]
fn 強制改行の罰金で行を分ける() {
    let 文書 = 組版する(&段落入力(
        r"H H\penalty-10000 H H",
        r"\hsize=3000000sp \parfillskip=0pt plus 1fil",
    ));
    assert_eq!(行文字列群(&文書.ページ群[0]), ["H H", "H H"]);
}

#[test]
fn 段落の中の縦罫を行へ入れる() {
    let 文書 = 組版する(&段落入力(
        r"a\vrule width 5pt b",
        r"\hsize=2000000sp \parfillskip=0pt plus 1fil",
    ));
    let 行群 = 行箱群(&文書.ページ群[0]);
    assert_eq!(行群.len(), 1);
    assert_eq!(文字列(行群[0]), "ab");
    assert!(
        行群[0]
            .節群
            .iter()
            .any(|節| matches!(節, ノード::罫(_))),
        "罫が行にありません"
    );
}

#[test]
fn 横箱の中の段落記号は診断する() {
    assert!(
        処理::組版する(r"\font\a=cmr10\a\shipout\hbox{a\par b}\end", |_| Ok(
            CM.to_vec()
        ))
        .is_err()
    );
}
