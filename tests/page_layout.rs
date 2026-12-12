//! dvitar内のDVIを読み、TFMの字幅で文字位置を復元する。
use knutex::{エラー, 処理, 出力, 字幅::フォント, 版面};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");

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

#[test]
fn カーンの後の文字位置を字幅から復元する() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{AV H}\end");
    assert_eq!(文書.ページ群.len(), 1);
    assert_eq!(文書.ページ群[0].文字群.len(), 3);
    assert_eq!(文書.ページ群[0].文字群[0].文字, b'A');
    assert_eq!(
        文書.ページ群[0].文字群[0].位置,
        版面::文字位置 { x: 0, y: 447828 }
    );
    assert_eq!(文書.ページ群[0].文字群[1].文字, b'V');
    // AとVの間のkern -72819がVの直前に効く。
    assert_eq!(文書.ページ群[0].文字群[1].位置.x, 418_702);
    // Vの後は空白218453を経てHが来る。
    assert_eq!(文書.ページ群[0].文字群[2].文字, b'H');
    assert_eq!(文書.ページ群[0].文字群[2].位置.x, 1_128_676);
    assert_eq!(文書.ページ群[0].文字群[2].幅, 491521);
    assert_eq!(文書.字体群[&0].名前, "cmr10");
    assert_eq!(文書.字体群[&0].検査値, 0x4bf16079);
}

#[test]
fn 入れ子の箱のpushとpopを位置へ反映する() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{H\hbox{H}H}\end");
    let 文字群 = &文書.ページ群[0].文字群;
    assert_eq!(
        文字群.iter().map(|文字| 文字.位置.x).collect::<Vec<_>>(),
        [0, 491521, 983042]
    );
    assert!(文字群.iter().all(|文字| 文字.位置.y == 447828));
}

#[test]
fn 複数ページと後方参照を読む() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{AV}\shipout\hbox{H}\end");
    assert_eq!(文書.ページ群.len(), 2);
    assert_eq!(文書.ページ群[0].通し番号, 0);
    assert_eq!(文書.ページ群[0].前ページ, -1);
    assert_eq!(文書.ページ群[1].通し番号, 1);
    assert!(文書.ページ群[1].前ページ > 0);
    assert_eq!(
        文書.ページ群[0]
            .文字群
            .iter()
            .map(|文字| 文字.文字)
            .collect::<Vec<_>>(),
        [b'A', b'V']
    );
    assert_eq!(文書.ページ群[1].文字群[0].文字, b'H');
    assert_eq!(文書.ページ群[1].文字群[0].位置.x, 0);
}

#[test]
fn 切詰めと不正な後書きを拒む() {
    let バイト列 =
        出力::版面を書き出す(&組版する(r"\font\a=cmr10\a\shipout\hbox{AV H}\end")).unwrap();
    for 長さ in 0..バイト列.len() {
        assert!(
            版面::読み込む(&バイト列[..長さ], |定義| {
                Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
            })
            .is_err(),
            "先頭{長さ}バイトで読めてしまいました"
        );
    }
    let mut 不正 = バイト列.clone();
    let 後書き終端 = 不正.iter().rposition(|&値| 値 == 249).unwrap();
    不正[後書き終端 + 5] = 3;
    assert!(
        版面::読み込む(&不正, |定義| {
            Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
        })
        .is_err()
    );
    assert!(版面::読み込む(&バイト列, |_| Err(エラー::新規("TFMなし"))).is_err());
}

fn 字体定義を書く(出力: &mut Vec<u8>) {
    出力.push(246); // fnt_def4
    出力.extend(0_u32.to_be_bytes());
    出力.extend(0x4bf16079_u32.to_be_bytes());
    出力.extend(655360_i32.to_be_bytes()); // 使用寸法
    出力.extend(655360_i32.to_be_bytes()); // 設計寸法
    出力.push(0); // 領域名なし
    出力.push(5);
    出力.extend(b"cmr10");
}

fn 合成dvi(本体: &[u8]) -> Vec<u8> {
    合成dviとスタック(本体, 0)
}

fn 合成dviとスタック(本体: &[u8], 最大スタック: u16) -> Vec<u8> {
    let mut 出力 = vec![247, 2];
    出力.extend(25_400_000_i32.to_be_bytes());
    出力.extend(473_628_672_i32.to_be_bytes());
    出力.extend(1000_i32.to_be_bytes());
    出力.push(0); // 注記なし
    let bop = 出力.len() as i32;
    出力.push(139);
    for _ in 0..10 {
        出力.extend(0_i32.to_be_bytes());
    }
    出力.extend((-1_i32).to_be_bytes());
    字体定義を書く(&mut 出力);
    出力.push(238); // fnt4
    出力.extend(0_u32.to_be_bytes());
    出力.extend_from_slice(本体);
    出力.push(140); // eop
    let post = 出力.len() as i32;
    出力.push(248);
    出力.extend(bop.to_be_bytes());
    出力.extend(25_400_000_i32.to_be_bytes());
    出力.extend(473_628_672_i32.to_be_bytes());
    出力.extend(1000_i32.to_be_bytes());
    出力.extend(0_i32.to_be_bytes()); // 最大縦位置
    出力.extend(0_i32.to_be_bytes()); // 最大横位置
    出力.extend(最大スタック.to_be_bytes());
    出力.extend(1_u16.to_be_bytes()); // ページ数
    字体定義を書く(&mut 出力);
    出力.push(249);
    出力.extend(post.to_be_bytes());
    出力.push(2);
    出力.extend([223; 4]);
    while !出力.len().is_multiple_of(4) {
        出力.push(223);
    }
    出力
}

fn 合成を読む(本体: &[u8]) -> 版面::文書 {
    版面::読み込む(&合成dvi(本体), |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap()
}

#[test]
fn set1からset4の文字番号を読む() {
    let 命令群: [&[u8]; 4] = [
        &[128, 65],
        &[129, 0, 65],
        &[130, 0, 0, 65],
        &[131, 0, 0, 0, 65],
    ];
    for 命令 in 命令群 {
        let 文書 = 合成を読む(命令);
        assert_eq!(文書.ページ群[0].文字群[0].文字, 65);
        assert_eq!(文書.ページ群[0].文字群[0].位置.x, 0);
    }
}

#[test]
fn wとxとyとzを読みpushとpopで六値を復元する() {
    let 本体 = [
        148, 10, // w1 10
        162, 20,  // y1 20
        141, // push
        148, 30, // w1 30
        162, 40,  // y1 40
        142, // pop
        147, // w0（10へ戻る）
        161, // y0（20へ戻る）
        65,  // A
    ];
    let 文書 = 版面::読み込む(&合成dviとスタック(&本体, 1), |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap();
    assert_eq!(
        文書.ページ群[0].文字群[0].位置,
        版面::文字位置 { x: 20, y: 40 }
    );

    let 本体 = [
        153, 5, // x1 5
        167, 7,   // z1 7
        152, // x0
        166, // z0
        65,  // A
    ];
    let 文書 = 合成を読む(&本体);
    assert_eq!(
        文書.ページ群[0].文字群[0].位置,
        版面::文字位置 { x: 10, y: 14 }
    );
}

#[test]
fn putは文字を置くが位置を進めない() {
    let 本体 = [133, 65, 128, 66]; // put1 A, set1 B
    let 文書 = 合成を読む(&本体);
    assert_eq!(
        文書.ページ群[0]
            .文字群
            .iter()
            .map(|文字| (文字.文字, 文字.位置.x))
            .collect::<Vec<_>>(),
        [(b'A', 0), (b'B', 0)]
    );
}

#[test]
fn rightとdownの1から4バイトを読む() {
    let right群: [&[u8]; 4] = [
        &[143, 100, 65],
        &[144, 0, 100, 65],
        &[145, 0, 0, 100, 65],
        &[146, 0, 0, 0, 100, 65],
    ];
    for 命令 in right群 {
        let 文書 = 合成を読む(命令);
        assert_eq!(文書.ページ群[0].文字群[0].位置.x, 100);
    }
    let down群: [&[u8]; 4] = [
        &[157, 100, 65],
        &[158, 0, 100, 65],
        &[159, 0, 0, 100, 65],
        &[160, 0, 0, 0, 100, 65],
    ];
    for 命令 in down群 {
        let 文書 = 合成を読む(命令);
        assert_eq!(文書.ページ群[0].文字群[0].位置.y, 100);
    }
}
