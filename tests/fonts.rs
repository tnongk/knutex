//! 字体パラメータ（tex.web の \fontdimen・\nullfont・find_font_dimen）の基本。
use knutex::{
    処理, 出力,
    字幅::{フォント, 大きさ指定},
    版面,
};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const PT: i32 = 65536;

fn 組版する(入力: &str) -> 処理::文書 {
    処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap()
}

fn 字体を使わずに組版する(入力: &str) -> 処理::文書 {
    処理::組版する(入力, |_| panic!("この入力は字体を使わない")).unwrap()
}

fn 組版の失敗(入力: &str) -> String {
    let 失敗 = 処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap_err();
    assert!(失敗.位置.is_some(), "{入力}: {失敗}");
    失敗.説明
}

fn 字体() -> フォント {
    フォント::読み込む("cmr10".into(), CM).unwrap()
}

#[test]
fn 字体寸法の代入は語間グルーを変える() {
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 文書 = 組版する(r"\font\a=cmr10 \fontdimen2\a=5pt \a\shipout\hbox{H x}\end");
    assert_eq!(文書.ページ群[0].幅, h.幅 + 5 * PT + x.幅);
    // 等号はなくてもよい（\global\fontdimen22\smalltrip 7pt の形）。
    let 文書 = 組版する(r"\font\a=cmr10 \fontdimen2\a 5pt \a\shipout\hbox{H x}\end");
    assert_eq!(文書.ページ群[0].幅, h.幅 + 5 * PT + x.幅);
}

#[test]
fn 最後の字体だけ寸法を増やせる() {
    // 8番目は TFM にないが、最後に読み込んだ字体なら0で埋めて増える。
    let 文書 = 組版する(r"\font\a=cmr10 \fontdimen8\a=5pt \shipout\hbox{}\end");
    assert_eq!(文書.字体群[0].パラメータ(8), 5 * PT);
    // 増えた後は普通のパラメータとして書き換えられる。
    let 文書 =
        組版する(r"\font\a=cmr10 \fontdimen8\a=5pt \fontdimen8\a=6pt \shipout\hbox{}\end");
    assert_eq!(文書.字体群[0].パラメータ(8), 6 * PT);
    // 最後でない字体は増やせない（原典の find_font_dimen の誤り）。
    let 説明 =
        組版の失敗(r"\font\a=cmr10 \font\b=cmr10 \fontdimen8\a=5pt \shipout\hbox{}\end");
    assert!(説明.contains("fontdimen"), "{説明}");
}

#[test]
fn 空字体は最初の七つの寸法を持つ() {
    // まだ字体を読んでいなければ、空字体が最後の字体なので増やせる。
    字体を使わずに組版する(r"\fontdimen12\nullfont=13pt \shipout\hbox{}\end");
    // 字体を読んだ後は空字体は最後ではないので、新しい番号は増やせない。
    let 説明 = 組版の失敗(r"\font\a=cmr10 \fontdimen13\nullfont=1pt \shipout\hbox{}\end");
    assert!(説明.contains("fontdimen"), "{説明}");
    // 既にある番号への代入は、字体を読んだ後でもできる。
    組版する(
        r"\fontdimen12\nullfont=13pt \font\a=cmr10 \fontdimen12\nullfont=14pt \shipout\hbox{}\end",
    );
    // 番号0は原典どおり誤り。
    let 説明 = 組版の失敗(r"\font\a=cmr10 \fontdimen0\a=1pt \shipout\hbox{}\end");
    assert!(説明.contains("fontdimen"), "{説明}");
}

#[test]
fn 字体寸法はグループで復元しない() {
    // tex.web: 字体情報は eqtb の外にあり、常に大域。
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let x = f.字形寸法を得る('x').unwrap();
    let 文書 = 組版する(r"\font\a=cmr10 {\fontdimen2\a=5pt}\a\shipout\hbox{H x}\end");
    assert_eq!(文書.ページ群[0].幅, h.幅 + 5 * PT + x.幅);
}

#[test]
fn 字体の大きさはatとscaledで変えられる() {
    let 十pt = フォント::読み込む("cmr10".into(), CM).unwrap();
    let 五pt = フォント::読み込む大きさ("cmr10".into(), CM, 大きさ指定::指定(5 * PT)).unwrap();
    assert_eq!(五pt.設計寸法, 十pt.設計寸法);
    assert_eq!(五pt.寸法, 5 * PT);
    for c in ['H', 'x', 'A'] {
        let 十 = 十pt.字形寸法を得る(c).unwrap();
        let 五 = 五pt.字形寸法を得る(c).unwrap();
        // 寸法は font_size で換算するので、半分との差は切り捨ての1以内。
        assert!((五.幅 - 十.幅 / 2).abs() <= 1, "{c}");
    }
    // scaled 500 は at 5pt と同じ大きさ（xn_over_d の切り捨て）。
    let 倍率 = フォント::読み込む大きさ("cmr10".into(), CM, 大きさ指定::倍率(500)).unwrap();
    assert_eq!(倍率.寸法, 5 * PT);

    let 文書 = 組版する(r"\font\a=cmr10 at 5pt \a\shipout\hbox{H}\end");
    assert_eq!(文書.字体群[0].寸法, 5 * PT);
    assert_eq!(文書.字体群[0].設計寸法, 10 * PT);
    assert_eq!(文書.ページ群[0].幅, 五pt.字形寸法を得る('H').unwrap().幅);
    let 文書 = 組版する(r"\font\a=cmr10 scaled 500 \a\shipout\hbox{H}\end");
    assert_eq!(文書.字体群[0].寸法, 5 * PT);
    // キーワードの照合は大文字も小文字に一致する（tex.web の scan_keyword）。
    let 文書 = 組版する(r"\font\a=cmr10 SCALED 500 \a\shipout\hbox{H}\end");
    assert_eq!(文書.字体群[0].寸法, 5 * PT);

    // 原典の範囲検査: at は正で2048pt未満。
    assert!(組版の失敗(r"\font\a=cmr10 at 0pt \shipout\hbox{}\end").contains("at"));
    // scaled は1〜32768の外を「Illegal magnification」として1000に直して続行する。
    for 入力 in [
        r"\font\a=cmr10 scaled 0 \shipout\hbox{}\end",
        r"\font\a=cmr10 scaled 32769 \shipout\hbox{}\end",
        r"\font\a=cmr10 scaled -5 \shipout\hbox{}\end",
    ] {
        let 文書 = 組版する(入力);
        assert_eq!(文書.字体群[0].寸法, 10 * PT, "{入力}");
        assert!(
            文書.診断.iter().any(|診断| 診断.内容.contains("拡大率")),
            "{入力}"
        );
    }
}

#[test]
fn dviの字体定義は大きさと設計寸法を分けて書く() {
    let 文書 = 組版する(r"\font\a=cmr10 at 5pt \a\shipout\hbox{H}\end");
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    // fnt_def1 の並びは 番号・検査値・s・d・領域名・字体名。
    // 字体名 cmr10 の直前から s と d を取り出す（版面の読み手は倍率未対応のまま）。
    let 名前 = バイト列.windows(5).position(|w| w == b"cmr10").unwrap();
    let 読み = |位置: usize| i32::from_be_bytes(バイト列[位置..位置 + 4].try_into().unwrap());
    assert_eq!(読み(名前 - 10), 5 * PT);
    assert_eq!(読み(名前 - 6), 10 * PT);
}

#[test]
fn 空字体の選択はグループで復元する() {
    // \nullfont を選んだ後に \a へ戻る。戻らなければ H の追加で止まる。
    let f = 字体();
    let h = f.字形寸法を得る('H').unwrap();
    let 文書 = 組版する(r"\font\a=cmr10 \a{\nullfont}\shipout\hbox{H}\end");
    assert_eq!(文書.ページ群[0].幅, h.幅);
}
