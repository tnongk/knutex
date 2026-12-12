//! INITEX と format の基本を tex.web §50 の手順に沿って確かめる。
//!
//! 形式は、INITEX の実行状態を保存し、本実行の初期状態として読み戻す。
//! 原典と同じく `\dump` はジョブを終え、開いたグループの中では許されない。
use knutex::{
    処理::{self, ノード, 文書},
    形式::形式,
};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const PT: i32 = 65536;

fn 文字列(文書: &文書) -> String {
    fn 拾う(節群: &[ノード], 出力: &mut String) {
        for 節 in 節群 {
            match 節 {
                ノード::文字 { 文字, .. } => 出力.push(*文字),
                ノード::合字 { 字形, .. } => 出力.push(char::from(字形.文字)),
                ノード::箱(箱) => 拾う(&箱.節群, 出力),
                ノード::グルー(_) => 出力.push(' '),
                ノード::カーン { .. }
                | ノード::罫(_)
                | ノード::ペナルティ(_)
                | ノード::特別 { .. } => {}
            }
        }
    }
    let mut 出力 = String::new();
    for ページ in &文書.ページ群 {
        拾う(&ページ.節群, &mut 出力);
    }
    出力
}

fn 往復(形式: &形式) -> 形式 {
    形式::バイト列から(&形式.バイト列へ().unwrap()).unwrap()
}

#[test]
fn dumpしたマクロとcatcodeと字体を読み戻す() {
    let (文書, 形式) = 処理::初期化する(
        r"\font\a=cmr10\a \catcode`\@=11 \def\foo{@}\dump \def\foo{B}",
        |_| Ok(CM.to_vec()),
    )
    .unwrap();
    // \dump は \end と同じくジョブを終える。後続の定義は実行されない。
    assert!(文書.ページ群.is_empty());
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    let 文書 = 処理::形式から組版する(&形式, r"\shipout\hbox{\foo}\end", |_| {
        panic!("字体は形式に含まれている")
    })
    .unwrap();
    // @ は catcode 11 のまま、\foo は \dump 前の定義のまま。
    assert_eq!(文字列(&文書), "@");
}

#[test]
fn dumpした寸法パラメータを読み戻す() {
    let (_, 形式) = 処理::初期化する(
        r"\font\a=cmr10\a \parindent=20pt \dump",
        |_| Ok(CM.to_vec()),
    )
    .unwrap();
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    let 文書 = 処理::形式から組版する(&形式, r"\shipout\vbox{a\par}\end", |_| {
        panic!("字体は形式に含まれている")
    })
    .unwrap();
    let 縦箱 = &文書.ページ群[0];
    let 行 = 縦箱
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::箱(箱) if 箱.種 == 処理::箱種::横 => Some(箱),
            _ => None,
        })
        .expect("行箱がありません");
    let 字下げ = 行.節群.iter().find_map(|節| match 節 {
        ノード::箱(箱) if 箱.幅 == 20 * PT => Some(箱.幅),
        _ => None,
    });
    assert_eq!(
        字下げ,
        Some(20 * PT),
        "\\parindent=20pt が読み戻されていません"
    );
}

#[test]
fn 原始命令の別名も形式を往復する() {
    let (_, 形式) = 処理::初期化する(
        r"\font\a=cmr10\a \let\box=\hbox \let\finish=\end \dump",
        |_| Ok(CM.to_vec()),
    )
    .unwrap();
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    let 文書 = 処理::形式から組版する(&形式, r"\shipout\box{AB}\finish", |_| {
        panic!("字体は形式に含まれている")
    })
    .unwrap();
    assert_eq!(文字列(&文書), "AB");
}

#[test]
fn dumpした区切り付き引数マクロを読み戻す() {
    let (_, 形式) = 処理::初期化する(
        r"\font\a=cmr10\a \def\x#1,{[#1]}\dump",
        |_| Ok(CM.to_vec()),
    )
    .unwrap();
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    let 文書 = 処理::形式から組版する(&形式, r"\shipout\hbox{\x a,}\end", |_| {
        panic!("字体は形式に含まれている")
    })
    .unwrap();
    assert_eq!(文字列(&文書), "[a]");
}

#[test]
fn dumpした外側マクロの別を読み戻す() {
    let (_, 形式) = 処理::初期化する(
        r"\font\a=cmr10\a\outer\long\def\x#1,{[#1]}\dump",
        |_| Ok(CM.to_vec()),
    )
    .unwrap();
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    let 文書 = 処理::形式から組版する(
        &形式,
        r"\shipout\hbox{\a\long\def\y#1,{[#1]}\outer\long\def\z#1,{[#1]}%
\ifx\x\y S\else\ifx\x\z D\else S\fi\fi}\end",
        |_| panic!("字体は形式に含まれている"),
    )
    .unwrap();
    // \x は \outer 付きなので、\long だけの \y と違い、\outer\long の \z と同じ。
    assert_eq!(文字列(&文書), "D");
}

#[test]
fn 対話程度を読み戻しグループで復元しない() {
    use knutex::状態::対話程度;
    // 初期値は error_stop_mode。
    let (_, 形式) = 処理::初期化する(r"\dump", |_| panic!()).unwrap();
    assert_eq!(形式.unwrap().状態().対話程度(), 対話程度::エラー停止);
    // 四つの原始命令はそれぞれの程度を設定し、形式に保存される。
    let (_, 形式) = 処理::初期化する(r"\nonstopmode\dump", |_| panic!()).unwrap();
    let 形式 = 往復(&形式.expect("\\dumpで形式ができる"));
    assert_eq!(形式.状態().対話程度(), 対話程度::非停止);
    // tex.web の interaction は eqtb ではなく大域変数なので、
    // グループを閉じても内側の代入は残る。
    let (_, 形式) = 処理::初期化する(r"{\batchmode}\dump", |_| panic!()).unwrap();
    assert_eq!(形式.unwrap().状態().対話程度(), 対話程度::バッチ);
    let (_, 形式) = 処理::初期化する(
        r"\batchmode\nonstopmode\scrollmode\global\errorstopmode\dump",
        |_| panic!(),
    )
    .unwrap();
    assert_eq!(形式.unwrap().状態().対話程度(), 対話程度::エラー停止);
}

#[test]
fn グループの中ではdumpできない() {
    let 失敗 = 処理::初期化する(r"{\dump}", |_| panic!()).unwrap_err();
    assert!(失敗.説明.contains("グループ"), "{}", 失敗.説明);
}

#[test]
fn initex以外ではdumpできない() {
    let 失敗 = 処理::組版する(r"\dump", |_| panic!()).unwrap_err();
    assert!(失敗.説明.contains("INITEX"), "{}", 失敗.説明);
}

#[test]
fn 壊れた形式を拒否する() {
    let (_, 形式) = 処理::初期化する(r"\def\foo{A}\dump", |_| panic!()).unwrap();
    let バイト列 = 形式.unwrap().バイト列へ().unwrap();
    // 同じ入力からは同じバイト列になる。
    let (_, 再び) = 処理::初期化する(r"\def\foo{A}\dump", |_| panic!()).unwrap();
    assert_eq!(バイト列, 再び.unwrap().バイト列へ().unwrap());
    // 識別子が違う。
    assert!(形式::バイト列から(&バイト列[1..]).is_err());
    // 途中で切れている。
    assert!(形式::バイト列から(&バイト列[..バイト列.len() - 1]).is_err());
    // 終結語が違う。
    let mut 壊れた = バイト列.clone();
    let 末尾 = 壊れた.len() - 4;
    壊れた[末尾..].copy_from_slice(&0_u32.to_be_bytes());
    assert!(形式::バイト列から(&壊れた).is_err());
    // 原始命令の数の検査に合わない。
    let mut 壊れた = バイト列;
    壊れた[12..16].copy_from_slice(&0_u32.to_be_bytes());
    assert!(形式::バイト列から(&壊れた).is_err());
}
