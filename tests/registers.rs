//! レジスタの基本（tex.web の register・scan_something_internal・\the・
//! do_register_command・\setbox）。数・寸法・グルー・トークン・箱を扱う。
use knutex::{
    処理::{self, ノード, 実行設定},
    書き出し::{記録, 診断種},
};

/// 書き出し16の本文を展開して文字にする。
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

/// 組版結果から文字だけを集める。
fn 組む(本文: &str) -> String {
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
    let 文書 = 処理::組版する(&format!(r"\font\a=cmr10\a{本文}"), |_| {
        Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec())
    })
    .unwrap();
    let mut 出力 = String::new();
    for ページ in &文書.ページ群 {
        拾う(&ページ.節群, &mut 出力);
    }
    出力
}

fn 組版の失敗(入力: &str) -> String {
    let 失敗 = 処理::組版する(入力, |_| panic!("この入力は字体を使わない")).unwrap_err();
    assert!(失敗.位置.is_some(), "{入力}: {失敗}");
    失敗.説明
}

#[test]
fn 数レジスタを代入して読む() {
    assert_eq!(書き出し(r"\count0=5", r"\the\count0"), "5");
    assert_eq!(書き出し(r"\count0=-7", r"\the\count0"), "-7");
    assert_eq!(
        書き出し(r"\count0=5 \advance\count0 by 3", r"\the\count0"),
        "8"
    );
    assert_eq!(
        書き出し(r"\count0=5 \multiply\count0 by -100", r"\the\count0"),
        "-500"
    );
    assert_eq!(
        書き出し(r"\count0=10 \divide\count0 by 3", r"\the\count0"),
        "3"
    );
    assert_eq!(
        書き出し(r"\count0=10 \divide\count0 by -3", r"\the\count0"),
        "-3"
    );
    // \countdef の別名は同じレジスタを指す。
    assert_eq!(書き出し(r"\countdef\z=3 \z=7", r"\the\count3"), "7");
    assert_eq!(書き出し(r"\countdef\z=3 \count3=8", r"\the\z"), "8");
    // レジスタ番号自体も内部値でよい。
    assert_eq!(書き出し(r"\count1=2 \count\count1=9", r"\the\count2"), "9");
    // 数値の文脈では寸法レジスタを sp の整数として読む。
    assert_eq!(
        書き出し(r"\dimen0=5pt \count0=-\dimen0", r"\the\count0"),
        "-327680"
    );
    // \countdef の別名も \advance の対象になる。
    assert_eq!(
        書き出し(r"\countdef\z=5 \z=1 \advance\z by 2", r"\the\count5"),
        "3"
    );
    // 条件の被演算子として読む。
    assert_eq!(
        書き出し(r"\count0=2", r"\ifnum\count0=2 同\else 違\fi"),
        "同"
    );
    assert_eq!(
        書き出し(r"\dimen0=2pt", r"\ifdim\dimen0=2pt 同\else 違\fi"),
        "同"
    );
    // 箱の寸法も寸法の内部値。
    assert_eq!(
        書き出し(r"\setbox0=\hbox{}\ht0=7pt \dimen0=\ht0", r"\the\dimen0"),
        "7.0pt"
    );
}

#[test]
fn 直前の箱詰めの不満度をbadnessで読む() {
    // hpack は伸びの次数が通常のときだけ last_badness を求める。
    // 余剰5pt・伸び5pt は比率297で、badness は100。
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox to 10pt{\hskip 5pt plus 5pt}\count0=\badness",
            r"\the\count0"
        ),
        "100"
    );
    // 縮みが足りない過剰な箱は badness 1000000 で、グルー比を1にする。
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox to 0pt{\hskip 5pt}\count0=\badness",
            r"\the\count0"
        ),
        "1000000"
    );
    // 伸びが fil 以上なら通常次数の badness は 0 のまま。
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox to 10pt{\hskip 5pt plus 1fil}\count0=\badness",
            r"\the\count0"
        ),
        "0"
    );
    // 自然な寸法の箱（過剰0）も 0。
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox{\hskip 5pt}\count0=\badness",
            r"\the\count0"
        ),
        "0"
    );
    // vpackage も同じ規則で last_badness を更新する。
    assert_eq!(
        書き出し(
            r"\setbox0=\vbox to 10pt{\vskip 5pt plus 5pt}\count0=\badness",
            r"\the\count0"
        ),
        "100"
    );
    // 直近の箱詰めだけが残る（100 の箱の後に別の比率の箱を詰める）。
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox to 10pt{\hskip 5pt plus 5pt}\setbox1=\hbox to 10pt{\hskip 5pt plus 20pt}\count0=\badness",
            r"\the\count0"
        ),
        "2"
    );
}

#[test]
fn 主制御で単独のbadnessは報告して無視する() {
    // tex.web の forbidden case（any_mode(last_item)）は report_illegal_case
    // で you_cant を出し、非停止モードではトークンを無視して続行する。
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\badness",
            r"\hbox{\badness}",
            r"\inputlineno",
            r"\message{続行}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    let メッセージ: String = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::メッセージ)
        .map(|診断| 診断.内容.as_str())
        .collect();
    assert_eq!(メッセージ, "続行");
    let 誤り: Vec<_> = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::誤り)
        .map(|診断| 診断.内容.as_str())
        .collect();
    assert_eq!(誤り.len(), 3, "{誤り:?}");
    assert_eq!(
        誤り[0],
        "You can't use `\\badness' in vertical mode（無視して続行します）"
    );
    assert_eq!(
        誤り[1],
        "You can't use `\\badness' in restricted horizontal mode（無視して続行します）"
    );
    assert_eq!(
        誤り[2],
        "You can't use `\\inputlineno' in vertical mode（無視して続行します）"
    );
}

#[test]
fn レジスタはグループで復元する() {
    assert_eq!(
        書き出し(
            r"\count0=1 {\count0=2 \immediate\write16{\the\count0}}",
            r"\the\count0"
        ),
        "21"
    );
    assert_eq!(
        書き出し(r"\count0=1 {\global\count0=2}", r"\the\count0"),
        "2"
    );
    // 同じグループ内の大域代入は、それ以前の局所保存より優先される。
    assert_eq!(
        書き出し(r"\count0=1 {\count0=2 \global\count0=3}", r"\the\count0"),
        "3"
    );
    assert_eq!(書き出し(r"\skip0=1pt {\skip0=2pt}", r"\the\skip0"), "1.0pt");
}

#[test]
fn 寸法とグルーのレジスタを読む() {
    assert_eq!(書き出し(r"\dimen0=1.5pt", r"\the\dimen0"), "1.5pt");
    assert_eq!(書き出し(r"\dimen0=1in", r"\the\dimen0"), "72.26999pt");
    assert_eq!(
        書き出し(r"\skip0=10pt plus 2pt minus 3pt", r"\the\skip0"),
        "10.0pt plus 2.0pt minus 3.0pt"
    );
    assert_eq!(
        書き出し(r"\skip0=10pt plus 2fil", r"\the\skip0"),
        "10.0pt plus 2.0fil"
    );
    assert_eq!(書き出し(r"\muskip0=3mu", r"\the\muskip0"), "3.0mu");
    // 内部値の単位は寸法に掛かる。
    assert_eq!(
        書き出し(r"\dimen0=2pt \dimen1=3\dimen0", r"\the\dimen1"),
        "6.0pt"
    );
}

#[test]
fn グルーの加算は次数を原典どおりに合わせる() {
    assert_eq!(
        書き出し(
            r"\skip0=1pt plus 2fil \advance\skip0 by 2pt plus 3fil",
            r"\the\skip0"
        ),
        "3.0pt plus 5.0fil"
    );
    assert_eq!(
        書き出し(
            r"\skip0=1pt plus 2fil \advance\skip0 by 2pt plus 3fill",
            r"\the\skip0"
        ),
        "3.0pt plus 3.0fill"
    );
    assert_eq!(
        書き出し(
            r"\skip0=1pt plus 2fill \advance\skip0 by 2pt plus 3fil",
            r"\the\skip0"
        ),
        "3.0pt plus 2.0fill"
    );
    assert_eq!(
        書き出し(
            r"\skip0=6pt \multiply\skip0 by 2 \divide\skip0 by 3",
            r"\the\skip0"
        ),
        "4.0pt"
    );
}

#[test]
fn トークンレジスタを読み書きする() {
    assert_eq!(書き出し(r"\toks0={a b}", r"\the\toks0"), "a b");
    assert_eq!(書き出し(r"\toks0={ab} \toks1=\toks0", r"\the\toks1"), "ab");
    // 空のトークン列は原典どおり未定義に戻る。
    assert_eq!(書き出し(r"\toks0={ab} \toks0={}", r"\the\toks0"), "");
    // \edef は \the の結果を取り込む。
    assert_eq!(書き出し(r"\toks0={ab} \edef\x{\the\toks0}", r"\x"), "ab");
    // レジスタ番号の直後の空白は、原典どおり数値の走査で読み捨てられる。
    assert_eq!(
        書き出し(r"\toks0={ab} \edef\x{\the\toks0 cd}", r"\x"),
        "abcd"
    );
    assert_eq!(書き出し(r"\toksdef\t=4 \t={xy}", r"\the\t"), "xy");
}

#[test]
fn 箱レジスタを読み書きする() {
    assert_eq!(
        書き出し(
            r"\setbox0=\hbox{}\wd0=5pt\ht0=2pt\dp0=1pt",
            r"\the\wd0, \the\ht0, \the\dp0"
        ),
        "5.0pt, 2.0pt, 1.0pt"
    );
    // 空の箱への寸法代入は原典どおり無視され、読むと0になる。
    assert_eq!(書き出し(r"\wd0=5pt", r"\the\wd0"), "0.0pt");
    assert_eq!(書き出し(r"\setbox0=\hbox{}", r"\ifhbox0 H\fi"), "H");
    assert_eq!(書き出し(r"\setbox0=\vbox{}", r"\ifvbox0 V\fi"), "V");
    assert_eq!(書き出し(r"\setbox0=\hbox{}", r"\ifvbox0 V\else N\fi"), "N");
    assert_eq!(書き出し(r"\setbox0=\hbox{}\box0 ", r"\ifvoid0 空\fi"), "空");
    assert_eq!(
        書き出し(r"\setbox0=\hbox{}\copy0 ", r"\ifvoid0 空\else 有\fi"),
        "有"
    );
}

#[test]
fn 箱レジスタの中身を出力する() {
    assert_eq!(組む(r"\setbox0=\hbox{A}\shipout\box0\end"), "A");
    assert_eq!(
        組む(r"\setbox0=\hbox{A}\shipout\copy0\shipout\copy0\end"),
        "AA"
    );
    // \box は取り出すので2度目は空。
    assert_eq!(
        組む(r"\setbox0=\hbox{A}\shipout\box0\shipout\box0\end"),
        "A"
    );
    // \setbox の入れ子と復元。
    assert_eq!(
        組む(r"\setbox0=\hbox{A}{\setbox0=\hbox{B}\shipout\box0}\shipout\box0\end"),
        "BA"
    );
    assert_eq!(
        組む(r"\setbox0=\hbox{A}\setbox1=\box0\shipout\box1\end"),
        "A"
    );
}

#[test]
fn レジスタと別名は形式に保存される() {
    let (_, 形式) = 処理::初期化する(
        concat!(
            r"\font\a=cmr10\a\shipout\hbox{}",
            r"\count0=42\countdef\z=7\z=9\toks0={ab}\setbox0=\hbox{A}\dump",
        ),
        |_| Ok(include_bytes!("../upstream/cm/cmr10.tfm").to_vec()),
    )
    .unwrap();
    let 形式 = 形式.unwrap();
    let mut 記録 = 記録::default();
    let 結果 = 処理::実行する(
        r"\shipout\copy0\shipout\box0\immediate\write16{\the\count0, \the\z, \the\toks0}\end",
        Some(&形式),
        実行設定::default(),
        |_| panic!("形式の字体を使う"),
        &mut 記録,
    )
    .unwrap();
    assert_eq!(記録.取る(16), "42, 9, ab");
    assert_eq!(結果.文書.ページ群.len(), 2);
}

#[test]
fn 数値定数を八進と十六進で読む() {
    // tex.web の <Scan a numeric constant>: `'` は八進、`"` は十六進。
    assert_eq!(書き出し(r"\count0='17", r"\the\count0"), "15");
    assert_eq!(書き出し(r#"\count0="1A"#, r"\the\count0"), "26");
    assert_eq!(書き出し(r#"\count0=-"FF"#, r"\the\count0"), "-255");
    // 十六進の A〜F は大文字だけを数字に数える（原典の A_token）。
    // 小文字の a は定数を終え、次の文字として組まれる。
    assert_eq!(組む(r#"\count0="1a\the\count0\end"#).trim(), "a1");
    // 基数より大きい桁は定数を終えて入力へ戻る。
    assert_eq!(組む(r"\count0='18\the\count0\end").trim(), "81");
}

#[test]
fn 数値が無いレジスタ定義は0で続行する() {
    // tex.web の scan_int は数値が無ければ「Missing number, treated as zero」
    // を出し、読み過ぎたトークンを戻して0で続行する（back_error）。
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\countdef\countz\def\on{1}",
            r"\countz=7",
            r"\message{\the\countz-\on}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    // 番号走査が読んだ \def は戻され、\countz は \count0 になる。
    let メッセージ: String = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::メッセージ)
        .map(|診断| 診断.内容.as_str())
        .collect();
    assert_eq!(メッセージ, "7-1");
    let 誤り: Vec<_> = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::誤り)
        .collect();
    assert_eq!(誤り.len(), 1, "{誤り:?}");
    assert!(誤り[0].内容.contains("Missing number"), "{}", 誤り[0].内容);
}

#[test]
fn 数式文字定義を内部値として読む() {
    assert_eq!(書き出し(r#"\mathchardef\a="141"#, r"\the\a"), "321");
    // 局所定義はグループ終了で元の意味へ戻る。
    assert_eq!(
        書き出し(
            r#"\mathchardef\a="141 {\mathchardef\a="171 \immediate\write16{\the\a}}"#,
            r"\the\a"
        ),
        "369321"
    );
    // 範囲外は tex.web の scan_fifteen_bit_int と同じく診断して0に直す。
    let mut 記録 = 記録::default();
    let 文書 = 処理::組版して書き出す(
        r#"\shipout\hbox{}\mathchardef\a="8000 \immediate\write16{\the\a}\end"#,
        |_| panic!("この入力は字体を使わない"),
        &mut 記録,
    )
    .unwrap();
    assert_eq!(記録.取る(16), "0");
    assert!(
        文書.診断.iter().any(|診断| 診断.内容.contains("32767")),
        "範囲外の診断がありません: {:?}",
        文書.診断
    );
}

#[test]
fn 文字定義を内部値として読む() {
    // tex.web の shorthand_def と scan_char_num。
    assert_eq!(書き出し(r"\chardef\a=65", r"\the\a"), "65");
    // 局所定義はグループ終了で元の意味へ戻る。
    assert_eq!(
        書き出し(
            r"\chardef\a=65 {\chardef\a=66 \immediate\write16{\the\a}}",
            r"\the\a"
        ),
        "6665"
    );
    // 範囲外は診断して0に直す。
    let mut 記録 = 記録::default();
    let 文書 = 処理::組版して書き出す(
        r#"\shipout\hbox{}\chardef\a=256 \immediate\write16{\the\a}\end"#,
        |_| panic!("この入力は字体を使わない"),
        &mut 記録,
    )
    .unwrap();
    assert_eq!(記録.取る(16), "0");
    assert!(
        文書
            .診断
            .iter()
            .any(|診断| 診断.内容.contains("Bad character code")),
        "範囲外の診断がありません: {:?}",
        文書.診断
    );
}

#[test]
fn レジスタの誤りを診断する() {
    for (入力, 期待) in [
        (r"\count0=\toks1\end", "トークンレジスタ"),
        (r"\divide\count0 by 0\end", "0 では割れません"),
        (r"\count0=2 \multiply\count0 by 2147483647\end", "算術"),
        (r"\setbox0=\count0\end", "箱"),
        (r"\toks0=abc\end", "トークンリスト"),
    ] {
        let 説明 = 組版の失敗(入力);
        assert!(説明.contains(期待), "{入力}: {説明}");
    }
}

#[test]
fn 八ビットのレジスタ番号は範囲外を0に直して続行する() {
    // tex.web の scan_eight_bit_int は範囲外を「Bad register code」として
    // 0に直し、int_error で値を示して続行する。
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\toksdef\tokens=256 \tokens={xy}",
            r"\count256=7",
            r"\setbox256=\hbox{}",
            r"\message{\the\count0-\the\tokens-\ifhbox0 H\fi}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    let メッセージ: String = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::メッセージ)
        .map(|診断| 診断.内容.as_str())
        .collect();
    assert_eq!(メッセージ, "7-xy-H");
    let 誤り: Vec<_> = 文書
        .診断
        .iter()
        .filter(|診断| 診断.種 == 診断種::誤り)
        .collect();
    assert_eq!(誤り.len(), 3, "{誤り:?}");
    for 診断 in 誤り {
        assert!(診断.内容.contains("Bad register code"), "{}", 診断.内容);
        assert!(診断.内容.contains("256"), "{}", 診断.内容);
    }
}
