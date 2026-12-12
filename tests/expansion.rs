//! 展開順序の基本（tex.web の expand・expand_after・no_expand・cs_name・
//! scan_toks(xpand)）。条件分岐とレジスタはこの段の対象外。
use knutex::{処理, 書き出し::記録};

/// 定義を実行してから、書き出し16の本文を展開して文字にする。
fn 書き出し(定義: &str, 本文: &str) -> String {
    let mut 記録 = 記録::default();
    処理::組版して書き出す(
        &format!(r"\shipout\hbox{{}}{定義}\immediate\write16{{{本文}}}\end"),
        |_| panic!("この入力は字体を使わない"),
        &mut 記録,
    )
    .unwrap();
    記録.取る(16).to_owned()
}

fn 組む(本文: &str) -> String {
    use knutex::処理::ノード;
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
                | ノード::特別 { .. } => {
                    ()
                }
            }
        }
    }
    let 文書 = 処理::組版する(
        &format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end"),
        |_| Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec()),
    )
    .unwrap();
    let mut 出力 = String::new();
    for ページ in &文書.ページ群 {
        拾う(&ページ.節群, &mut 出力);
    }
    出力
}

#[test]
fn 展開後は次のトークンを先に展開する() {
    assert_eq!(書き出し(r"\def\a{A}\def\b{B}", r"\expandafter\a\b"), "AB");
    // 次のトークンの展開結果が、最初のマクロの引数になる。
    assert_eq!(
        書き出し(r"\def\a#1{[#1]}\def\b{B}", r"\expandafter\a\b"),
        "[B]"
    );
    // 展開できないトークンはそのまま戻してから最初のトークンを読む。
    assert_eq!(書き出し(r"\def\a{A}", r"\expandafter\a X"), "AX");
    // 展開後自身も入れ子で展開される。
    assert_eq!(
        書き出し(r"\def\a{A}\def\b{B}", r"\expandafter\expandafter\a\b"),
        "AB"
    );
    // 実行では、展開できないトークンはそのまま実行される。
    assert_eq!(組む(r"\def\a{A}\expandafter\a\relax"), "A");
}

#[test]
fn 展開抑制は次のトークンを一度だけ展開しない() {
    // 書き出しでは抑制された制御綴がそのまま文字になる。
    assert_eq!(書き出し(r"\def\a{A}", r"\noexpand\a"), "\\a");
    // \noexpand はトークンを保存し、後で使うときは展開される。
    assert_eq!(
        書き出し(r"\def\a{A}\edef\x{\noexpand\a}\def\a{B}", r"\x"),
        "B"
    );
    assert_eq!(書き出し(r"\def\a{A}\edef\x{\a}\def\a{B}", r"\x"), "A");
    // 抑制は一度だけ。二つ目の \a は展開される。
    assert_eq!(
        書き出し(r"\def\a{A}\edef\x{\noexpand\a\a}\def\a{B}", r"\x"),
        "BA"
    );
    // 未定義の制御綴も抑制すれば診断されない。
    assert_eq!(
        書き出し(r"\edef\x{\noexpand\undefined}\def\undefined{U}", r"\x"),
        "U"
    );
    // 実行では抑制されたマクロが何も出力しない。
    assert_eq!(組む(r"\def\a{A}\noexpand\a\a"), "A");
}

#[test]
fn 展開定義は本文を定義時に展開する() {
    assert_eq!(書き出し(r"\def\a{A}\edef\x{\a}\def\a{B}", r"\x"), "A");
    // \edef は局所、\xdef と \global\edef は大域。
    assert_eq!(書き出し(r"\def\x{O}{\edef\x{A}}", r"\x"), "O");
    assert_eq!(書き出し(r"\def\x{O}{\xdef\x{A}}", r"\x"), "A");
    assert_eq!(書き出し(r"\def\x{O}{\global\edef\x{A}}", r"\x"), "A");
    assert_eq!(書き出し(r"{\def\a{A}\xdef\x{\a}}", r"\x"), "A");
    // 引数は展開された後で本文へ入る。
    assert_eq!(書き出し(r"\def\a#1{\edef\b{#1}}\def\c{C}\a\c", r"\b"), "C");
    // 定義するマクロ自身の引数は展開せずに保存する。
    assert_eq!(書き出し(r"\edef\pair#1{[#1]}", r"\pair{A}"), "[A]");
    // 本文中の ## は引数印として保存される。
    assert_eq!(
        書き出し(r"\edef\x{\def\noexpand\y##1{[##1]}}\x", r"\y{A}"),
        "[A]"
    );
}

#[test]
fn csnameは展開した名前から制御綴を作る() {
    assert_eq!(書き出し(r"\def\a{A}", r"\csname a\endcsname"), "A");
    assert_eq!(
        書き出し(
            r"\def\suffix{bar}\def\foobar{F}",
            r"\csname foo\suffix\endcsname"
        ),
        "F"
    );
    assert_eq!(
        書き出し(r"\def\a{ab}\def\aab{N}", r"\csname a\a\endcsname"),
        "N"
    );
    // 未定義の名前は relax として局所に定義される。
    assert_eq!(
        書き出し(
            r"\csname foo\endcsname\def\foo{F}",
            r"\csname foo\endcsname"
        ),
        "F"
    );
    assert_eq!(
        書き出し(r"\edef\x{\csname foo\endcsname}\def\foo{F}", r"\x"),
        "F"
    );
    assert_eq!(
        書き出し(
            r"\expandafter\def\csname formed\endcsname{F}",
            r"\csname formed\endcsname"
        ),
        "F"
    );
    // 空の名前も原典どおり扱う。
    assert_eq!(
        書き出し(
            r"\expandafter\edef\csname\endcsname{E}",
            r"\csname\endcsname"
        ),
        "E"
    );
}

#[test]
fn stringは次のトークンを展開せずに表記へする() {
    // 制御綴は退避文字と名前。定義があっても中身は展開しない。
    assert_eq!(書き出し(r"\def\a{A}", r"\string\a"), "\\a");
    assert_eq!(書き出し(r"\def\a{A}\def\b{\a}", r"\string\b"), "\\b");
    // 未定義の制御綴も診断せずに名前を出す。
    assert_eq!(書き出し("", r"\string\undefined"), "\\undefined");
    // 文字はそのまま。制御空白は制御綴なので \ と名前（空白）になる。
    assert_eq!(書き出し("", r"\string X"), "X");
    assert_eq!(書き出し("", r"\string\ "), "\\ ");
    // 展開した結果の空白トークンは空白のまま。
    assert_eq!(書き出し(r"\def\s{ }", r"\expandafter\string\s"), " ");
    // 空名の制御綴は原典の sprint_cs と同じく \csname\endcsname。
    assert_eq!(
        書き出し("", r"\expandafter\string\csname\endcsname"),
        "\\csname\\endcsname"
    );
    // \edef の中でも展開される。
    assert_eq!(書き出し(r"\def\a{A}\edef\x{\string\a}", r"\x"), "\\a");
    // 原典は scanner_status を一時的に通常へ戻すので、\outer の制御綴も読める。
    assert_eq!(書き出し(r"\outer\def\o{X}\edef\x{\string\o}", r"\x"), "\\o");
}

#[test]
fn 書き出し本文も同じ展開順序を使う() {
    assert_eq!(
        書き出し(r"\def\name{foo}", r"\csname\name\endcsname"),
        "\\foo"
    );
    assert_eq!(書き出し(r"\def\a{A}\def\b{B}", r"\expandafter\a\b"), "AB");
}

#[test]
fn 展開の誤りを診断する() {
    for (入力, 期待) in [
        (r"\csname a\relax\endcsname", "endcsname"),
        (r"\csname a", "endcsname"),
        (r"\endcsname", "endcsname"),
        (r"\edef\x{A", "入力が途中で終了"),
        (r"\edef\x{\undefined}", "未定義"),
        (r"\expandafter", "入力が途中で終了"),
        (r"\noexpand", "入力が途中で終了"),
        (r"\edef\x#2{A}", "連続"),
    ] {
        let 失敗 = 処理::組版する(&format!(r"\shipout\hbox{{}}{入力}"), |_| {
            panic!("この入力は字体を使わない")
        })
        .unwrap_err();
        assert!(失敗.説明.contains(期待), "{入力}: {}", 失敗.説明);
        assert!(失敗.位置.is_some(), "{入力}: 位置がありません");
    }
}

#[test]
fn 深すぎる展開の再帰を診断する() {
    let 入力 = format!(
        r"\def\a{{A}}\def\b{{B}}{}\a\b",
        r"\expandafter".repeat(3000)
    );
    let 失敗 = 処理::組版する(&format!(r"\shipout\hbox{{}}{入力}"), |_| {
        panic!("この入力は字体を使わない")
    })
    .unwrap_err();
    assert!(失敗.説明.contains("再帰"), "{}", 失敗.説明);
}
