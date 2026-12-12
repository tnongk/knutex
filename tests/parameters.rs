//! 名前付き整数パラメタ（tex.web の int_par）の代入・グループ復元・`\the` 読み取りと、
//! 行末文字（end_line_char）・退避文字（escape_char）・改行文字（new_line_char）の
//! 最小の働き。行末文字そのものの字句規則は `src/scanner.rs` の単体試験で確かめる。
use knutex::{処理, 書き出し::記録};

fn 記録へ組む(入力: &str) -> 記録 {
    let mut 記録 = 記録::default();
    処理::組版して書き出す(入力, |_| panic!("この入力は字体を使わない"), &mut 記録).unwrap();
    記録
}

#[test]
fn 整数パラメタを代入し復元し読み取る() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\immediate\write16{\the\endlinechar|\the\escapechar|\the\newlinechar}",
        r"{\endlinechar=65 \escapechar=-1 \newlinechar=10 ",
        r"\immediate\write16{\the\endlinechar|\the\escapechar|\the\newlinechar}}",
        r"\immediate\write16{\the\endlinechar|\the\escapechar|\the\newlinechar}",
        r"\global\endlinechar=1 ",
        r"\immediate\write16{\the\endlinechar}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "13|92|065|-1|1013|92|01");
}

#[test]
fn 浮動罰と保持挿入を代入し復元する() {
    // tex.web の int_par: floating_penalty_code=42、holding_inserts_code=53。
    // INITEX はどちらも0で初期化し、代入はグループ終了時に復元される。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\immediate\write16{\the\floatingpenalty|\the\holdinginserts}",
        r"\floatingpenalty 100 \holdinginserts1",
        r"\immediate\write16{\the\floatingpenalty|\the\holdinginserts}",
        r"{\floatingpenalty=7 \holdinginserts=2 ",
        r"\immediate\write16{\the\floatingpenalty|\the\holdinginserts}}",
        r"\immediate\write16{\the\floatingpenalty|\the\holdinginserts}",
        r"\global\floatingpenalty=3 ",
        r"\immediate\write16{\the\floatingpenalty}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "0|0100|17|2100|13");
}

#[test]
fn 倍率とハイフン最小と表示の整数パラメタを代入し復元する() {
    // tex.web の int_par: mag の初期値は 1000、ほかは eqtb の一括初期化で0。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\immediate\write16{\the\mag|\the\lefthyphenmin|\the\righthyphenmin|",
        r"\the\showboxbreadth|\the\showboxdepth|\the\language}",
        r"\mag 2000 \lefthyphenmin=1 \righthyphenmin=1000000000 ",
        r"\showboxbreadth 55 \showboxdepth 9999 \language-1",
        r"\immediate\write16{\the\mag|\the\lefthyphenmin|\the\righthyphenmin|",
        r"\the\showboxbreadth|\the\showboxdepth|\the\language}",
        r"{\mag=7 \lefthyphenmin=2 \righthyphenmin=3 \showboxbreadth=1 \showboxdepth=2 \language=255 ",
        r"\immediate\write16{\the\mag|\the\lefthyphenmin|\the\righthyphenmin|",
        r"\the\showboxbreadth|\the\showboxdepth|\the\language}}",
        r"\immediate\write16{\the\mag|\the\lefthyphenmin|\the\righthyphenmin|",
        r"\the\showboxbreadth|\the\showboxdepth|\the\language}",
        r"\end",
    ));
    assert_eq!(
        記録.取る(16),
        concat!(
            "1000|0|0|0|0|0",
            "2000|1|1000000000|55|9999|-1",
            "7|2|3|1|2|255",
            "2000|1|1000000000|55|9999|-1",
        )
    );
}

#[test]
fn 入力行番号を内部値として読む() {
    // tex.web の line は行を読むたびに1つ増える。書き出しの行は2行目。
    let 記録 = 記録へ組む(concat!(
        "\\shipout\\hbox{}\n",
        "\\immediate\\write16{\\the\\inputlineno}\n",
        "\\end",
    ));
    assert_eq!(記録.取る(16), "2");
    // マクロの本文を展開している間も、行は入力の側で進む。
    let 記録 = 記録へ組む(concat!(
        "\\shipout\\hbox{}\n",
        "\\def\\g{\\the\\inputlineno}\n",
        "\\immediate\\write16{\\g}\n",
        "\\end",
    ));
    assert_eq!(記録.取る(16), "3");
}

#[test]
fn 行末文字で行の境目のトークンが変わる() {
    // \g は \stop までのトークンを集めて書き出す。
    let 集める = |行末設定: &str| {
        let 入力 = format!(
            "\\shipout\\hbox{{}}\\def\\g#1\\stop{{\\immediate\\write16{{<#1>}}}}{行末設定}\n\\g a\nb\n\\stop\\end{{}}"
        );
        記録へ組む(&入力).取る(16).to_owned()
    };
    // 既定の13（car_ret）は行中の文字の後へ空白を出す。
    assert_eq!(集める(""), "<a b >");
    // 65 は英字なので行末の文字としてそのまま取り込まれる。
    assert_eq!(集める("\\endlinechar=65"), "<aAbA>");
    // 負の値は行末文字を付けない（原典の end_line_char_inactive）。
    assert_eq!(集める("\\endlinechar=-1"), "<ab>");
    // 255 は有効、256 は無効。
    assert_eq!(集める("\\endlinechar=255"), "<a\u{ff}b\u{ff}>");
    assert_eq!(集める("\\endlinechar=256"), "<ab>");
}

#[test]
fn 分割と箱のパラメタを代入し復元する() {
    // tex.web の glue_par と dimen_par。\splittopskip は plus/minus を持ち、
    // \splitmaxdepth・\boxmaxdepth は寸法パラメタとして復元される。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\splittopskip=1pt plus 43pt minus 2pt \splitmaxdepth=-2pt \boxmaxdepth=1000pt ",
        r"\immediate\write16{\the\splittopskip|\the\splitmaxdepth|\the\boxmaxdepth}",
        r"{\splittopskip=3pt \splitmaxdepth=4pt \boxmaxdepth=5pt ",
        r"\immediate\write16{\the\splittopskip|\the\splitmaxdepth|\the\boxmaxdepth}}",
        r"\immediate\write16{\the\splittopskip|\the\splitmaxdepth|\the\boxmaxdepth}",
        r"\end",
    ));
    assert_eq!(
        記録.取る(16),
        concat!(
            "1.0pt plus 43.0pt minus 2.0pt|-2.0pt|1000.0pt",
            "3.0pt|4.0pt|5.0pt",
            "1.0pt plus 43.0pt minus 2.0pt|-2.0pt|1000.0pt",
        )
    );
}

#[test]
fn グルーの整数の内部値は単位を読む() {
    // tex.web の scan_glue は整数の内部値の後に scan_dimen(mu,false,true) で
    // 単位を読む。\count33=65536 は 1pt。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\count33=65536 \skip0=-\count33sp plus 46pt ",
        r"\immediate\write16{\the\skip0}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "-1.0pt plus 46.0pt");
}

#[test]
fn 箱の最大深さは縦箱の深さを切り詰める() {
    // tex.web の package は \boxmaxdepth を vpackage の上限に渡す。
    // INITEX は寸法パラメタをすべて0で初期化するので、既定の上限は0で、
    // 深さ5ptの箱は高さ8pt・深さ0ptになる（plain.tex は \maxdimen に上げる）。
    // 上限2ptなら高さ6pt・深さ2pt。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\setbox0=\vbox{\hbox{\vrule width 1pt height 3pt depth 5pt}}",
        r"\immediate\write16{\the\ht0|\the\dp0}",
        r"\boxmaxdepth=2pt",
        r"\setbox1=\vbox{\hbox{\vrule width 1pt height 3pt depth 5pt}}",
        r"\immediate\write16{\the\ht1|\the\dp1}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "8.0pt|0.0pt6.0pt|2.0pt");
}

#[test]
fn トークン列表パラメタを代入し復元し読み取る() {
    // tex.web の assign_toks。空の列表は既定（未定義）へ戻り、
    // \output は { } で包んで保存される。\toks レジスタや他の
    // トークン列表パラメタからの複写も行う。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\immediate\write16{\the\everypar|\the\output}",
        r"\everypar{A b}\output{X}",
        r"\immediate\write16{\the\everypar|\the\output}",
        r"{\everypar={C} \immediate\write16{\the\everypar}}",
        r"\immediate\write16{\the\everypar}",
        r"\everypar={}\immediate\write16{\the\everypar}",
        r"\toks0={D}\everypar=\toks0 ",
        r"\immediate\write16{\the\everypar}",
        r"\global\everypar={E}",
        r"\immediate\write16{\the\everypar}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "|A b|{X}CA bDE");
}

#[test]
fn 毎段落は段落の開始時に実行される() {
    // tex.web の new_graf は \everypar を段落の先頭へ積み、
    // 段落を始めた文字を読み直す。したがって各段落で一度だけ実行される。
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\everypar{\immediate\write16{<P>}}",
        "$ $",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "<P>");
}

#[test]
fn 退避文字と改行文字は書き出しの表示を変える() {
    let 記録 = 記録へ組む(concat!(
        r"\shipout\hbox{}",
        r"\immediate\write16{a\relax b}",
        r"\escapechar=`* \immediate\write16{a\relax b}",
        r"\escapechar=-1 \immediate\write16{a\relax b}",
        r"\escapechar=256 \immediate\write16{a\relax b}",
        r"\newlinechar=`| \immediate\write16{a|b}",
        r"\end",
    ));
    assert_eq!(
        記録.取る(16),
        "a\\relaxba*relaxbarelaxbarelaxba\nb".to_owned()
    );
}

#[test]
fn 真の単位は倍率を割り戻す() {
    // tex.web の scan_dimen の `true` は prepare_mag の後 1000/mag を掛ける。
    let 記録 = 記録へ組む(concat!(
        r"\mag=2000 \hsize=1truein \immediate\write16{\the\hsize|\the\mag}",
        r"\shipout\hbox{}",
        // 一度使った倍率は固定され、違う値は以前の値へ戻る。
        r"\mag=1000 \hsize=1truein \immediate\write16{\the\hsize|\the\mag}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "36.135pt|200036.135pt|2000");
    // 範囲外の倍率は1000に直す。
    let 記録 = 記録へ組む(concat!(
        r"\mag=-5 \hsize=1truein \immediate\write16{\the\hsize|\the\mag}",
        r"\shipout\hbox{}",
        r"\end",
    ));
    assert_eq!(記録.取る(16), "72.26999pt|1000");
}

#[test]
fn ハイフン例外は語を小文字にして言語コード付きで辞書へ入れる() {
    // tex.web の new_hyph_exceptions: 語の文字は lc_code で小文字にし、
    // ハイフン位置は語の何文字目の後かを覚え、語の末尾に現在の言語を足す。
    // ハイフン表は大域変数で、形式にはまだ保存しない（D-08）。ここでは
    // メモリ上の形式から読む。
    let (文書, 形式) = 処理::初期化する(
        concat!(
            r"\language=0 \hyphenation{ab-cd efgh}",
            r"\language=255 \hyphenation{a-b}",
            r"\dump",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    assert!(文書.診断.is_empty(), "{:?}", 文書.診断);
    let 表 = 形式
        .expect("\\dumpで形式ができる")
        .状態()
        .ハイフン例外()
        .clone();
    assert_eq!(表.語数(), 3);
    let 一覧: Vec<(Vec<u8>, Vec<u8>)> = 表
        .一覧()
        .map(|(語, 位置列)| (語.to_vec(), 位置列.to_vec()))
        .collect();
    assert!(一覧.contains(&(b"abcd\0".to_vec(), vec![2])), "{一覧:?}");
    assert!(一覧.contains(&(b"efgh\0".to_vec(), vec![])), "{一覧:?}");
    assert!(一覧.contains(&(b"ab\xff".to_vec(), vec![1])), "{一覧:?}");
}

#[test]
fn ハイフン例外の誤りは原典と同じく診断して続行する() {
    // lc_code が0の文字は「Not a letter」、文字でもハイフンでもないトークンは
    // 「Improper \hyphenation」として捨て、1文字の語は辞書へ入れない。
    let (文書, 形式) = 処理::初期化する(r"\hyphenation{a1b \relax d-e f} \dump", |_| {
        panic!("この入力は字体を使わない")
    })
    .unwrap();
    let 説明群: Vec<&str> = 文書.診断.iter().map(|診断| 診断.内容.as_str()).collect();
    assert!(
        説明群.iter().any(|説明| 説明.starts_with("Not a letter")),
        "{説明群:?}"
    );
    assert!(
        説明群
            .iter()
            .filter(|説明| 説明.starts_with("Improper"))
            .count()
            == 1,
        "{説明群:?}"
    );
    let 表 = 形式
        .expect("\\dumpで形式ができる")
        .状態()
        .ハイフン例外()
        .clone();
    // "ab" と "de" の二語だけ。1文字の "f" は入らない。
    assert_eq!(表.語数(), 2);
    let 一覧: Vec<Vec<u8>> = 表.一覧().map(|(語, _)| 語.to_vec()).collect();
    assert!(一覧.contains(&b"ab\0".to_vec()), "{一覧:?}");
    assert!(一覧.contains(&b"de\0".to_vec()), "{一覧:?}");
}

#[test]
fn パターンは初期化実行の三分木へ入り重複を診断する() {
    // tex.web の new_patterns: 言語コードを根の文字として三分木へ入れ、
    // 数字は直前の文字の後のハイフン段階、`.` は語の端の区切り（0）になる。
    // 同じパターンは「Duplicate pattern」を出して上書きする。
    let (文書, 形式) = 処理::初期化する(
        concat!(
            r"\patterns{ab1c}",
            r"\patterns{ab1c}",
            r"\patterns{.ab}",
            r"\patterns{a1b a1b}",
            r"\dump",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    let 重複 = 文書
        .診断
        .iter()
        .filter(|診断| 診断.内容.starts_with("Duplicate pattern"))
        .count();
    assert_eq!(重複, 2, "{:?}", 文書.診断);
    let 表 = 形式
        .expect("\\dumpで形式ができる")
        .状態()
        .ハイフンパターン()
        .clone();
    assert!(表.準備中());
    // 言語0の節点、a、b、c と、. の下の a、b。
    assert_eq!(表.節点数(), 7);
    // ab1c と a1b は同じ距離1・段階1の演算を共有する。
    assert_eq!(表.演算数(), 1);
}

#[test]
fn パターンの誤りは原典と同じく診断して続行する() {
    // 数字の直後の数字は文字として扱われ、lc_code が0なので「Nonletter」。
    // 文字でも数字でもないトークンは「Bad \patterns」。
    let (文書, _) = 処理::初期化する(
        r"\patterns{11 \relax}\dump",
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    let 説明群: Vec<&str> = 文書.診断.iter().map(|診断| 診断.内容.as_str()).collect();
    assert_eq!(
        説明群
            .iter()
            .filter(|説明| 説明.starts_with("Nonletter"))
            .count(),
        1,
        "{説明群:?}"
    );
    assert_eq!(
        説明群
            .iter()
            .filter(|説明| 説明.starts_with("Bad \\patterns"))
            .count(),
        1,
        "{説明群:?}"
    );
}

#[test]
fn パターンは初期化実行の外では右括弧まで読み飛ばす() {
    // tex.web の hyph_data: INITEX 以外では「Patterns can be loaded only by
    // INITEX」を出し、右括弧まで get_token で読み飛ばす。中は展開しない。
    let 文書 = 処理::組版する(
        concat!(
            r"\shipout\hbox{}",
            r"\patterns{ab1}\message{after}",
            r"\end",
        ),
        |_| panic!("この入力は字体を使わない"),
    )
    .unwrap();
    let 説明群: Vec<&str> = 文書.診断.iter().map(|診断| 診断.内容.as_str()).collect();
    assert!(
        説明群
            .iter()
            .any(|説明| 説明.starts_with("Patterns can be loaded only by INITEX")),
        "{説明群:?}"
    );
    // 読み飛ばした後も続行する。
    assert!(説明群.contains(&"after"), "{説明群:?}");
}
