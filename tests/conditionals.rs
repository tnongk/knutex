//! 条件分岐の基本（tex.web の conditional・pass_text・fi_or_else）。
//! モード判定（\ifvmode 等）とファイル（\ifeof）、\showthe などの表示も扱う。
use knutex::{処理, 書き出し::記録};

/// 枝の文字をマクロにしておき、入力の空白に左右されない例を書く。
const 枝: &str = r"\def\A{A}\def\B{B}\def\C{C}\def\D{D}";

/// 定義を実行してから、書き出し16の本文を展開して文字にする。
fn 書き出し(定義: &str, 本文: &str) -> String {
    let mut 記録 = 記録::default();
    処理::組版して書き出す(
        &format!(r"\shipout\hbox{{}}{枝}{定義}\immediate\write16{{{本文}}}\end"),
        |_| panic!("この入力は字体を使わない"),
        &mut 記録,
    )
    .unwrap();
    記録.取る(16).to_owned()
}

/// 診断を内容と改行の順に並べる。\message は改行を持たない。
fn 診断を集める(文書: &処理::文書) -> String {
    let mut 出力 = String::new();
    for 診断 in &文書.診断 {
        出力.push_str(&診断.内容);
        if 診断.改行 {
            出力.push('\n');
        }
    }
    出力
}

/// 本文を実行し、\message・\show・\showthe の診断だけを返す。
/// 箱や数式のモードは、その中で実行した診断で確かめる。
fn 診断(本文: &str) -> String {
    let 文書 = 処理::組版する(&format!(r"\shipout\hbox{{}}{枝}{本文}\end"), |_| {
        panic!("この入力は字体を使わない")
    })
    .unwrap();
    診断を集める(&文書)
}

/// 段落を組める文書で診断を集める。段落は字体を要するので cmr10 を渡す。
fn 段落の診断(本文: &str) -> String {
    let 文書 = 処理::組版する(&format!(r"\font\a=cmr10\a{枝}{本文}\par\end"), |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap();
    診断を集める(&文書)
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
                | ノード::特別 { .. } => (),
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
fn 真偽と入れ子で枝を選ぶ() {
    assert_eq!(書き出し("", r"\iftrue\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\iffalse\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\iffalse\A\fi"), "");
    assert_eq!(書き出し("", r"\iftrue\A\fi"), "A");
    // 真の枝の後の \else は \fi まで飛ばす。
    assert_eq!(書き出し("", r"\iftrue\A\else\B\fi"), "A");
    // 飛ばす側の入れ子も \if と \fi の対応を数える。
    assert_eq!(書き出し("", r"\iffalse\iftrue\A\else\B\fi\else\C\fi"), "C");
    assert_eq!(書き出し("", r"\iffalse\iftrue\A\fi\fi\iftrue\D\fi"), "D");
    assert_eq!(書き出し("", r"\iftrue\iftrue\A\fi\B\fi"), "AB");
    // 飛ばす本文は実行も展開もしない。
    assert_eq!(書き出し("", r"\iffalse\undefined\ifnum A\fi\fi\A"), "A");
}

#[test]
fn 数と寸法の比較で枝を選ぶ() {
    assert_eq!(書き出し("", r"\ifnum 1<2 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifnum 2<1 \A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifnum 2=2 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifnum 2>1 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifnum -1<0 \A\else\B\fi"), "A");
    // 文字定数は文字コードになる。
    assert_eq!(書き出し("", r"\ifnum `A = 65 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifodd 3 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifodd 4 \A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifodd -3 \A\else\B\fi"), "A");
    // 被演算子の走査中に入れ子の条件を評価する。
    assert_eq!(書き出し("", r"\ifnum\iftrue1\fi=1 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifnum\iffalse1\else2\fi=2 \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifdim 1.5pt<2pt \A\else\B\fi"), "A");
    // 1in=4736286sp、72.27pt=4736287sp。原典の丸めでは等しくない。
    assert_eq!(書き出し("", r"\ifdim 1in<72.27pt \A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifdim 1in=72.27pt \A\else\B\fi"), "B");
}

#[test]
fn 組版でも条件を処理する() {
    assert_eq!(組む(r"\iftrue A\else B\fi"), "A");
    // em・ex は現在の字体の寸法を使う。
    assert_eq!(組む(r"\ifdim 1em>0pt A\else B\fi"), "A");
    assert_eq!(組む(r"\ifdim 1ex>0pt A\else B\fi"), "A");
    assert_eq!(組む(r"\ifdim 1em>1ex A\else B\fi"), "A");
}

#[test]
fn 場合分けとorを選ぶ() {
    assert_eq!(書き出し("", r"\ifcase 0 \A\or\B\or\C\else\D\fi"), "A");
    assert_eq!(書き出し("", r"\ifcase 1 \A\or\B\or\C\else\D\fi"), "B");
    assert_eq!(書き出し("", r"\ifcase 2 \A\or\B\or\C\else\D\fi"), "C");
    assert_eq!(書き出し("", r"\ifcase 3 \A\or\B\or\C\else\D\fi"), "D");
    assert_eq!(書き出し("", r"\ifcase 9 \A\or\B\fi"), "");
    // 枝を飛ばす間も入れ子の条件を数える。
    assert_eq!(書き出し("", r"\ifcase 1 \iftrue\A\fi\or\B\fi"), "B");
    // 選んだ枝の後の \or は \fi まで飛ばす。
    assert_eq!(書き出し("", r"\ifcase 0 \A\or\B\fi"), "A");
}

#[test]
fn 同一の判定は意味を比べる() {
    assert_eq!(書き出し("", r"\ifx\A\A\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifx\A\B\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifx\undefined\undefined\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifx\undefined\relax\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifx aa\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\ifx ab\A\else\B\fi"), "B");
    // \ifx は両辺を展開しない。\a の本文は \b のままで、\c の本文とは違う。
    assert_eq!(
        書き出し(r"\def\a{\b}\def\b{B}\def\c{B}", r"\ifx\a\c\A\else\B\fi"),
        "B"
    );
    // 同じ本文を持つ別名のマクロは等しい。
    assert_eq!(
        書き出し(r"\def\a{A}\def\b{A}", r"\ifx\a\b\A\else\B\fi"),
        "A"
    );
    // parameter text が同じなら等しい。
    assert_eq!(
        書き出し(r"\def\a#1{#1}\def\b#1{#1}", r"\ifx\a\b\A\else\B\fi"),
        "A"
    );
    assert_eq!(
        書き出し(r"\def\a#1{#1}\def\b#1#2{#1#2}", r"\ifx\a\b\A\else\B\fi"),
        "B"
    );
    // \long の別もマクロを分ける。
    assert_eq!(
        書き出し(r"\def\a#1{#1}\long\def\b#1{#1}", r"\ifx\a\b\A\else\B\fi"),
        "B"
    );
}

#[test]
fn 文字と分類の比較() {
    assert_eq!(書き出し("", r"\if aa\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\if ab\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifcat ab\A\else\B\fi"), "A");
    // 文字コードが同じでも分類が違えば \ifcat は偽。
    assert_eq!(書き出し(r"\catcode`\b=12", r"\ifcat ab\A\else\B\fi"), "B");
    assert_eq!(書き出し(r"\catcode`\b=12", r"\if ab\A\else\B\fi"), "B");
    // 文字でないトークンは原典どおり (relax, 256) にまとまる。
    assert_eq!(書き出し("", r"\if\relax\relax\A\else\B\fi"), "A");
    assert_eq!(書き出し("", r"\if\relax a\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\if\undefined\relax\A\else\B\fi"), "B");
    assert_eq!(書き出し("", r"\ifcat\undefined\relax\A\else\B\fi"), "A");
    // \let した別名もその時点の意味で比べる。
    assert_eq!(書き出し(r"\let\x=a", r"\ifx\x a\A\else\B\fi"), "A");
    assert_eq!(書き出し(r"\let\x=a", r"\ifcat\x b\A\else\B\fi"), "A");
}

#[test]
fn 展開の文脈でも条件を処理する() {
    // \edef の本文は定義時に展開するので、条件もその場で処理される。
    assert_eq!(
        書き出し(r"\def\a{A}\edef\x{\iftrue\a\else B\fi}", r"\x"),
        "A"
    );
    assert_eq!(
        書き出し(r"\def\a{A}\def\b{B}\edef\x{\iffalse\a\else\b\fi}", r"\x"),
        "B"
    );
    // マクロの本文にある条件も \edef の展開で処理される。
    assert_eq!(
        書き出し(r"\def\a{\iftrue A\else B\fi}\edef\x{\a}", r"\x"),
        "A"
    );
    // \csname の名前は条件を展開してから集める。
    assert_eq!(
        書き出し(r"\def\a{A}", r"\csname\iftrue a\fi\endcsname"),
        "A"
    );
    // \expandafter は次のトークンを一回展開するので、条件も評価される。
    assert_eq!(書き出し("", r"\expandafter\iftrue\A\else\B\fi"), "A");
}

#[test]
fn 条件の誤りを診断する() {
    for (入力, 期待) in [
        (r"\fi", "Extra \\fi"),
        (r"\else", "Extra \\else"),
        (r"\or", "Extra \\or"),
        (r"\iffalse A", "閉じられていません"),
        (r"\iffalse\iftrue A\fi", "閉じられていません"),
        // scan_int の「Missing number」の回復を移植したので、\ifnum A\fi は
        // 数値の誤りでは止まらない。tex.web は関係記号の欠落も回復して
        // 続行するが、knutex はまだ関係記号の回復を持たないため比較で止まる。
        (r"\ifnum A\fi", "比較"),
        (r"\ifnum1 A\fi", "比較"),
        (r"\iftrue\or A\fi", "Extra \\or"),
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
fn モードの条件を判定する() {
    // 主垂直リストは vmode で、内部モードではない。
    assert_eq!(診断(r"\message{\ifvmode\A\else\B\fi}"), "A");
    assert_eq!(診断(r"\message{\ifhmode\A\else\B\fi}"), "B");
    assert_eq!(診断(r"\message{\ifmmode\A\else\B\fi}"), "B");
    assert_eq!(診断(r"\message{\ifinner\A\else\B\fi}"), "B");
    // \vbox の中は -vmode（縦で内部）。
    assert_eq!(診断(r"\vbox{\message{\ifvmode\A\else\B\fi}}"), "A");
    assert_eq!(診断(r"\vbox{\message{\ifhmode\A\else\B\fi}}"), "B");
    assert_eq!(診断(r"\vbox{\message{\ifinner\A\else\B\fi}}"), "A");
    // \hbox の中は -hmode（横で内部）。
    assert_eq!(診断(r"\hbox{\message{\ifhmode\A\else\B\fi}}"), "A");
    assert_eq!(診断(r"\hbox{\message{\ifvmode\A\else\B\fi}}"), "B");
    assert_eq!(診断(r"\hbox{\message{\ifinner\A\else\B\fi}}"), "A");
    // 入れ子の箱では最も内側のモードを見る。
    assert_eq!(
        診断(r"\vbox{\hbox{\message{\ifhmode\A\else\B\fi\ifinner\C\fi}}}"),
        "AC"
    );
    // 行内数式は -mmode、表示数式は mmode。
    assert_eq!(
        診断(r"\hbox{$\message{\ifmmode\A\else\B\fi\ifinner\C\fi}$}"),
        "AC"
    );
    assert_eq!(
        診断(r"\vbox{$$\message{\ifmmode\A\else\B\fi\ifinner\C\else\D\fi}$$}"),
        "AD"
    );
    // \vcenter の箱の中は -vmode。
    assert_eq!(
        診断(r"\hbox{$\vcenter{\message{\ifvmode\A\else\B\fi\ifinner\C\fi}}$}"),
        "AC"
    );
}

#[test]
fn 段落のモードを判定する() {
    // 段落の中は hmode（正）で、inner ではない。
    assert_eq!(段落の診断(r"A\message{\ifhmode\A\else\B\fi}"), "A");
    assert_eq!(段落の診断(r"A\message{\ifinner\A\else\B\fi}"), "B");
    assert_eq!(段落の診断(r"A\message{\ifvmode\A\else\B\fi}"), "B");
    // \vbox の中の段落も hmode（正）で、inner ではない。
    assert_eq!(
        段落の診断(r"\vbox{A\message{\ifhmode\A\else\B\fi}\message{\ifinner\C\else\D\fi}}"),
        "AD"
    );
    // 段落の前の \vbox は -vmode。
    assert_eq!(
        段落の診断(r"\vbox{\message{\ifvmode\A\else\B\fi}\message{\ifinner\C\fi}A}"),
        "AC"
    );
}

#[test]
fn ファイルの条件を判定する() {
    // \openin はまだ未対応なので、原典の初期状態（すべて closed）のまま
    // 0〜15 の流れはすべて終端と判定される。
    for 番号 in 0..=15 {
        assert_eq!(診断(&format!(r"\message{{\ifeof{番号}\A\else\B\fi}}")), "A");
    }
    // 流れ番号は scan_four_bit_int で 0〜15 に限る。
    let 失敗 = 処理::組版する(r"\shipout\hbox{}\ifeof16\end", |_| {
        panic!("この入力は字体を使わない")
    })
    .unwrap_err();
    assert!(失敗.説明.contains("0から15"), "{}", 失敗.説明);
    // 飛ばす本文の中の \ifeof は評価せず、番号も読まない。
    assert_eq!(診断(r"\message{\iffalse\ifeof\A\fi\B\fi\C}"), "C");
}

#[test]
fn 内部値を表示する() {
    assert_eq!(診断(r"\showthe\count0"), "> 0\n");
    assert_eq!(診断(r"\count3=42 \showthe\count3"), "> 42\n");
    assert_eq!(診断(r"\count0=-7 \showthe\count0"), "> -7\n");
    assert_eq!(診断(r"\dimen0=1.5pt \showthe\dimen0"), "> 1.5pt\n");
    assert_eq!(
        診断(r"\skip0=1pt plus 2fil minus 3pt \showthe\skip0"),
        "> 1.0pt plus 2.0fil minus 3.0pt\n"
    );
    assert_eq!(診断(r"\muskip0=3mu \showthe\muskip0"), "> 3.0mu\n");
    // トークンレジスタは中身を表示する。制御綴は英字名の後に空白を置く。
    assert_eq!(診断(r"\def\b{x}\toks0={A\b B}\showthe\toks0"), "> A\\b B\n");
    // 箱の寸法も \the と同じ内部値。
    assert_eq!(診断(r"\setbox0=\hbox{}\wd0=3pt \showthe\wd0"), "> 3.0pt\n");
    // 数式モードの中でも実行できる。
    assert_eq!(診断(r"$ \showthe\count0 $"), "> 0\n");
}

#[test]
fn theの後では字体が凍結識別子になる() {
    // tex.web の scan_something_internal: \the の水準が tok_val なら、
    // \font・\nullfont・\textfont はフォント識別子（ident_val）を返す。
    // 表示は print_cs に従い、英字の制御綴の後に空白を置く。
    assert_eq!(段落の診断(r"A\showthe\font"), "> \\a \n");
    assert_eq!(段落の診断(r"A\showthe\nullfont"), "> \\nullfont \n");
    assert_eq!(段落の診断(r"A\textfont2=\a \showthe\textfont2"), "> \\a \n");
    // \the はトークン列なので、展開の中でも同じ識別子になる。
    assert_eq!(段落の診断(r"A\message{\the\font}"), "\\a ");
}

#[test]
fn 意味とメッセージを表示する() {
    assert_eq!(診断(r"\message{A B}"), "A B");
    // \message の引数は展開する。
    assert_eq!(診断(r"\def\b{XY}\message{[\b]}"), "[XY]");
    assert_eq!(診断(r"\count0=5 \message{[\the\count0]}"), "[5]");
    // \message は改行を出さない。続く表示は改行の後に出る。
    assert_eq!(診断(r"\message{A}\message{B}"), "AB");
    assert_eq!(診断(r"\def\b{AB}\show\b"), "> \\b =macro:\n->AB\n");
    assert_eq!(
        診断(r"\def\a#1;{X#1Y}\show\a"),
        "> \\a =macro:\n->#1;X#1Y\n"
    );
    // 未定義の制御綴と原始命令。
    assert_eq!(診断(r"\show\undefined"), "> \\undefined =undefined\n");
    assert_eq!(診断(r"\show\count"), "> \\count =\\count\n");
    // 字体は原典どおり名を表示する。
    assert_eq!(段落の診断(r"A\show\a"), "> \\a =select font cmr10\n");
}

#[test]
fn 書き出しの本文はモードなしで展開する() {
    // 原典の do_write は本文の展開中 mode:=0 にするので、
    // \vbox の中でも四つのモード条件はすべて偽になる。
    let mut 記録 = 記録::default();
    処理::組版して書き出す(
        r"\vbox{\immediate\write16{\ifvmode A\else B\fi\ifhmode C\fi\ifinner D\fi}}\shipout\hbox{}\end",
        |_| panic!("この入力は字体を使わない"),
        &mut 記録,
    )
    .unwrap();
    assert_eq!(記録.取る(16), "B");
}
