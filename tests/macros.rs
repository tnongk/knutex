use knutex::{
    処理::{self, ノード, 文書},
    書き出し::記録,
    展開::展開器,
    状態::{原始命令, 意味, 状態},
};

fn 組む(本文: &str) -> 文書 {
    処理::組版する(
        &format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end"),
        |_| Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec()),
    )
    .unwrap()
}
fn 文字列(文書: &文書) -> String {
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
    let mut 出力 = String::new();
    for ページ in &文書.ページ群 {
        拾う(&ページ.節群, &mut 出力);
    }
    出力
}

/// 定義を済ませてから書き出し16でトークン列をそのまま文字にする。
/// 空白や括弧も保つ。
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

#[test]
fn 本文は未展開で保存され制御綴は使用時に解決される() {
    assert_eq!(文字列(&組む(r"\def\x{A}\def\y{\x}\def\x{B}\y")), "B");
    assert_eq!(文字列(&組む(r"\def\x{A}\let\y=\x\def\x{B}\y\x")), "AB");
    assert_eq!(文字列(&組む(r"\def\x{\def\x{B}A\x}\x")), "AB");
    // 未展開の実引数は、その後の代入を受けてから使用される。
    assert_eq!(文字列(&組む(r"\let\x=A\def\y#1{\def\x{B}#1}\y\x")), "B");
}

#[test]
fn 引数は一トークンか一組で空白を飛ばし外側一組だけ外す() {
    assert_eq!(文字列(&組む(r"\def\x#1#2{#2#1}\x A{BC}")), "BCA");
    assert_eq!(文字列(&組む(r"\def\x#1{A}\x\undefined")), "A");
    assert_eq!(文字列(&組む(r"\def\x#1{#1}\x{}A")), "A");
    assert_eq!(
        文字列(&組む(r"\def\x{A}\def\y#1{#1}\y{{\def\x{B}}}\x")),
        "A"
    );
    assert_eq!(
        文字列(&組む(
            r"\def\x#1#2#3#4#5#6#7#8#9{#9#8#7#6#5#4#3#2#1}\x ABCDEFGHI"
        )),
        "IHGFEDCBA"
    );
}

#[test]
fn 区切り付き引数を原典どおりに照合する() {
    assert_eq!(文字列(&組む(r"\def\x#1,{[#1]}\x a,")), "[a]");
    assert_eq!(文字列(&組む(r"\def\x#1,#2;{#2#1}\x a,b;")), "ba");
    // 区切りなし引数の後ろに区切り付き引数を置ける。
    assert_eq!(文字列(&組む(r"\def\x#1#2;{#2#1}\x ab;")), "ba");
    // 引数の前の必須トークン。
    assert_eq!(文字列(&組む(r"\def\x ab#1{[#1]}\x abZ")), "[Z]");
    // 空の引数と、制御綴を区切りにする場合。
    assert_eq!(文字列(&組む(r"\def\x#1,{[#1]}\x ,")), "[]");
    assert_eq!(文字列(&組む(r"\def\x#1\relax{[#1]}\x A\relax")), "[A]");
    // 区切りの接頭辞が重なる場合も、部分一致へ後退して読み直す。
    assert_eq!(文字列(&組む(r"\def\x#1ab{[#1]}\x aaab")), "[aa]");
    // 一組だけの引数は外側の括弧を外し、他のトークンが続けば外さない。
    assert_eq!(文字列(&組む(r"\def\x#1.{[#1]}\x {a.b}.")), "[a.b]");
    assert_eq!(
        書き出し(r"\def\x#1.{[#1]}", r"\x {a}b."),
        "[{a}b]"
    );
    // 区切り付き引数は途中の空白も保ち、区切りなし引数の先頭の空白は飛ばす。
    assert_eq!(
        書き出し(r"\def\x#1.{[#1]}", r"\x a ."),
        "[a ]"
    );
    assert_eq!(書き出し(r"\def\x#1{[#1]}", r"\x  a"), "[a]");
    // 内側の定義も区切り付き引数を持てる。
    assert_eq!(
        文字列(&組む(r"\def\a#1.{\def\b##1;{##1#1}}\a X.\b Y;")),
        "YX"
    );
}

#[test]
fn 区切り付き引数でも段落トークンを検査する() {
    assert_eq!(文字列(&組む(r"\long\def\x#1.{A}\x a\par b.")), "A");
    let 入力 = r"\font\a=cmr10\a\shipout\hbox{\def\x#1.{A}\x a\par b.}\end";
    let 失敗 = 処理::組版する(入力, |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap_err();
    assert!(失敗.説明.contains("段落"), "{}", 失敗.説明);
}

#[test]
fn 区切り付き引数の不一致を診断する() {
    for 本文 in [
        // 前置トークンが一致しない。
        r"\def\x ab#1{A}\x ac",
        // 引数が入力の終わりまでに区切られない。
        r"\def\x#1.{A}\x abc",
    ] {
        let 入力 = format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end");
        let 失敗 = 処理::組版する(&入力, |_| {
            Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
        })
        .unwrap_err();
        assert!(失敗.位置.is_some(), "{本文}: {失敗}");
    }
}


#[test]
fn 二重の引数印で内側のマクロを定義できる() {
    assert_eq!(
        文字列(&組む(r"\def\make{\def\copy##1{##1##1}}\make\copy A")),
        "AA"
    );
    assert_eq!(
        文字列(&組む(r"\def\make#1{\def\copy##1{#1##1}}\make A\copy B")),
        "AB"
    );
}

#[test]
fn 局所代入と大域代入を入れ子から正しく復元する() {
    assert_eq!(文字列(&組む(r"\def\x{A}{\def\x{B}\x}\x")), "BA");
    assert_eq!(文字列(&組む(r"\def\x{A}{\def\x{B}{\gdef\x{C}}\x}\x")), "CC");
    assert_eq!(
        文字列(&組む(
            r"\def\x{A}{\def\x{B}{\global\def\x{C}\def\x{D}\x}\x}\x"
        )),
        "DCC"
    );
    assert_eq!(
        文字列(&組む(r"{\global\global\let\x=A}{\let\x=B\x}\x")),
        "BA"
    );
    assert_eq!(
        文字列(&組む(
            r"\let\original=\relax{\def\relax{A}\relax}\original"
        )),
        "A"
    );
}

#[test]
fn 原始命令も別名にでき再定義から復元できる() {
    let 入力 = r"\let\finish=\end\let\box=\hbox\let\send=\shipout\let\define=\def\define\end{A}\font\a=cmr10\a\send\box{\end}\finish";
    let 文書 = 処理::組版する(入力, |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap();
    assert_eq!(文字列(&文書), "A");
    assert_eq!(
        文字列(&組む(r"\let\left={\let\right=}\hbox\left A\right")),
        "A"
    );
    assert_eq!(
        文字列(&組む(r"\let\x=\undefined\def\undefined{B}\def\x{A}\x")),
        "A"
    );
}

#[test]
fn 空マクロと引数の展開を越えて合字とカーンがつながる() {
    assert_eq!(文字列(&組む(r"\def\empty{}f\empty i")), "\u{c}");
    assert_eq!(文字列(&組む(r"\def\id#1{#1}f\id{fi}")), "\u{e}");
    assert_eq!(文字列(&組む(r"\let\x=f\x i")), "\u{c}");
    let 文書 = 組む(r"\def\x{V}A\x");
    assert_eq!(文書.ページ群[0].幅, 491521 * 2 - 72819);
    // 展開結果がグループなら、合字の境界になる。
    assert_eq!(文字列(&組む(r"\def\x{{i}}f\x")), "fi");
}

#[test]
fn 長い引数と段落トークンを区別する() {
    assert_eq!(文字列(&組む(r"\long\def\drop#1{A}\drop{\par}")), "A");
    assert_eq!(文字列(&組む("\\def\\par{}A\n\nB")), "A B");
    for 本文 in [
        r"\def\drop#1{A}\drop{\par}",
        r"\def\par{}\def\drop#1{A}\drop{\par}",
    ] {
        let 入力 = format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end");
        let 失敗 = 処理::組版する(&入力, |_| {
            Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
        })
        .unwrap_err();
        assert!(失敗.説明.contains("段落"));
    }
}

#[test]
fn 外側指定はマクロ定義を修飾し意味の同一性に加わる() {
    // \outer は定義の意味を変えるだけで、展開の結果は変えない。
    assert_eq!(文字列(&組む(r"\outer\def\x{A}\x")), "A");
    assert_eq!(
        文字列(&組む(r"\outer\global\long\def\x#1{#1}\x A")),
        "A"
    );
    // \ifx は原典どおり \outer の別を区別する。
    assert_eq!(
        文字列(&組む(r"\outer\def\x{A}\def\y{A}\ifx\x\y B\else C\fi")),
        "C"
    );
    assert_eq!(
        文字列(&組む(r"\outer\def\x{A}\outer\def\y{A}\ifx\x\y B\else C\fi")),
        "B"
    );
    // \let は外側の別も含めて意味を複写する。
    assert_eq!(
        文字列(&組む(r"\outer\def\x{A}\let\y=\x\ifx\x\y B\else C\fi")),
        "B"
    );
}

#[test]
fn 外側マクロの表示と禁止された文脈を診断する() {
    let 文書 = 組む(r"\outer\def\x{A}\show\x");
    let 表示: String = 文書
        .診断
        .iter()
        .map(|診断| 診断.内容.clone())
        .collect();
    assert!(表示.contains("\\outer macro"), "{表示}");
    let 文書 = 組む(r"\outer\long\def\x{A}\show\x");
    let 表示: String = 文書
        .診断
        .iter()
        .map(|診断| 診断.内容.clone())
        .collect();
    assert!(表示.contains("\\long \\outer macro"), "{表示}");

    // tex.web の check_outer_validity: 定義・引数照合・飛ばし読みの途中では
    // 外側の制御綴を許さない。
    for (本文, 期待) in [
        (r"\outer\def\x{A}\def\y{\x}", "定義の走査中"),
        (r"\outer\def\x{A}\def\y#1{B}\y\x", "マクロ引数の照合中"),
        (r"\outer\def\x{A}\iffalse\x\fi", "飛ばし読み中"),
    ] {
        let 入力 = format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end");
        let 失敗 = 処理::組版する(&入力, |_| {
            Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
        })
        .unwrap_err();
        assert!(失敗.説明.contains(期待), "{}", 失敗.説明);
        assert!(失敗.位置.is_some());
    }
    // \outer はマクロ定義だけを修飾できる。
    let 入力 = r"\font\a=cmr10\a\shipout\hbox{\outer\let\x=A}\end";
    let 失敗 = 処理::組版する(入力, |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap_err();
    assert!(失敗.説明.contains("\\outer"), "{}", 失敗.説明);
}

#[test]
fn 字体の局所復元と大域選択をマクロ代入と区別する() {
    let 文書 = 組む(r"\font\b=cmr10{\b A}A{\global\b A}A");
    let 字体列: Vec<_> = 文書.ページ群[0]
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::文字 { 字体, .. } => Some(*字体),
            _ => None,
        })
        .collect();
    assert_eq!(字体列, [1, 0, 1, 1]);
    let 文書 = 組む(r"{\global\font\b=cmr10}\b A");
    assert!(matches!(
        文書.ページ群[0].節群[0],
        ノード::文字 { 字体: 1, .. }
    ));
    // 字体ファイル名の末尾空白を組版しない。
    assert_eq!(文字列(&組む(r"\font\b=cmr10 A")), "A");
}

#[test]
fn マクロが字体名と箱全体を生成できる() {
    let 入力 =
        r"\def\name{cmr10}\font\a=\name\a\def\page#1{\shipout\hbox{#1}}\page{Hello}\page{A}\end";
    let 文書 = 処理::組版する(入力, |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap();
    assert_eq!(文書.ページ群.len(), 2);
    assert_eq!(文字列(&文書), "HelloA");
}

#[test]
fn 定義番号と引数と合字元から展開の由来をたどれる() {
    let 本文 = r"\def\id#1{#1}\def\word{\id{ffi}}\word";
    let 文書 = 組む(本文);
    assert_eq!(文書.マクロ定義.len(), 2);
    assert_eq!(文書.展開記録.len(), 2);
    assert_eq!(文書.展開記録[0].定義番号, 1);
    assert_eq!(文書.展開記録[1].定義番号, 0);
    assert_eq!(文書.展開記録[1].呼出し.展開元, Some(0));
    assert_eq!(文書.展開記録[1].実引数[0].len(), 3);
    let ノード::合字 { 字形, .. } = &文書.ページ群[0].節群[0] else {
        panic!("合字がありません");
    };
    assert!(字形.元文字列.iter().all(|文字| 文字.展開元 == Some(1)));
    assert!(
        文書.展開記録[1].実引数[0]
            .iter()
            .all(|片| 片.展開元 == Some(0))
    );
}

#[test]
fn 生トークンと展開済み取得を分ける() {
    let mut 表 = 状態::新規();
    let mut 展開 = 展開器::新規(r"\def\relax");
    let 最初 = 展開.必ず生を読む(&表).unwrap();
    assert!(matches!(
        表.解決(&最初.トークン.種別),
        意味::原始(原始命令::定義)
    ));
    assert!(matches!(
        展開.必ず展開して読む(&mut 表).unwrap().意味,
        意味::原始(原始命令::空操作)
    ));
}

#[test]
fn 不正な定義と未対応構文を診断する() {
    for 本文 in [
        r"\def A{}",
        r"\def\x#2{A}",
        r"\def\x#1{#2}",
        r"\def\x{#0}",
        r"\def\x#{A}",
        r"\def\x{A",
        r"\def\x#1{#1}\x}",
        r"\long\let\x=A",
        r"\global\relax A",
        r"\let\x=\undefined\x",
        r"\let\x=\undefined\def\undefined{B}\x",
        r"\font\b=\relax cmr10",
    ] {
        let 入力 = format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end");
        let 失敗 = 処理::組版する(&入力, |_| {
            Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
        });
        assert!(失敗.is_err(), "誤って受理した入力: {本文}");
    }
    for 本文 in [r"\def\x{\x}\x", r"\def\x{\x A}\x"] {
        let 入力 = format!(r"\font\a=cmr10\a\shipout\hbox{{{本文}}}\end");
        let 失敗 = 処理::組版する(&入力, |_| {
            Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
        })
        .unwrap_err();
        assert!(失敗.説明.contains("予算") || 失敗.説明.contains("深さ"));
        assert!(失敗.位置.is_some());
    }
}

#[test]
fn 日本語の組み込み命令と制御綴で組版する() {
    let 文書 = 処理::組版する(
        r"\字体\本文=cmr10\本文\定義\挨拶#1{A#1}\別名\コピー=\挨拶\出力\横箱{\コピー{B}}\終了",
        |_| Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec()),
    )
    .unwrap();
    assert_eq!(文字列(&文書), "AB");
}
