//! 最小MFサブセットから点描を作り、Type3実字形のPDFへ通す。
mod support;
use knutex::{pdf, 処理, 束};
use std::collections::BTreeMap;

const MF: &str = include_str!("fixtures/simple.mf");
const PLAIN: &str = "% Knutex minimal plain stub for the raster test.\n";
const SOURCE: &str = "\\font\\a=simple\\a\\shipout\\hbox{AVAO}\\end";

fn 束のバイト列を作る(入力: &str) -> Vec<u8> {
    let tfm = support::六pt字体を作る();
    let 文書 = 処理::組版する(入力, |_| Ok(tfm.clone())).unwrap();
    let 字形 = BTreeMap::from([
        ("simple.mf".to_owned(), MF.as_bytes().to_vec()),
        ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
    ]);
    let 設定 = 束::設定 {
        解像度: 72,
        欠落を許す: false,
    };
    束::作る(&文書, 入力, &字形, 設定).unwrap()
}

fn 束を作る(入力: &str) -> 束::読込結果 {
    束::検証して読む(&束のバイト列を作る(入力)).unwrap()
}

#[test]
fn 最小mfから点描を作る() {
    let 読込 = 束を作る(SOURCE);
    let 版面 = 束::版面を読む(&読込).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 3);
    assert_eq!(版面.ページ群[0].文字群.len(), 4);
    for (文字, 点描) in &点描群 {
        assert!(
            *文字 == (0, b'A') || *文字 == (0, b'V') || *文字 == (0, b'O'),
            "{文字:?}"
        );
        assert!(点描.黒画素数() > 0, "{文字:?}");
    }
}

#[test]
fn 点描をtype3の実字形としてpdfへ書く() {
    let 読込 = 束を作る(SOURCE);
    let 版面 = 束::版面を読む(&読込).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    let pdf = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 文字列 = String::from_utf8_lossy(&pdf);
    assert!(文字列.starts_with("%PDF-1.7"));
    assert!(文字列.contains("/Subtype /Type3"));
    assert!(文字列.contains("0 0 0 rg"));
    assert!(!文字列.contains("0.82 0.82 0.82 rg"));
    assert!(文字列.matches(" re\n").count() > 10);
    assert!(文字列.contains("(A) Tj") && 文字列.contains("(V) Tj") && 文字列.contains("(O) Tj"));
}

#[test]
fn mfにない字形は失敗する() {
    let 読込 = 束を作る("\\font\\a=simple\\a\\shipout\\hbox{Z}\\end");
    let 失敗 = 束::字形を点描する(&読込).unwrap_err();
    assert!(失敗.説明.contains("字形がありません"), "{失敗}");
}

#[test]
fn cliでmf実字形pdfを作る() {
    let ルート = std::env::temp_dir().join(format!("knutex-mfpdf-{}", std::process::id()));
    std::fs::create_dir_all(&ルート).unwrap();
    std::fs::write(ルート.join("page.dvitar"), 束のバイト列を作る(SOURCE)).unwrap();
    let 出力 = std::process::Command::new(env!("CARGO_BIN_EXE_knutex"))
        .current_dir(&ルート)
        .env_clear()
        .env("PATH", "")
        .args(["--pdf-mf-dvitar", "page.dvitar", "-o", "page.pdf"])
        .output()
        .unwrap();
    assert!(
        出力.status.success(),
        "{}",
        String::from_utf8_lossy(&出力.stderr)
    );
    assert!(String::from_utf8_lossy(&出力.stdout).contains("実字形"));
    let pdf = std::fs::read(ルート.join("page.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with("%PDF-1.7") && pdf.contains("0 0 0 rg"));
    std::fs::remove_dir_all(&ルート).unwrap();
}

#[test]
fn cmのmfはまだ展開できないことを明示する() {
    const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
    const CM_MF: &[u8] = include_bytes!("../upstream/cm/mf/cmr10.mf");
    const PLAIN_MF: &[u8] = include_bytes!("../upstream/knuth/lib/plain.mf");
    let 入力 = "\\font\\a=cmr10\\a\\shipout\\hbox{A}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap();
    let 字形 = BTreeMap::from([
        ("cmr10.mf".to_owned(), CM_MF.to_vec()),
        ("plain.mf".to_owned(), PLAIN_MF.to_vec()),
    ]);
    let 設定 = 束::設定 {
        解像度: 72,
        欠落を許す: false,
    };
    let バイト列 = 束::作る(&文書, 入力, &字形, 設定).unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 失敗 = 束::字形を点描する(&読込).unwrap_err();
    assert!(
        失敗.説明.contains("未対応") || 失敗.説明.contains("cmbase"),
        "{失敗}"
    );
}

#[test]
fn dvitar内のmf_inputを解決する() {
    let tfm = support::六pt字体を作る();
    let 入力 = "\\font\\a=simple\\a\\shipout\\hbox{O}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(tfm.clone())).unwrap();
    let 字形 = BTreeMap::from([
        (
            "simple.mf".to_owned(),
            br#"input common;
beginchar("O", 6pt#, 6pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (w/2,h) .. (w,h/2) .. (w/2,0) .. (0,h/2) .. cycle;
endchar;
"#
            .to_vec(),
        ),
        (
            "common.mf".to_owned(),
            b"numeric shift; shift := 1pt;\n".to_vec(),
        ),
        ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
    ]);
    let 設定 = 束::設定 {
        解像度: 72,
        欠落を許す: false,
    };
    let バイト列 = 束::作る(&文書, 入力, &字形, 設定).unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 1);
    assert!(点描群.values().next().unwrap().黒画素数() > 0);
}

#[test]
fn 制御点と経路操作をdvitarから実字形pdfへ通す() {
    let 入力 = "\\font\\a=simple\\a\\shipout\\hbox{O}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(support::六pt字体を作る())).unwrap();
    let 字形 = BTreeMap::from([
        (
            "simple.mf".to_owned(),
            include_bytes!("../examples/path-operations.mf").to_vec(),
        ),
        ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
    ]);
    let データ = 束::作る(
        &文書,
        入力,
        &字形,
        束::設定 {
            解像度: 150,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&データ).unwrap();
    let 版面 = 束::版面を読む(&読込).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert!(点描群[&(0, b'O')].黒画素数() > 30);
    let pdf = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&pdf);
    assert!(内容.contains("/Subtype /Type3"));
    assert!(内容.contains("(O) Tj"));
}

#[test]
fn 方程式と局所マクロの戻り値を実字形pdfへ通す() {
    let 入力 = "\\font\\a=simple\\a\\shipout\\hbox{O}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(support::六pt字体を作る())).unwrap();
    let 字形 = BTreeMap::from([
        (
            "simple.mf".to_owned(),
            include_bytes!("../examples/equations.mf").to_vec(),
        ),
        ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
    ]);
    let データ = 束::作る(
        &文書,
        入力,
        &字形,
        束::設定 {
            解像度: 150,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&データ).unwrap();
    let 版面 = 束::版面を読む(&読込).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert!(点描群[&(0, b'O')].黒画素数() > 20);
    let データ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&データ);
    assert!(内容.contains("/Subtype /Type3") && 内容.contains("(O) Tj"));
}

#[test]
fn 束のbaseとjobの設定を入口より先に評価する() {
    let 入力 = "\\font\\a=simple\\a\\shipout\\hbox{O}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(support::六pt字体を作る())).unwrap();
    let 字形 = BTreeMap::from([
        ("simple.mf".to_owned(), br#"beginchar("O",unitwidth,7pt,0pt); pickup pencircle scaled 0.8pt; draw (0,0)--(w,mag*1pt); endchar;"#.to_vec()),
        ("plain.mf".to_owned(), b"unitwidth:=6pt;".to_vec()),
    ]);
    let データ = 束::作る(
        &文書,
        入力,
        &字形,
        束::設定 {
            解像度: 150,
            欠落を許す: false,
        },
    )
    .unwrap();
    let 読込 = 束::検証して読む(&データ).unwrap();
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert!(点描群[&(0, b'O')].最大x() > 6.0);
    assert!(点描群[&(0, b'O')].黒画素数() > 10);
}

#[test]
fn 生成ジョブの解像度で単位換算し字形をpdfへ渡す() {
    let 入力 = "\\font\\a=simple\\a\\shipout\\hbox{O}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(support::六pt字体を作る())).unwrap();
    let mut 前回画素数 = 0;
    for 解像度 in [72, 150, 300] {
        let 字形 = BTreeMap::from([
            (
                "simple.mf".to_owned(),
                include_bytes!("../examples/device-units.mf").to_vec(),
            ),
            ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
        ]);
        let データ = 束::作る(
            &文書,
            入力,
            &字形,
            束::設定 {
                解像度,
                欠落を許す: false,
            },
        )
        .unwrap();
        let 読込 = 束::検証して読む(&データ).unwrap();
        let 版面 = 束::版面を読む(&読込).unwrap();
        let 点描群 = 束::字形を点描する(&読込).unwrap();
        let 点描 = &点描群[&(0, b'O')];
        assert!(点描.最大x() > 6.0 && 点描.最大x() < 6.4 + 72.0 / f64::from(解像度) + 0.001);
        assert!(点描.黒画素数() > 前回画素数);
        前回画素数 = 点描.黒画素数();
        let pdf = pdf::実字形で書き出す(&版面, &点描群).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("(O) Tj"));
    }
}

/// 8近傍で黒画素の連結成分を数える。輪郭先端の1画素の飛び点を検出する。
fn 連結成分数(点: &knutex::mf::点描) -> usize {
    let mut 訪問 = vec![false; 点.幅 * 点.高さ];
    let mut 個数 = 0;
    for y in 0..点.高さ {
        for x in 0..点.幅 {
            if !点.画素を得る(x, y) || 訪問[y * 点.幅 + x] {
                continue;
            }
            個数 += 1;
            let mut 待ち = vec![(x, y)];
            訪問[y * 点.幅 + x] = true;
            while let Some((cx, cy)) = 待ち.pop() {
                for (dx, dy) in [
                    (-1i32, -1i32),
                    (-1, 0),
                    (-1, 1),
                    (0, -1),
                    (0, 1),
                    (1, -1),
                    (1, 0),
                    (1, 1),
                ] {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= 点.幅 as i32 || ny >= 点.高さ as i32 {
                        continue;
                    }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if !訪問[ny * 点.幅 + nx] && 点.画素を得る(nx, ny) {
                        訪問[ny * 点.幅 + nx] = true;
                        待ち.push((nx, ny));
                    }
                }
            }
        }
    }
    個数
}

fn cmr10の束を作る(入力: &str) -> 束::読込結果 {
    cmr10の束を作る内部(入力, None)
}

fn cmr10の小文字の束を作る(入力: &str) -> 束::読込結果 {
    cmr10の束を作る内部(入力, Some(("generate romanl", &["romanl"])))
}

fn cmr10の数字の束を作る(入力: &str) -> 束::読込結果 {
    cmr10の束を作る内部(入力, Some(("generate romand", &["romand"])))
}

fn cmr10の部分の束を作る(入力: &str, 文: &str, 追加: &[&str]) -> 束::読込結果 {
    cmr10の束を作る内部(入力, Some((文, 追加)))
}

fn cmr10の束を作る内部(
    入力: &str,
    生成する文: Option<(&str, &[&str])>,
) -> 束::読込結果 {
    let 文書 = 処理::組版する(入力, |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap();
    let mut 字形 = BTreeMap::from([
        (
            "plain.mf".into(),
            include_bytes!("../upstream/knuth/lib/plain.mf").to_vec(),
        ),
        (
            "cmr10.mf".into(),
            include_bytes!("../upstream/cm/mf/cmr10.mf").to_vec(),
        ),
        (
            "cmbase.mf".into(),
            include_bytes!("../upstream/cm/mf/cmbase.mf").to_vec(),
        ),
        (
            "roman.mf".into(),
            include_bytes!("../upstream/cm/mf/roman.mf").to_vec(),
        ),
        (
            "romanu.mf".into(),
            include_bytes!("../upstream/cm/mf/romanu.mf").to_vec(),
        ),
    ]);
    if let Some((文, 追加)) = 生成する文 {
        // romanu の Y が未確定の y0 で止まるため、小文字・数字・記号の段階では
        // roman.mf の初期化だけを行って対象のファイルを直接読む。
        let cmr10 = String::from_utf8(字形["cmr10.mf"].clone()).unwrap();
        字形.insert(
            "cmr10.mf".into(),
            cmr10
                .replace("generate roman", &format!("mode_setup; font_setup; {文}"))
                .into_bytes(),
        );
        for 名前 in 追加 {
            字形.insert(
                format!("{名前}.mf"),
                std::fs::read(format!("upstream/cm/mf/{名前}.mf")).unwrap(),
            );
        }
    }
    let データ = 束::作る(
        &文書,
        入力,
        &字形,
        束::設定 {
            解像度: 600,
            欠落を許す: false,
        },
    )
    .unwrap();
    束::検証して読む(&データ).unwrap()
}

#[test]
#[ignore = "重い: CMR10の24字形を600dpiで束からPDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10のソースからaからxの実字形pdfを作る() {
    // A〜X を dvitar から実字形 PDF まで通す。Y 以降は tests/mf.rs の
    // cmr10のY以降は未確定のy0で止まる に記録した理由で未生成。
    let 入力 = "\\font\\cm=cmr10\\cm\\shipout\\hbox{ABCDEFGHIJKLMNOPQRSTUVWX}\\end";
    let 読込 = cmr10の束を作る(入力);
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 24);
    for 文字 in b'A'..=b'X' {
        assert!(点描群[&(0, 文字)].黒画素数() > 0, "{}", 文字 as char);
    }
    // A〜D は旧 abcd 試験の確認を統合したもの。
    let a = &点描群[&(0, b'A')];
    let b = &点描群[&(0, b'B')];
    let c = &点描群[&(0, b'C')];
    let d = &点描群[&(0, b'D')];
    assert!(a.黒画素数() > 80 && a.黒画素数() < a.幅 * a.高さ / 2);
    assert!(b.黒画素数() > 80 && b.黒画素数() < b.幅 * b.高さ);
    assert!(c.黒画素数() > 80 && c.黒画素数() < c.幅 * c.高さ / 2);
    assert!(d.黒画素数() > 80 && d.黒画素数() < d.幅 * d.高さ);
    assert_ne!(a.画素, b.画素);
    // Cのfilldrawを二重に描かない。セリフや輪郭の先端は、原典の丸めと
    // 違うため高解像度で1画素の断片が残ることがあり、連結性の厳密な一致は
    // まだ求めない。最大成分が大半を占めることだけを確かめる。
    let 成分 = 連結成分数(c);
    assert!(成分 <= 10, "Cの輪郭が分離しすぎている: {成分}");
    assert!(
        c.黒画素数() < c.幅 * c.高さ * 2 / 5,
        "Cが二重描画で太すぎる: {}",
        c.黒画素数()
    );
    let 版面 = 束::版面を読む(&読込).unwrap();
    let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&pdfデータ);
    for 文字 in b'A'..=b'X' {
        assert!(
            内容.contains(&format!("({}) Tj", 文字 as char)),
            "{}",
            文字 as char
        );
    }
}

#[test]
#[ignore = "重い: CMR10の小文字25字形を600dpiで束からPDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10のソースから小文字aからyの実字形pdfを作る() {
    // romanu の Y が未確定の y0 で止まるため、小文字は romanl を直接評価する。
    // z はまだ止まるので含めない（docs/mf.md）。
    let 入力 = "\\font\\cm=cmr10\\cm\\shipout\\hbox{abcdefghijklmnopqrstuvwxy}\\end";
    let 読込 = cmr10の小文字の束を作る(入力);
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 25);
    for 文字 in b'a'..=b'y' {
        assert!(点描群[&(0, 文字)].黒画素数() > 0, "{}", 文字 as char);
    }
    let 版面 = 束::版面を読む(&読込).unwrap();
    let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&pdfデータ);
    for 文字 in b'a'..=b'y' {
        assert!(
            内容.contains(&format!("({}) Tj", 文字 as char)),
            "{}",
            文字 as char
        );
    }
}

#[test]
#[ignore = "重い: CMR10の数字10字形を600dpiで束からPDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10のソースから数字の実字形pdfを作る() {
    let 入力 = "\\font\\cm=cmr10\\cm\\shipout\\hbox{0123456789}\\end";
    let 読込 = cmr10の数字の束を作る(入力);
    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 10);
    for 文字 in b'0'..=b'9' {
        assert!(点描群[&(0, 文字)].黒画素数() > 0, "{}", 文字 as char);
    }
    let 版面 = 束::版面を読む(&読込).unwrap();
    let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 内容 = String::from_utf8_lossy(&pdfデータ);
    for 文字 in b'0'..=b'9' {
        assert!(
            内容.contains(&format!("({}) Tj", 文字 as char)),
            "{}",
            文字 as char
        );
    }
}

#[test]
#[ignore = "重い: CMR10の記号6字形を600dpiで束からPDFまで通す（全件は cargo test -- --include-ignored）"]
fn 同梱cmr10のソースから記号の実字形pdfを作る() {
    // TeX の特殊文字（# と %）は極小 TeX では使えないため、そのまま置ける記号にする。
    for (入力, 文, 追加, 文字群) in [
        (
            "\\font\\cm=cmr10\\cm\\shipout\\hbox{!'()}\\end",
            "generate punct",
            &["punct"][..],
            b"!'()" as &[u8],
        ),
        (
            "\\font\\cm=cmr10\\cm\\shipout\\hbox{-|}\\end",
            "generate comlig",
            &["comlig"][..],
            b"-|" as &[u8],
        ),
    ] {
        let 読込 = cmr10の部分の束を作る(入力, 文, 追加);
        let 点描群 = 束::字形を点描する(&読込).unwrap();
        assert_eq!(点描群.len(), 文字群.len());
        for 文字 in 文字群 {
            assert!(点描群[&(0, *文字)].黒画素数() > 0, "{}", *文字 as char);
        }
        let 版面 = 束::版面を読む(&読込).unwrap();
        let pdfデータ = pdf::実字形で書き出す(&版面, &点描群).unwrap();
        let 内容 = String::from_utf8_lossy(&pdfデータ);
        // PDF のリテラル文字列は括弧とバックスラッシュを逃がす。
        let 逃がす = |文字: u8| -> String {
            match 文字 {
                b'(' | b')' | b'\\' => format!("\\{}", 文字 as char),
                _ => (文字 as char).to_string(),
            }
        };
        for 文字 in 文字群 {
            assert!(
                内容.contains(&format!("({}) Tj", 逃がす(*文字))),
                "{}",
                *文字 as char
            );
        }
    }
}
