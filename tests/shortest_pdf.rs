//! The shortest one-character dvitar -> PDF path, using examples/circle.*.
use knutex::{pdf, 処理, 束};
use std::collections::BTreeMap;

const TFM: &[u8] = include_bytes!("../examples/circle.tfm");
const TEX: &str = include_str!("../examples/circle.tex");
const MF: &str = include_str!("../examples/circle.mf");
const PLAIN: &str = include_str!("../examples/plain.mf");

#[test]
fn 一文字の円字形をpdfにする() {
    let 文書 = 処理::組版する(TEX, |_| Ok(TFM.to_vec())).unwrap();
    let 字形 = BTreeMap::from([
        ("circle.mf".to_owned(), MF.as_bytes().to_vec()),
        ("plain.mf".to_owned(), PLAIN.as_bytes().to_vec()),
    ]);
    let 設定 = 束::設定 {
        解像度: 150,
        欠落を許す: false,
    };
    let 束 = 束::作る(&文書, TEX, &字形, 設定).unwrap();
    let 読込 = 束::検証して読む(&束).unwrap();
    let 版面 = 束::版面を読む(&読込).unwrap();
    assert_eq!(版面.ページ群.len(), 1);
    assert_eq!(版面.ページ群[0].文字群.len(), 1);
    assert_eq!(版面.ページ群[0].文字群[0].文字, b'O');

    let 点描群 = 束::字形を点描する(&読込).unwrap();
    assert_eq!(点描群.len(), 1);
    let pdf = pdf::実字形で書き出す(&版面, &点描群).unwrap();
    let 文字列 = String::from_utf8_lossy(&pdf);
    assert!(文字列.starts_with("%PDF-1.7"));
    assert!(文字列.contains("(O) Tj"));
    assert!(文字列.contains("0 0 0 rg"));
    assert_eq!(文字列.matches("/Type /Page\n").count(), 1);
}
