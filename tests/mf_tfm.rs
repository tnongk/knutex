//! MFが生成したTFMをTeXへ渡し、同じ字体の字形を配置・表示する。
//! 字形番号・寸法に加え、合字・カーニングとfontdimen・headerbyteを照合する。
//! 複数文字・複数字体のDVI/PDFの文字位置も機械照合する。
use knutex::{mf, pdf, 処理, 束, 字幅, 出力, 版面};
use std::collections::{BTreeMap, BTreeSet};

const 単純字体: &str = include_str!("fixtures/simple.mf");
const 二次字体: &str = include_str!("fixtures/simple2.mf");
const 基礎: &str = "% Knutex minimal plain stub for the TFM test.\n";

/// 合字・カーン・fontdimen・headerbyte・境界文字を含む最小のメトリック字体。
const メトリック字体: &str = r#"
designsize:=10pt;
beginchar("A", 6pt, 7pt, 0pt); endchar;
beginchar("B", 5pt, 7pt, 0pt); endchar;
beginchar("C", 4pt, 7pt, 0pt); endchar;
fontdimen 2: 3pt, 1pt, 1pt;
fontdimen 7: 2pt;
headerbyte 9: 72, 105;
boundarychar:=200;
ligtable "A": "B" =: "C", "C" kern -1pt;
ligtable "B": "C" kern 2pt;
ligtable ||: "B" kern 4pt;
"#;

fn メトリック字体のtfm() -> mf::字体出力 {
    let mut 読み込み =
        |_: &str| -> knutex::結果<String> { Err(knutex::エラー::新規("inputは使いません")) };
    mf::メトリック資料を書き出す(メトリック字体, &mut 読み込み).unwrap()
}

/// TFMの12語の長さから header・lig/kern・kern・param の語列を取り出す。
fn 欄(データ: &[u8]) -> (Vec<[u8; 4]>, Vec<[u8; 4]>, Vec<[u8; 4]>, Vec<[u8; 4]>) {
    let 語 = |i: usize| usize::from(u16::from_be_bytes([データ[2 * i], データ[2 * i + 1]]));
    let (lh, bc, ec, nw, nh, nd, ni, nl, nk, ne, np) = (
        語(1), 語(2), 語(3), 語(4), 語(5), 語(6), 語(7), 語(8), 語(9), 語(10), 語(11),
    );
    let 語列 = |開始: usize, 数: usize| -> Vec<[u8; 4]> {
        (開始..開始 + 数)
            .map(|i| <[u8; 4]>::try_from(&データ[4 * i..4 * i + 4]).unwrap())
            .collect()
    };
    let ヘッダ = 6;
    let ci = ヘッダ + lh;
    let wi = ci + (ec + 1 - bc);
    let hi = wi + nw;
    let di = hi + nh;
    let ii = di + nd;
    let li = ii + ni;
    let ki = li + nl;
    let ei = ki + nk;
    let pi = ei + ne;
    (語列(ヘッダ, lh), 語列(li, nl), 語列(ki, nk), 語列(pi, np))
}

fn 単純字体のtfm() -> mf::字体出力 {
    let 入力 = format!("designsize:=10pt;\n{単純字体}");
    let mut 読み込み =
        |_: &str| -> knutex::結果<String> { Err(knutex::エラー::新規("inputは使いません")) };
    mf::メトリックを書き出す(&入力, &mut 読み込み, BTreeSet::from(['A'])).unwrap()
}

fn 近い(a: i32, b: i32) -> bool {
    i64::from(a - b).abs() <= 1
}

#[test]
fn mfの字形寸法から作ったtfmを読み戻す() {
    let 出力 = 単純字体のtfm();
    assert_eq!(出力.設計寸法, 10 * 65536);
    assert_eq!(出力.字形群.len(), 1);
    let フォント = 字幅::フォント::読み込む("simple".into(), &出力.tfm).unwrap();
    assert_eq!(フォント.設計寸法, 10 * 65536);
    assert_eq!(フォント.検査値, 出力.検査値);
    assert_ne!(フォント.検査値, 0);
    let tfm = フォント.字形寸法を得る('A').unwrap();
    let 字形 = &出力.字形群[&'A'];
    assert!(近い(tfm.幅, 字形.幅 as i32), "{} と {}", tfm.幅, 字形.幅);
    assert!(近い(tfm.高さ, 字形.高さ as i32));
    assert!(近い(tfm.深さ, 字形.深さ as i32));
}

#[test]
fn mfのtfmでtexが文字エーを配置し実字形pdfへ出す() {
    let 出力 = 単純字体のtfm();
    let テキスト = "\\font\\a=simple\\a\\shipout\\hbox{A}\\end";
    let 文書 = 処理::組版する(テキスト, |_| Ok(出力.tfm.clone())).unwrap();
    let フォント = 字幅::フォント::読み込む("simple".into(), &出力.tfm).unwrap();
    let 期待幅 = フォント.字形寸法を得る('A').unwrap().幅;
    assert_eq!(文書.ページ群[0].幅, 期待幅);

    let 字形 = BTreeMap::from([
        ("simple.mf".to_owned(), 単純字体.as_bytes().to_vec()),
        ("plain.mf".to_owned(), 基礎.as_bytes().to_vec()),
    ]);
    let バイト列 = 束::作る(
        &文書,
        テキスト,
        &字形,
        束::設定 {
            解像度: 150,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 版面 = 束::版面を読む(&読込).unwrap();
    assert_eq!(版面.ページ群[0].文字群.len(), 1);
    let 配置 = &版面.ページ群[0].文字群[0];
    assert_eq!((配置.字体, 配置.文字), (0, b'A'));
    assert_eq!(配置.位置.x, 0);
    assert_eq!(配置.位置.y, 文書.ページ群[0].高さ);
    assert_eq!(配置.幅, 期待幅);

    let 字形群 = 束::字形を評価する(&読込).unwrap();
    assert!(近い(
        期待幅,
        字形群[&(0, b'A')].幅 as i32
    ));
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert!(点描群[&(0, b'A')].黒画素数() > 0);
    let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&pdfデータ);
    assert!(内容.contains("/Subtype /Type3"));
    assert!(内容.contains("0 0 0 rg"));
    assert!(内容.contains("(A) Tj"));
}

#[test]
fn 設計寸法がないmfからはtfmを作らない() {
    let mut 読み込み =
        |_: &str| -> knutex::結果<String> { Err(knutex::エラー::新規("inputは使いません")) };
    let 失敗 = mf::メトリックを書き出す(単純字体, &mut 読み込み, BTreeSet::from(['A']))
        .unwrap_err();
    assert!(失敗.説明.contains("designsize"), "{失敗}");
}

fn cmr10のtfm(必要字形: BTreeSet<char>) -> mf::字体出力 {
    let plain = std::str::from_utf8(include_bytes!("../upstream/knuth/lib/plain.mf")).unwrap();
    let job = r#"
mode_def knutex_preview =
 proofing:=0; fontmaking:=1; tracingtitles:=0;
 pixels_per_inch:=600; blacker:=0; fillin:=0; o_correction:=1;
enddef;
mode:=knutex_preview; mag:=1;
input cmr10
"#;
    let 入力 = format!("{plain}\n{job}");
    let mut 読み込み = |名前: &str| -> knutex::結果<String> {
        let 基底 = 名前.strip_suffix(".mf").unwrap_or(名前);
        if 基底 == "plain" {
            return Ok(plain.to_owned());
        }
        std::fs::read_to_string(format!("upstream/cm/mf/{基底}.mf"))
            .map_err(|失敗| knutex::エラー::新規(失敗.to_string()))
    };
    mf::メトリックを書き出す(&入力, &mut 読み込み, 必要字形).unwrap()
}

#[test]
#[ignore = "重い: CMR10のAをMFからTFM・TeX・PDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10の文字エーから作ったtfmをtexとpdfへ渡す() {
    let 出力 = cmr10のtfm(BTreeSet::from(['A']));
    assert_eq!(出力.設計寸法, 655360);
    let 生成 = 字幅::フォント::読み込む("cmr10".into(), &出力.tfm).unwrap();
    let 参照 = 字幅::フォント::読み込む(
        "cmr10".into(),
        include_bytes!("../upstream/cm/cmr10.tfm"),
    )
    .unwrap();
    let 得た = 生成.字形寸法を得る('A').unwrap();
    let 期待 = 参照.字形寸法を得る('A').unwrap();
    assert!(近い(得た.幅, 期待.幅), "幅 {} と {}", 得た.幅, 期待.幅);
    assert!(近い(得た.高さ, 期待.高さ));
    assert!(近い(得た.深さ, 期待.深さ));
    assert!(近い(得た.幅, 出力.字形群[&'A'].幅 as i32));

    let テキスト = "\\font\\cm=cmr10\\cm\\shipout\\hbox{A}\\end";
    let 文書 = 処理::組版する(テキスト, |_| Ok(出力.tfm.clone())).unwrap();
    assert_eq!(文書.ページ群[0].幅, 得た.幅);

    let 字形 = BTreeMap::from([
        (
            "plain.mf".to_owned(),
            include_bytes!("../upstream/knuth/lib/plain.mf").to_vec(),
        ),
        (
            "cmr10.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/cmr10.mf").to_vec(),
        ),
        (
            "cmbase.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/cmbase.mf").to_vec(),
        ),
        (
            "roman.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/roman.mf").to_vec(),
        ),
        (
            "romanu.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/romanu.mf").to_vec(),
        ),
    ]);
    let バイト列 = 束::作る(
        &文書,
        テキスト,
        &字形,
        束::設定 {
            解像度: 600,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 版面 = 束::版面を読む(&読込).unwrap();
    let 配置 = &版面.ページ群[0].文字群[0];
    assert_eq!((配置.字体, 配置.文字), (0, b'A'));
    assert_eq!(配置.幅, 得た.幅);
    let 字形群 = 束::字形を評価する(&読込).unwrap();
    assert!(近い(得た.幅, 字形群[&(0, b'A')].幅 as i32));
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert!(点描群[&(0, b'A')].黒画素数() > 80);
    let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    assert!(String::from_utf8_lossy(&pdfデータ).contains("(A) Tj"));
}

#[test]
#[ignore = "重い: CMR10の複数字形をMFからTFM・TeX・DVI・PDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10の複数字形から作ったtfmをtexとpdfへ渡す() {
    let 文字群 = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
    let 出力 = cmr10のtfm(文字群.into_iter().collect());
    assert_eq!(出力.設計寸法, 655360);
    let 生成 = 字幅::フォント::読み込む("cmr10".into(), &出力.tfm).unwrap();
    let 参照 = 字幅::フォント::読み込む(
        "cmr10".into(),
        include_bytes!("../upstream/cm/cmr10.tfm"),
    )
    .unwrap();
    for 文字 in 文字群 {
        let 得た = 生成.字形寸法を得る(文字).unwrap();
        let 期待 = 参照.字形寸法を得る(文字).unwrap();
        assert!(
            近い(得た.幅, 期待.幅) && 近い(得た.高さ, 期待.高さ) && 近い(得た.深さ, 期待.深さ),
            "{文字}: 得た {得た:?} 期待 {期待:?}"
        );
    }

    let 本文: String = 文字群.iter().collect();
    let テキスト = format!("\\font\\cm=cmr10\\cm\\shipout\\hbox{{{本文}}}\\end");
    let 文書 = 処理::組版する(&テキスト, |_| Ok(出力.tfm.clone())).unwrap();

    // DVI の文字位置は TFM の字幅の累積になる。
    let dvi = 出力::版面を書き出す(&文書).unwrap();
    let 版面文書 = 版面::読み込む(&dvi, |定義| {
        字幅::フォント::読み込む(定義.名前.clone(), &出力.tfm)
    })
    .unwrap();
    let 配置群 = &版面文書.ページ群[0].文字群;
    assert_eq!(配置群.len(), 文字群.len());
    assert_eq!(
        配置群.iter().map(|配置| 配置.文字).collect::<Vec<_>>(),
        文字群.map(|文字| 文字 as u8)
    );
    let mut 横位置 = 0;
    for 配置 in 配置群 {
        assert_eq!(配置.位置.x, 横位置);
        横位置 += 配置.幅;
    }
    assert_eq!(文書.ページ群[0].幅, 横位置);

    // PDF の Tm を DVI の文字位置と機械照合する（ここでは仮字形の位置だけを見る）。
    let pdfデータ = pdf::書き出す(&版面文書).unwrap();
    let pdf配置群 = pdfの文字配置(&pdfデータ);
    assert_eq!(pdf配置群.len(), 配置群.len());
    for (pdf配置, dvi配置) in pdf配置群.iter().zip(配置群) {
        assert_eq!(pdf配置.文字, dvi配置.文字);
        let x = 72.0 + f64::from(dvi配置.位置.x) / 65536.0 * (72.0 / 72.27);
        let y = 841.8898 - (72.0 + f64::from(dvi配置.位置.y) / 65536.0 * (72.0 / 72.27));
        assert_eq!(pdf配置.x, x as f32);
        assert_eq!(pdf配置.y, y as f32);
    }
}

#[test]
fn mfの合字とカーニングとfontdimenをtfmへ書く() {
    let 出力 = メトリック字体のtfm();
    let フォント = 字幅::フォント::読み込む("metric".into(), &出力.tfm).unwrap();
    let カーン = |a: u8, b: u8| match フォント.命令を得る(Some(a), Some(b)).unwrap() {
        Some(字幅::TFM命令::カーン(量)) => 量,
        other => panic!("{a} {b}: {other:?}"),
    };
    // A+B は合字 C になり、A+C・B+C はカーンする。
    assert_eq!(
        フォント.命令を得る(Some(b'A'), Some(b'B')).unwrap(),
        Some(字幅::TFM命令::合字 {
            operation: 0,
            replacement: b'C'
        })
    );
    assert!(近い(カーン(b'A', b'C'), -65536), "{}", カーン(b'A', b'C'));
    assert!(近い(カーン(b'B', b'C'), 2 * 65536));
    assert_eq!(フォント.命令を得る(Some(b'A'), Some(b'D')).unwrap(), None);
    // ||: の左境界プログラムは境界文字からの組版でだけ使われる。
    assert!(近い(
        match フォント.命令を得る(None, Some(b'B')).unwrap() {
            Some(字幅::TFM命令::カーン(量)) => 量,
            other => panic!("{other:?}"),
        },
        4 * 65536
    ));
    assert!(近い(フォント.パラメータ(2), 3 * 65536));
    assert!(近い(フォント.パラメータ(3), 65536));
    assert!(近い(フォント.パラメータ(4), 65536));
    assert!(近い(フォント.パラメータ(7), 2 * 65536));

    // headerbyte 9: 72,105 と、boundarychar による右境界の前置きを見る。
    assert_eq!(&フォント.ヘッダ()[2][..2], &[72, 105]);
    let (_, 合字, _, パラメータ) = 欄(&出力.tfm);
    assert_eq!(&合字[0][..2], &[255, 200]);
    assert_eq!(パラメータ.len(), 7);
}

#[test]
fn mfの合字とカーニングをtexが適用する() {
    let 出力 = メトリック字体のtfm();
    let 組版する = |本文: &str| {
        処理::組版する(
            &format!("\\font\\a=metric\\a\\shipout\\hbox{{{本文}}}\\end"),
            |_| Ok(出力.tfm.clone()),
        )
        .unwrap()
    };
    fn 集める(節群: &[処理::ノード], 出: &mut Vec<処理::ノード>) {
        for 節 in 節群 {
            match 節 {
                処理::ノード::箱(箱) => 集める(&箱.節群, 出),
                _ => 出.push(節.clone()),
            }
        }
    }
    let 合字 = 組版する("AB");
    let mut 節群 = Vec::new();
    集める(&合字.ページ群[0].節群, &mut 節群);
    assert!(
        節群.iter().any(|節| matches!(節, 処理::ノード::合字 { 字形, .. } if 字形.文字 == b'C')),
        "AB が C へ合字されていません: {節群:?}"
    );

    let カーン = 組版する("AC");
    let mut 節群 = Vec::new();
    集める(&カーン.ページ群[0].節群, &mut 節群);
    assert!(
        節群.iter().any(|節| matches!(節, 処理::ノード::カーン { 量, 明示: false } if 近い(*量, -65536))),
        "AC のカーンがありません: {節群:?}"
    );
}

#[test]
fn 同梱cmr10の合字とカーニングとfontdimenが参照tfmと一致する() {
    let plain = std::str::from_utf8(include_bytes!("../upstream/knuth/lib/plain.mf")).unwrap();
    let job = r#"
mode_def knutex_preview =
 proofing:=0; fontmaking:=1; tracingtitles:=0;
 pixels_per_inch:=600; blacker:=0; fillin:=0; o_correction:=1;
enddef;
mode:=knutex_preview; mag:=1;
input cmr10
"#;
    let 入力 = format!("{plain}\n{job}");
    // 字形の本体は評価しないので、文字を定義するファイルは空でよく、
    // 合字表を持つファイルだけを渡す。
    let 実ファイル = ["cmr10", "cmbase", "roman", "accent", "romlig", "comlig"];
    let mut 読み込み = |名前: &str| -> knutex::結果<String> {
        let 基底 = 名前.strip_suffix(".mf").unwrap_or(名前);
        if 基底 == "plain" {
            return Ok(plain.to_owned());
        }
        if 実ファイル.contains(&基底) {
            return std::fs::read_to_string(format!("upstream/cm/mf/{基底}.mf"))
                .map_err(|失敗| knutex::エラー::新規(失敗.to_string()));
        }
        Ok(String::new())
    };
    let 出力 = mf::メトリック資料を書き出す(&入力, &mut 読み込み).unwrap();
    let (ヘッダ, 合字, カーン, パラメータ) = 欄(&出力.tfm);
    let (参照ヘッダ, 参照合字, 参照カーン, 参照パラメータ) =
        欄(include_bytes!("../upstream/cm/cmr10.tfm"));
    // 検査値は字形の本体を評価しないため一致しない。設計寸法は同じ。
    assert_eq!(ヘッダ[1], 参照ヘッダ[1], "設計寸法");
    assert_eq!(合字, 参照合字, "lig/kern表");
    assert_eq!(カーン, 参照カーン, "kern表");
    assert_eq!(パラメータ, 参照パラメータ, "fontdimen");
}

#[test]
fn mfのskiptoとローカルラベルをtfmへ書く() {
    let 入力 = r#"
designsize:=10pt;
beginchar("B", 5pt, 7pt, 0pt); endchar;
beginchar("C", 4pt, 7pt, 0pt); endchar;
beginchar("D", 6pt, 7pt, 0pt); endchar;
beginchar("E", 6pt, 7pt, 0pt); endchar;
beginchar("F", 6pt, 7pt, 0pt); endchar;
beginchar("Z", 6pt, 7pt, 0pt); endchar;
ligtable "D": "B" kern 1pt, skipto 1;
ligtable "Z": "C" kern 3pt, 1:: "E" =: "F";
"#;
    let mut 読み込み =
        |_: &str| -> knutex::結果<String> { Err(knutex::エラー::新規("inputは使いません")) };
    let 出力 = mf::メトリック資料を書き出す(入力, &mut 読み込み).unwrap();
    let フォント = 字幅::フォント::読み込む("skip".into(), &出力.tfm).unwrap();
    let 命令 = |a: u8, b: u8| フォント.命令を得る(Some(a), Some(b)).unwrap();
    assert!(matches!(命令(b'D', b'B'), Some(字幅::TFM命令::カーン(量)) if 近い(量, 65536)));
    // D+C は skipto で C の段を飛ばすのでカーンにならない。
    assert_eq!(命令(b'D', b'C'), None);
    // D+E は飛ばした先の合字に届く。
    assert_eq!(
        命令(b'D', b'E'),
        Some(字幅::TFM命令::合字 {
            operation: 0,
            replacement: b'F'
        })
    );
    // ラベルの付いた Z のプログラムは C のカーンから始まる。
    assert!(matches!(命令(b'Z', b'C'), Some(字幅::TFM命令::カーン(量)) if 近い(量, 3 * 65536)));
}

fn 字体のtfm(元: &str, 文字群: &[char]) -> mf::字体出力 {
    let 入力 = format!("designsize:=10pt;\n{元}");
    let mut 読み込み =
        |_: &str| -> knutex::結果<String> { Err(knutex::エラー::新規("inputは使いません")) };
    mf::メトリックを書き出す(&入力, &mut 読み込み, 文字群.iter().copied().collect()).unwrap()
}

#[test]
fn mfのtfmで複数文字と複数字体を配置しdviとpdfの位置を照合する() {
    let 一次 = 字体のtfm(単純字体, &['A', 'V', 'H', 'O']);
    let 二次 = 字体のtfm(二次字体, &['B', 'W', 'X']);
    let tfm群 = BTreeMap::from([
        ("simple".to_owned(), 一次.tfm.clone()),
        ("simple2".to_owned(), 二次.tfm.clone()),
    ]);
    let テキスト =
        "\\font\\a=simple\\font\\b=simple2\\a\\shipout\\hbox{AVHO\\b BWX}\\end";
    let 文書 = 処理::組版する(テキスト, |名前| Ok(tfm群[名前].clone())).unwrap();

    let dvi = 出力::版面を書き出す(&文書).unwrap();
    let 版面文書 = 版面::読み込む(&dvi, |定義| {
        字幅::フォント::読み込む(定義.名前.clone(), &tfm群[&定義.名前])
    })
    .unwrap();
    assert_eq!(版面文書.字体群.len(), 2, "DVIの全字体を読む");
    let 配置群 = &版面文書.ページ群[0].文字群;
    let 文字列: String = 配置群.iter().map(|配置| 配置.文字 as char).collect();
    assert_eq!(文字列, "AVHOBWX");
    assert_eq!(
        配置群.iter().map(|配置| 配置.字体).collect::<Vec<_>>(),
        [0, 0, 0, 0, 1, 1, 1],
        "字体の切替"
    );
    let フォント群: BTreeMap<u32, 字幅::フォント> = 版面文書
        .字体群
        .iter()
        .map(|(番号, 定義)| {
            (
                *番号,
                字幅::フォント::読み込む(定義.名前.clone(), &tfm群[&定義.名前]).unwrap(),
            )
        })
        .collect();
    let mut 横位置 = 0;
    for 配置 in 配置群 {
        let 寸法 = フォント群[&配置.字体]
            .字形寸法を得る(char::from(配置.文字))
            .unwrap();
        assert_eq!(配置.幅, 寸法.幅, "{}", 配置.文字 as char);
        assert_eq!(配置.位置.x, 横位置, "{}", 配置.文字 as char);
        assert_eq!(配置.位置.y, 文書.ページ群[0].高さ);
        横位置 += 寸法.幅;
    }
    assert_eq!(文書.ページ群[0].幅, 横位置);

    // 同じ版面を束にしてMFの実字形をPDFへ出し、DVIの文字位置と機械照合する。
    let 字形 = BTreeMap::from([
        ("simple.mf".to_owned(), 単純字体.as_bytes().to_vec()),
        ("simple2.mf".to_owned(), 二次字体.as_bytes().to_vec()),
        ("plain.mf".to_owned(), 基礎.as_bytes().to_vec()),
    ]);
    let バイト列 = 束::作る(
        &文書,
        テキスト,
        &字形,
        束::設定 {
            解像度: 72,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 束版面 = 束::版面を読む(&読込).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    let pdfデータ = pdf::実字形で書き出す(&束版面, &点描群).unwrap();
    let pdf内容 = String::from_utf8_lossy(&pdfデータ);
    assert_eq!(
        pdf内容.matches("/Subtype /Type3").count(),
        2,
        "PDFの全字体がType3になる"
    );
    let pdf配置群 = pdfの文字配置(&pdfデータ);
    assert_eq!(pdf配置群.len(), 配置群.len());
    for (pdf配置, dvi配置) in pdf配置群.iter().zip(配置群) {
        assert_eq!((pdf配置.字体, pdf配置.文字), (dvi配置.字体, dvi配置.文字));
        // PDFの座標は、1インチ原点・TeX ptからbp・A4上端からの反転。
        let x = 72.0 + f64::from(dvi配置.位置.x) / 65536.0 * (72.0 / 72.27);
        let y = 841.8898 - (72.0 + f64::from(dvi配置.位置.y) / 65536.0 * (72.0 / 72.27));
        assert_eq!(pdf配置.x, x as f32, "{} のx", dvi配置.文字 as char);
        assert_eq!(pdf配置.y, y as f32, "{} のy", dvi配置.文字 as char);
    }
}

#[derive(Debug, PartialEq)]
struct Pdf配置 {
    字体: u32,
    文字: u8,
    x: f32,
    y: f32,
}

/// PDFの内容ストリームから、Tf・Tm・Tjの並びを読んで文字の絶対配置を取り出す。
fn pdfの文字配置(pdf: &[u8]) -> Vec<Pdf配置> {
    let 内容 = String::from_utf8_lossy(pdf);
    let mut 字体 = 0;
    let mut 位置 = None;
    let mut 出 = Vec::new();
    for 行 in 内容.lines() {
        let 行 = 行.trim();
        if let Some(残り) = 行.strip_suffix(" Tf") {
            let 名前 = 残り.split_whitespace().next().unwrap();
            字体 = 名前.strip_prefix("/F").unwrap().parse().unwrap();
        } else if let Some(残り) = 行.strip_suffix(" Tm") {
            let 値: Vec<f32> = 残り
                .split_whitespace()
                .map(|値| 値.parse().unwrap())
                .collect();
            assert_eq!(値.len(), 6, "{行}");
            assert_eq!(値[..4], [1.0, 0.0, 0.0, 1.0], "{行}");
            位置 = Some((値[4], 値[5]));
        } else if let Some(残り) = 行.strip_suffix(" Tj") {
            let 本文 = 残り
                .strip_prefix('(')
                .and_then(|残り| 残り.strip_suffix(')'))
                .unwrap();
            assert_eq!(本文.len(), 1, "{行}");
            let (x, y) = 位置.take().expect("Tmの後にTjがある");
            出.push(Pdf配置 {
                字体,
                文字: 本文.as_bytes()[0],
                x,
                y,
            });
        }
    }
    出
}
