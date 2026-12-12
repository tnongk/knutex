//! dvitarの版面から暫定PDFを作り、構造と配置の手掛かりを確認する。
use knutex::{pdf, 処理, 束, 版面};
use std::collections::BTreeMap;

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const SOURCE: &str = "\\font\\tenrm=cmr10\\tenrm\\shipout\\hbox{AV H}\\end";

fn 束を作る(入力: &str) -> 束::読込結果 {
    let 文書 = 処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap();
    let 字形 = BTreeMap::from([
        (
            "cmr10.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/cmr10.mf").to_vec(),
        ),
        (
            "plain.mf".to_owned(),
            include_bytes!("../upstream/knuth/lib/plain.mf").to_vec(),
        ),
    ]);
    let バイト列 = 束::作る(&文書, 入力, &字形, 束::設定::default()).unwrap();
    束::検証して読む(&バイト列).unwrap()
}

#[test]
fn dvitarからa4のtype3仮字形pdfを作る() {
    let 読込 = 束を作る(SOURCE);
    let 版面 = 束::版面を読む(&読込).unwrap();
    let pdf = pdf::書き出す(&版面).unwrap();
    let 文字列 = String::from_utf8_lossy(&pdf);
    assert!(文字列.starts_with("%PDF-1.7"));
    assert!(文字列.trim_end().ends_with("%%EOF"));
    assert!(文字列.contains("/MediaBox"));
    assert!(文字列.contains("595.2756") && 文字列.contains("841.8898"));
    assert!(文字列.contains("/Subtype /Type3"));
    assert!(文字列.contains("(A) Tj") && 文字列.contains("(V) Tj") && 文字列.contains("(H) Tj"));
    assert_eq!(文字列.matches("/Type /Page\n").count(), 1);
    assert!(文字列.contains("/Count 1"));
}

#[test]
fn 複数ページを一つのpdfへ書く() {
    let 入力 = "\\font\\tenrm=cmr10\\tenrm\\shipout\\hbox{H}\\shipout\\hbox{V}\\end";
    let 読込 = 束を作る(入力);
    let 版面 = 束::版面を読む(&読込).unwrap();
    let pdf = pdf::書き出す(&版面).unwrap();
    let 文字列 = String::from_utf8_lossy(&pdf);
    assert_eq!(文字列.matches("/Type /Page\n").count(), 2);
    assert!(文字列.contains("/Count 2"));
    assert!(文字列.contains("(H) Tj") && 文字列.contains("(V) Tj"));
}

#[test]
fn 空の版面と文字なしページを扱う() {
    let 空 = 版面::文書 {
        ページ群: Vec::new(),
        字体群: BTreeMap::new(),
        分子: 25_400_000,
        分母: 473_628_672,
        倍率: 1000,
    };
    assert!(pdf::書き出す(&空).is_err());

    let ページ = 版面::ページ {
        通し番号: 0,
        カウンタ: [0; 10],
        前ページ: -1,
        文字群: Vec::new(),
        規則群: Vec::new(),
        特別群: Vec::new(),
    };
    let 文書 = 版面::文書 {
        ページ群: vec![ページ],
        字体群: BTreeMap::new(),
        分子: 25_400_000,
        分母: 473_628_672,
        倍率: 1000,
    };
    let pdf = pdf::書き出す(&文書).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/Count 1"));
}
