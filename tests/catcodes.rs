//! catcodeの代入とグループ終了時の復元（tex.web の cat_code・def_code・unsave）。
//! lccode の文字コード表も def_code として同じ段で扱う。
//! 区切り付き引数・展開順序・条件分岐・レジスタはこの段の対象外。
use knutex::{
    処理,
    書き出し::{記録, 診断種},
};

fn 記録へ組む(入力: &str) -> 記録 {
    let mut 記録 = 記録::default();
    処理::組版して書き出す(入力, |_| panic!("この入力は字体を使わない"), &mut 記録).unwrap();
    記録
}

fn 組版の失敗(入力: &str) -> String {
    let 失敗 = 処理::組版する(入力, |_| panic!("この入力は字体を使わない")).unwrap_err();
    assert!(失敗.位置.is_some(), "{入力}: {失敗}");
    失敗.説明
}

#[test]
fn catcodeの代入は後続の字句処理に反映される() {
    let 記録 =
        記録へ組む(r"\shipout\hbox{}\catcode`\@=11 \def\a@{A}\immediate\write16{\a@}\end");
    assert_eq!(記録.取る(16), "A");
    // 別名からも同じ代入ができる。
    let 記録 = 記録へ組む(
        r"\shipout\hbox{}\let\cc=\catcode\cc`\@=11 \def\a@{A}\immediate\write16{\a@}\end",
    );
    assert_eq!(記録.取る(16), "A");
}

#[test]
fn catcodeはグループ終了で復元される() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\catcode`\@=11 \def\a@{A}",
        r"{\catcode`\@=12 \immediate\write16{\a@}}",
        r"\immediate\write16{\a@}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "\\a@A");
}

#[test]
fn hboxグループのcatcodeも終了時に復元される() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\catcode`\@=11 \def\a@{A}",
        r"\shipout\hbox{\catcode`\@=12}",
        r"\immediate\write16{\a@}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "A");
}

#[test]
fn 大域のcatcode代入はグループ終了で戻らない() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\catcode`\@=11 \def\a@{A}\catcode`\@=12 ",
        r"{\catcode`\@=11 {\global\catcode`\@=11}\immediate\write16{\a@}}",
        r"\immediate\write16{\a@}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "AA");
}

#[test]
fn catcode変更前に生成したトークンは分類を保つ() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\def\restore{\catcode`\9=12 }",
        r"\catcode`\9=11 \def\a9{B}\immediate\write16{\a9}",
        r"\restore \immediate\write16{\a9}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "B\\a9");
}

#[test]
fn 空白のcatcodeも字句処理を変える() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"{\catcode`\ =12\immediate\write16{a b}}",
        r"\immediate\write16{a b}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "a ba b");
}

#[test]
fn catcodeの値と文字番号を検査する() {
    for (入力, 期待) in [
        (r"\catcode`\@=16\end", "catcode"),
        (r"\catcode`\@=-1\end", "catcode"),
        (r"\catcode256=12\end", "文字番号"),
        (r"\catcode`\@", "入力が途中で終了"),
        (r"\catcode`\@=15 @\end", "不正な文字"),
    ] {
        let 説明 = 組版の失敗(入力);
        assert!(説明.contains(期待), "{入力}: {説明}");
    }
    // scan_int は数値が無ければ「Missing number, treated as zero」として
    // 読み過ぎたトークンを戻し、0で続行する（2026-12-12に移植）。
    for 入力 in [r"\catcode`\@=\end", r"\catcode`\@=\relax\end"] {
        let 文書 = 処理::組版する(
            &format!(r"\shipout\hbox{{}}{入力}"),
            |_| panic!("この入力は字体を使わない"),
        )
        .unwrap();
        assert!(
            文書
                .診断
                .iter()
                .any(|診断| 診断.種 == 診断種::誤り
                    && 診断.内容.contains("Missing number")),
            "{入力}: {:?}",
            文書.診断
        );
    }
}

/// \message の診断だけを順に並べる。
fn メッセージ(文書: &処理::文書) -> String {
    let mut 出力 = String::new();
    for 診断 in &文書.診断 {
        if 診断.種 == 診断種::メッセージ {
            出力.push_str(&診断.内容);
        }
    }
    出力
}

#[test]
fn lccodeの初期値と代入と復元() {
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\message{\the\lccode`A-\the\lccode`a-\the\lccode`0}",
            r"\lccode`A=1 {\lccode`A=2}\message{/\the\lccode`A}",
            r"{\global\lccode`A=3}\message{/\the\lccode`A}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    // tex.web §232 の初期値は英大文字・英小文字とも小文字を指し、他は0。
    assert_eq!(メッセージ(&文書), "97-97-0/1/3");
}

#[test]
fn lccodeは範囲外の文字番号と値を0に直して続行する() {
    // tex.web の scan_char_num と def_code は範囲外を診断して0として続行する。
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\lccode256=65 \lccode`A=256",
            r"\message{\the\lccode0-\the\lccode`A}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    assert_eq!(メッセージ(&文書), "65-0");
    let 誤り: Vec<_> = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::誤り)
        .collect();
    assert_eq!(誤り.len(), 2, "{誤り:?}");
    assert!(誤り[0].内容.contains("256"), "{}", 誤り[0].内容);
    assert!(誤り[1].内容.contains("256"), "{}", 誤り[1].内容);
}
