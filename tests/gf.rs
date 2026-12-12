//! GF出力の書き出しと読み戻し。
use knutex::{gf, mf};

const SIMPLE: &str = r#"
beginchar("A", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (0,0) -- (w/2,h) -- (w,0);
draw (w/6,h*0.35) -- (w*5/6,h*0.35);
endchar;

beginchar("H", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (0,0) -- (0,h);
draw (w,0) -- (w,h);
draw (0,h/2) -- (w,h/2);
endchar;
"#;

#[test]
fn 点描をgfへ書いて読み戻す() {
    let 字形群 = mf::読み込む(SIMPLE).unwrap();
    let 設定 = gf::設定 {
        解像度: 72,
        設計寸法: 10 * 65536,
        検査値: 123456,
    };
    let データ = gf::書き出す(&字形群, &設定).unwrap();
    assert_eq!(データ[0], 247);
    let 読込 = gf::読み込む(&データ).unwrap();
    assert_eq!(読込.検査値, 123456);
    assert_eq!(読込.設計寸法, 設定.設計寸法);
    assert_eq!(読込.hppp, (72.0_f64 / 72.27 * 65536.0).round() as i64);
    assert_eq!(読込.文字群.len(), 2);
    for 文字 in ['A', 'H'] {
        let 点 = mf::点描する(&字形群[&文字], 72).unwrap();
        let 画像 = &読込.文字群[&(文字 as u8)];
        // GFのBOCは黒画素の境界を記録する。点描の格子全体から黒画素の範囲を取る。
        let mut 最小列 = usize::MAX;
        let mut 最大列 = 0;
        let mut 最小行 = usize::MAX;
        let mut 最大行 = 0;
        for 行 in 0..点.高さ {
            for 列 in 0..点.幅 {
                if 点.画素を得る(列, 行) {
                    最小列 = 最小列.min(列);
                    最大列 = 最大列.max(列);
                    最小行 = 最小行.min(行);
                    最大行 = 最大行.max(行);
                }
            }
        }
        assert_eq!(
            (画像.幅, 画像.高さ),
            (最大列 - 最小列 + 1, 最大行 - 最小行 + 1),
            "{文字}"
        );
        for 行 in 最小行..=最大行 {
            for 列 in 最小列..=最大列 {
                // 点描は行0が下端、GFの画像は行0が上端。
                assert_eq!(
                    画像.画素を得る(列 - 最小列, 最大行 - 行),
                    点.画素を得る(列, 行),
                    "{文字} ({列},{行})"
                );
            }
        }
    }
}

#[test]
fn 空の字形は書き飛ばす() {
    let 字形群 = mf::読み込む(SIMPLE).unwrap();
    let 設定 = gf::設定 {
        解像度: 72,
        設計寸法: 10 * 65536,
        検査値: 0,
    };
    let データ = gf::書き出す(&字形群, &設定).unwrap();
    let 読込 = gf::読み込む(&データ).unwrap();
    assert!(!読込.文字群.is_empty());
}

#[test]
fn 不正な先頭は拒む() {
    assert!(gf::読み込む(b"not a gf").is_err());
    let 字形群 = mf::読み込む(SIMPLE).unwrap();
    let 設定 = gf::設定 {
        解像度: 0,
        設計寸法: 655360,
        検査値: 0,
    };
    assert!(gf::書き出す(&字形群, &設定).is_err());
}
