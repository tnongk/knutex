//! 数式の基本（mlist の組立てと配置）を tex.web の規則から確かめる。
use knutex::{
    処理::{self, ノード},
    出力,
    字幅::{self, フォント},
    版面,
};

const PT: i32 = 65536;

fn 試験字体() -> Vec<u8> {
    字体を作る(5 * PT)
}

fn 広い試験字体() -> Vec<u8> {
    字体を作る(PT * 15 / 2)
}

fn 字体を作る(エー幅: i32) -> Vec<u8> {
    let 字形群 = [
        ('x', 5 * PT, 5 * PT, 0),
        ('y', 5 * PT, 5 * PT, PT * 5 / 4),
        ('A', エー幅, 5 * PT, 0),
        ('1', 5 * PT, PT * 5 / 2, 0),
        ('2', 5 * PT, PT * 5 / 2, 0),
        ('+', 5 * PT, PT * 5 / 2, PT * 5 / 4),
        ('=', 5 * PT, PT * 5 / 2, PT * 5 / 4),
        ('(', PT * 5 / 2, 5 * PT, PT * 5 / 2),
        (')', PT * 5 / 2, 5 * PT, PT * 5 / 2),
        ('a', 5 * PT, 5 * PT, 0),
        ('b', 5 * PT, PT * 5 / 2, PT * 5 / 4),
    ]
    .map(|(文字, 幅, 高さ, 深さ)| 字幅::出力字形 {
        文字: 文字 as u8,
        幅,
        高さ,
        深さ,
    })
    .to_vec();
    let mut パラメータ = vec![0_i32; 22];
    // 添字は fontdimen 番号 - 1。0 は slant（純数）。
    // 10pt の二進分数は TFM の fix_word を往復しても変わらない。
    パラメータ[4] = 5 * PT; // fontdimen 5: x-height
    パラメータ[5] = 10 * PT; // fontdimen 6: quad
    パラメータ[7] = 5 * PT; // fontdimen 8: num1 / default rule thickness
    パラメータ[8] = PT * 5 / 2; // num2
    パラメータ[9] = PT * 5 / 4; // num3
    パラメータ[10] = 5 * PT; // denom1
    パラメータ[11] = PT * 5 / 2; // denom2
    パラメータ[12] = 5 * PT; // sup1
    パラメータ[13] = PT * 5 / 2; // sup2
    パラメータ[14] = PT * 5 / 4; // sup3
    パラメータ[15] = PT * 5 / 2; // sub1
    パラメータ[16] = PT * 5 / 4; // sub2
    パラメータ[17] = PT * 5 / 2; // sup_drop
    パラメータ[18] = PT * 5 / 4; // sub_drop
    パラメータ[19] = 5 * PT; // delim1
    パラメータ[20] = PT * 5 / 2; // delim2
    パラメータ[21] = PT * 5 / 2; // axis height
    字幅::書き出す(
        &字形群,
        &字幅::出力設定 {
            設計寸法: 10 * PT,
            検査値: None,
            パラメータ,
            メトリック: 字幅::メトリック設定::default(),
        },
    )
    .unwrap()
}

fn 組版する(入力: &str) -> knutex::結果<処理::文書> {
    処理::組版する(入力, |名前| {
        Ok(match 名前 {
            "widefont" => 広い試験字体(),
            "chainfont" => 区切り字体(&[(b'(', 2, b')' as usize)], &[]),
            "extfont" => 区切り字体(&[(b'(', 3, 0)], &[(0, [0, b'x', 0, 0])]),
            "skewfont" => スキュー字体(),
            _ => 試験字体(),
        })
    })
}

fn 数式の準備() -> String {
    let mut s = String::from("\\font\\mf=testfont\\mf\n");
    for 種 in ["textfont", "scriptfont", "scriptscriptfont"] {
        for 族 in 0..=3 {
            s.push_str(&format!("\\{種}{族}=\\mf "));
        }
    }
    s
}

fn グルー幅群(箱: &処理::箱) -> Vec<i32> {
    箱.節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::グルー(g) => Some(g.幅),
            _ => None,
        })
        .collect()
}

#[test]
fn 数式の原子間隔は原典の表に従う() {
    let 入力 = format!(
        "{}\\thinmuskip=3mu \\medmuskip=4mu \\thickmuskip=5mu\n\\shipout\\hbox{{$x\\mathbin{{+}}y$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    // cur_mu = quad/18 = 36408。4mu = 4*36408。
    assert_eq!(グルー幅群(&文書.ページ群[0]), [145632, 145632]);
    assert_eq!(文書.ページ群[0].幅, 3 * 5 * PT + 2 * 145632);

    // 先頭の二項演算子は通常原子に直り、間隔は入らない。
    let 入力 = format!("{}\\shipout\\hbox{{$+x$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    assert!(グルー幅群(&文書.ページ群[0]).is_empty());

    // 数式中の空白は無視される。
    let 入力 = format!("{}\\shipout\\hbox{{$ x  y $}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    assert!(グルー幅群(&文書.ページ群[0]).is_empty());
}

#[test]
fn 上付きと下付きは原典の寸法で移動する() {
    let 入力 = format!("{}\\shipout\\hbox{{$x^2$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    let 節群 = &文書.ページ群[0].節群;
    let 上 = match &節群[1] {
        ノード::箱(箱) => 箱,
        _ => panic!("上付きの箱がありません"),
    };
    // sup2 = 2.5pt、x-height/4 = 1.25pt より大きい。
    assert_eq!(上.移動量, -PT * 5 / 2);
    assert_eq!(上.幅, 5 * PT);

    let 入力 = format!("{}\\shipout\\hbox{{$x_2$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    let 節群 = &文書.ページ群[0].節群;
    let 下 = match &節群[1] {
        ノード::箱(箱) => 箱,
        _ => panic!("下付きの箱がありません"),
    };
    // sub1 = 2.5pt。下付きの高さ 2.5pt は 4/5 x-height より小さい。
    assert_eq!(下.移動量, PT * 5 / 2);
}

#[test]
fn 上下そろったスクリプトは一つの縦箱になる() {
    let 入力 = format!("{}\\shipout\\hbox{{$x_2^1$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    let 節群 = &文書.ページ群[0].節群;
    let 縦 = match &節群[1] {
        ノード::箱(箱) => 箱,
        _ => panic!("スクリプトの箱がありません"),
    };
    assert_eq!(縦.種, 処理::箱種::縦);
    // 上付き baseline は sup2=2.5pt 上、下付きは sub2=1.25pt 下から
    // 4*既定線の間隔を空けるため更に下がる。
    assert_eq!(縦.移動量, 1212416);
    let 間 = 縦
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::カーン { 量, .. } => Some(*量),
            _ => None,
        })
        .unwrap();
    assert_eq!(間, 1310720);
}

#[test]
fn 分数は分子分母の箱と罫を縦に積む() {
    let 入力 = format!("{}\\shipout\\hbox{{${{a\\over b}}$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    let 節群 = &文書.ページ群[0].節群;
    let 外 = match &節群[0] {
        ノード::箱(箱) => 箱,
        _ => panic!("分数の箱がありません"),
    };
    let 分数 = match &外.節群[0] {
        ノード::箱(箱) => 箱,
        _ => panic!("分数の縦箱がありません"),
    };
    assert_eq!(分数.種, 処理::箱種::縦);
    assert_eq!(分数.幅, 5 * PT);
    // height = shift_up + height(a)、depth = depth(b) + shift_down。
    assert_eq!(分数.高さ, 983040);
    assert_eq!(分数.深さ, 573440);
    let 罫 = 分数
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::罫(罫) => Some(*罫),
            _ => None,
        })
        .unwrap();
    assert_eq!(罫.高さ, Some(5 * PT));
    let カーン群: Vec<i32> = 分数
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::カーン { 量, .. } => Some(*量),
            _ => None,
        })
        .collect();
    assert_eq!(カーン群, [327680, 327680]);
}

#[test]
fn 表示数式は中央に寄せ前後に跳びと罰金を置く() {
    // 直前の行が空なので pre_display_size は 2quad 程度になり、中央寄せの
    // 表示数式はそれより右へ始まる。tex.web の after_math はこのとき
    // 短い跳び（abovedisplayshortskip・belowdisplayshortskip）を選ぶ。
    let 入力 = format!(
        "{}\\hsize=100pt \\abovedisplayskip=10pt \\belowdisplayskip=8pt \
         \\abovedisplayshortskip=3pt \\belowdisplayshortskip=2pt \
         \\predisplaypenalty=7 \\postdisplaypenalty=9 \
         \\shipout\\vbox{{$$x$$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = &文書.ページ群[0];
    assert_eq!(箱.高さ, 3 * PT + 5 * PT + 2 * PT);
    assert!(matches!(箱.節群[0], ノード::ペナルティ(7)));
    assert!(matches!(箱.節群[1], ノード::グルー(g) if g.幅 == 3 * PT));
    let 数式 = match &箱.節群[2] {
        ノード::箱(箱) => 箱,
        _ => panic!("表示数式の箱がありません"),
    };
    // half(hsize - width) = half(100pt - 5pt)。
    assert_eq!(数式.移動量, (95 * PT) / 2);
    assert!(matches!(箱.節群[3], ノード::ペナルティ(9)));
    assert!(matches!(箱.節群[4], ノード::グルー(g) if g.幅 == 2 * PT));
}

#[test]
fn 表示数式の跳びは直前の行の幅で長短を選ぶ() {
    // 直前の行が空（pre_display_size = 2quad = 20pt < 47.5pt）なので短い跳び。
    let 短い = format!(
        "{}\\hsize=100pt \\abovedisplayskip=10pt \\belowdisplayskip=8pt \
         \\abovedisplayshortskip=3pt \\belowdisplayshortskip=2pt\n\
         \\shipout\\vbox{{$$x$$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&短い).unwrap();
    let 跳び: Vec<i32> = 文書.ページ群[0]
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::グルー(g) if g.幅 != 0 => Some(g.幅),
            _ => None,
        })
        .collect();
    assert_eq!(跳び, [3 * PT, 2 * PT]);

    // 直前の行が長い（2quad + 12*5pt = 80pt >= 47.5pt）ので通常の跳び。
    let 長い = format!(
        "{}\\hsize=100pt \\abovedisplayskip=10pt \\belowdisplayskip=8pt \
         \\abovedisplayshortskip=3pt \\belowdisplayshortskip=2pt\n\
         \\shipout\\vbox{{xxxxxxxxxxxx$$x$$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&長い).unwrap();
    let 跳び: Vec<i32> = 文書.ページ群[0]
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::グルー(g) if g.幅 != 0 => Some(g.幅),
            _ => None,
        })
        .collect();
    assert_eq!(跳び, [10 * PT, 8 * PT]);
}

#[test]
fn 数式選択は現在の様式の枝を使う() {
    // \mathchoice の四つの枝は、その時点の様式で選ばれる。
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\mathchoice{{x}}{{y}}{{a}}{{b}}$}}\
         \\shipout\\hbox{{$\\displaystyle\\mathchoice{{x}}{{y}}{{a}}{{b}}$}}\
         \\shipout\\hbox{{$x^{{\\mathchoice{{x}}{{y}}{{a}}{{b}}}}$}}\
         \\shipout\\hbox{{$x^{{x^{{\\mathchoice{{x}}{{y}}{{a}}{{b}}}}}}$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 選ばれた: Vec<Vec<char>> = 文書
        .ページ群
        .iter()
        .map(|ページ| {
            let mut 文字 = Vec::new();
            文字群を集める(&ページ.節群, &mut 文字);
            文字
        })
        .collect();
    assert_eq!(
        選ばれた,
        [vec!['y'], vec!['x'], vec!['x', 'a'], vec!['x', 'x', 'b']],
        "本文・表示・スクリプト・スクリプトスクリプトの順に選ぶ"
    );
}

#[test]
fn 式番号は右か左に置き表示を残りに寄せる() {
    // \eqno は式番号を右端へ、\leqno は左端へ置く。
    let 入力 = format!(
        "{}\\hsize=100pt \\shipout\\vbox{{$$x\\eqno 1$$}}\
         \\shipout\\vbox{{$$x\\leqno 1$$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();

    let 右 = 最初の箱(&文書.ページ群[0].節群);
    // half(100pt - 5pt) = 47.5pt だけ右へずらし、式番号まで 42.5pt 空ける。
    assert_eq!(右.移動量, 47 * PT + PT / 2);
    assert_eq!(右.幅, 52 * PT + PT / 2);
    assert!(matches!(右.節群[0], ノード::箱(_)));
    assert!(matches!(右.節群[1], ノード::カーン { 量, .. } if 量 == 42 * PT + PT / 2));
    assert!(matches!(右.節群[2], ノード::箱(_)));

    let 左 = 最初の箱(&文書.ページ群[1].節群);
    assert_eq!(左.移動量, 0);
    assert_eq!(左.幅, 52 * PT + PT / 2);
    assert!(matches!(左.節群[0], ノード::箱(_)));
    assert!(matches!(左.節群[1], ノード::カーン { 量, .. } if 量 == 42 * PT + PT / 2));
    assert!(matches!(左.節群[2], ノード::箱(_)));
}

#[test]
fn 区切り付き分数は左右に区切りを置く() {
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\
         \\shipout\\hbox{{$x\\overwithdelims()x$}}\
         \\shipout\\hbox{{$x\\abovewithdelims()2pt x$}}\\end",
        区切り数式の準備("chainfont"),
        163840,
        167977
    );
    let 文書 = 組版する(&入力).unwrap();

    let 外 = 最初の箱(&文書.ページ群[0].節群);
    // 左の ')' 5pt + 分数 5pt + 右の ')' 5pt。
    assert_eq!(外.幅, 15 * PT);
    assert_eq!(外.高さ, 15 * PT);
    assert_eq!(外.深さ, 10 * PT);
    let 左 = 最初の箱(&外.節群);
    assert_eq!((左.高さ, 左.深さ), (10 * PT, PT * 5 / 2));
    let 分数 = match &外.節群[1] {
        ノード::箱(箱) => 箱,
        _ => panic!("分数の箱がありません"),
    };
    assert_eq!(分数.種, 処理::箱種::縦);

    // \abovewithdelims は区切りの後に太さを読む。
    let 外 = 最初の箱(&文書.ページ群[1].節群);
    let 分数 = match &外.節群[1] {
        ノード::箱(箱) => 箱,
        _ => panic!("分数の箱がありません"),
    };
    let 罫 = 分数
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::罫(罫) => Some(*罫),
            _ => None,
        })
        .unwrap();
    assert_eq!(罫.高さ, Some(2 * PT));
}

#[test]
fn 式番号と数式選択の誤りを診断する() {
    // \eqno は表示数式の中でだけ使える。
    let 入力 = format!("{}\\shipout\\hbox{{$x\\eqno 1$}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
    // 表示数式を閉じる `$` がもう一つ必要。
    let 入力 = format!("{}\\shipout\\vbox{{$$x\\eqno 1$}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
    // \mathchoice は四つの群を必要とする。
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\mathchoice{{x}}{{y}}{{a}}$}}\\end",
        数式の準備()
    );
    assert!(組版する(&入力).is_err());
}

fn 文字群を集める(節群: &[ノード], 出力: &mut Vec<char>) {
    for 節 in 節群 {
        match 節 {
            ノード::文字 { 文字, .. } => 出力.push(*文字),
            ノード::箱(箱) => 文字群を集める(&箱.節群, 出力),
            _ => {}
        }
    }
}

#[test]
fn 数学コードと族の選択を反映する() {
    // `+` を二項演算子（族2）にする。0x222B = 8747。
    let 入力 = format!(
        "{}\\mathcode`+=8747 \\thinmuskip=3mu \\medmuskip=4mu\n\\shipout\\hbox{{$x+y$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    assert_eq!(グルー幅群(&文書.ページ群[0]), [145632, 145632]);

    // 英字の既定 mathcode は可変族（族1）。\fam が族を上書きする。
    let 入力 = "\\font\\mf=testfont\\font\\wf=widefont\\mf
\
        \\textfont0=\\mf \\textfont1=\\wf \\textfont2=\\mf \\textfont3=\\mf
\
        \\shipout\\hbox{{$A$}}\\shipout\\hbox{{${\\fam=0 A}$}}\\end";
    let 文書 = 組版する(入力).unwrap();
    let 族1 = &文書.ページ群[0].節群[0];
    let 族0 = &文書.ページ群[1].節群[0];
    assert!(matches!(族1, ノード::文字 { 字体: 1, .. }));
    assert!(matches!(族0, ノード::文字 { 字体: 0, .. }));
    assert_eq!(文書.ページ群[0].幅, PT * 15 / 2);
    assert_eq!(文書.ページ群[1].幅, 5 * PT);
}

#[test]
fn 数式文字定義を数式の原子に使う() {
    // \mathchardef は math_given の意味を作り、数式では \mathchar と同じ原子になる。
    let 入力 = format!(
        "{}\\mathchardef\\a=\"141 \\mathchardef\\b=\"232B\n\\shipout\\hbox{{$\\a+\\b$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 文字群: Vec<char> = 文書.ページ群[0]
        .節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::文字 { 文字, .. } => Some(*文字),
            _ => None,
        })
        .collect();
    // \a は族1の A、+ は既定の mathcode の +、\b は族3の +。
    assert_eq!(文字群, ['A', '+', '+']);
    // 内部値としては chr をそのまま返す（tex.web の scan_something_internal）。
    let 入力 = format!(
        "{}\\mathchardef\\a=\"141 \\immediate\\write16{{\\the\\a}}\\shipout\\hbox{{}}\\end",
        数式の準備()
    );
    let mut 記録 = knutex::書き出し::記録::default();
    処理::組版して書き出す(&入力, |_| Ok(試験字体()), &mut 記録).unwrap();
    assert_eq!(記録.取る(16), "321");
}

#[test]
fn 数式をDVIへ往復する() {
    let 入力 = format!("{}\\shipout\\hbox{{$x^2$}}\\end", 数式の準備());
    let 文書 = 組版する(&入力).unwrap();
    let tfm = 試験字体();
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    let 読込 = 版面::読み込む(&バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), &tfm).unwrap())
    })
    .unwrap();
    let 文字群 = &読込.ページ群[0].文字群;
    assert_eq!(文字群.len(), 2);
    assert_eq!(文字群[1].位置.x - 文字群[0].位置.x, 5 * PT);
    assert_eq!(文字群[0].位置.y - 文字群[1].位置.y, PT * 5 / 2);
}

#[test]
fn 数式の誤りを診断する() {
    // 数式フォントがない。
    assert!(組版する(r"\font\mf=testfont\mf\shipout\hbox{$x$}\end").is_err());
    // 数式の中の余分な閉じる組。
    let 入力 = format!("{}\\shipout\\hbox{{$x}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
    // 上付きの二重指定。
    let 入力 = format!("{}\\shipout\\hbox{{$x^1^2$}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
}

#[test]
fn 段落中の表示数式は段落を分ける() {
    let 入力 = format!(
        "{}\\hsize=100pt \\shipout\\vbox{{ab$$x$$ab}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = &文書.ページ群[0];
    let 数式箱 = 箱
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::箱(b) if b.移動量 != 0 => Some(b),
            _ => None,
        })
        .unwrap();
    // 表示数式は hsize の中央。
    assert_eq!(数式箱.移動量, (95 * PT) / 2);
    // 前後の段落はそれぞれ1行になる。
    let 行数 = 箱
        .節群
        .iter()
        .filter(|節| matches!(節, ノード::箱(b) if b.移動量 == 0))
        .count();
    assert_eq!(行数, 2);
}

fn 区切り字体(文字情報: &[(u8, u8, usize)], 拡張片: &[(u8, [u8; 4])]) -> Vec<u8> {
    let 字形群 = [
        ('x', 5 * PT, 5 * PT, 0),
        ('(', PT * 5 / 2, PT, 0),
        (')', 5 * PT, 10 * PT, PT * 5 / 2),
    ]
    .map(|(文字, 幅, 高さ, 深さ)| 字幅::出力字形 {
        文字: 文字 as u8,
        幅,
        高さ,
        深さ,
    })
    .to_vec();
    let mut パラメータ = vec![0_i32; 22];
    パラメータ[4] = 5 * PT; // x-height
    パラメータ[5] = 10 * PT; // quad
    パラメータ[7] = 5 * PT; // default rule thickness
    パラメータ[19] = 5 * PT; // delim1
    パラメータ[20] = PT * 5 / 2; // delim2
    パラメータ[21] = PT * 5 / 2; // axis height
    字幅::書き出す(
        &字形群,
        &字幅::出力設定 {
            設計寸法: 10 * PT,
            検査値: None,
            パラメータ,
            メトリック: 字幅::メトリック設定 {
                文字情報: 文字情報
                    .iter()
                    .map(|&(文字, タグ, 残り)| (文字, (タグ, 残り)))
                    .collect(),
                拡張片: 拡張片.iter().copied().collect(),
                ..Default::default()
            },
        },
    )
    .unwrap()
}

fn スキュー字体() -> Vec<u8> {
    // 文字0が実在し、'a' の lig/kern はスキュー文字0へのカーン 3pt を持つ。
    let 字形群 = [
        ('\0', 5 * PT, 5 * PT, 0),
        ('+', 5 * PT, PT * 5 / 2, PT * 5 / 4),
        ('a', 5 * PT, 5 * PT, 0),
    ]
    .map(|(文字, 幅, 高さ, 深さ)| 字幅::出力字形 {
        文字: 文字 as u8,
        幅,
        高さ,
        深さ,
    })
    .to_vec();
    let mut パラメータ = vec![0_i32; 22];
    パラメータ[4] = 5 * PT; // x-height
    パラメータ[5] = 10 * PT; // quad
    パラメータ[7] = 5 * PT; // default rule thickness
    パラメータ[21] = PT * 5 / 2; // axis height
    字幅::書き出す(
        &字形群,
        &字幅::出力設定 {
            設計寸法: 10 * PT,
            検査値: None,
            パラメータ,
            メトリック: 字幅::メトリック設定 {
                文字情報: [(b'a', (1, 0))].into(),
                ラベル群: vec![(0, b'a')],
                合字命令: vec![[128, 0, 128, 0]],
                カーン群: vec![3 * PT],
                ..Default::default()
            },
        },
    )
    .unwrap()
}

fn 区切り数式の準備(字体名: &str) -> String {
    let mut s = format!("\\font\\df={字体名}\\df\n");
    for 種 in ["textfont", "scriptfont", "scriptscriptfont"] {
        for 族 in 0..=3 {
            s.push_str(&format!("\\{種}{族}=\\df "));
        }
    }
    s
}

fn 最初の箱(節群: &[ノード]) -> &処理::箱 {
    節群
        .iter()
        .find_map(|節| match 節 {
            ノード::箱(b) => Some(b),
            _ => None,
        })
        .expect("箱がありません")
}

fn 箱のカーン群(箱: &処理::箱) -> Vec<i32> {
    箱.節群
        .iter()
        .filter_map(|節| match 節 {
            ノード::カーン { 量, .. } => Some(*量),
            _ => None,
        })
        .collect()
}

#[test]
fn 左右の区切りは中身の高さに合わせて段階を選ぶ() {
    // '(' は次の大きさの ')' へ連鎖する。中身 x の高さでは '(' は小さすぎる。
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        区切り数式の準備("chainfont"),
        163840,
        167977
    );
    let 文書 = 組版する(&入力).unwrap();
    let 内 = 最初の箱(&文書.ページ群[0].節群);
    assert_eq!(内.幅, 15 * PT);
    let 左 = 最初の箱(&内.節群);
    assert_eq!((左.幅, 左.高さ, 左.深さ), (5 * PT, 10 * PT, PT * 5 / 2));
    // shift_amount = half(10pt-2.5pt) - axis(2.5pt)。
    assert_eq!(左.移動量, PT * 5 / 4);

    // 区切り因子を小さく、不足を大きくすると、小さい方の '(' で足りる。
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\\delimiterfactor=1 \
         \\delimitershortfall=10pt \\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        区切り数式の準備("chainfont"),
        163840,
        167977
    );
    let 文書 = 組版する(&入力).unwrap();
    let 左 = 最初の箱(&最初の箱(&文書.ページ群[0].節群).節群);
    assert_eq!((左.幅, 左.高さ), (PT * 5 / 2, PT));
    assert_eq!(左.移動量, -2 * PT);
}

#[test]
fn 区切りの大きい方の欄も試す() {
    // 小さい欄は族0の '('、大きい欄は族1の ')'。
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        区切り数式の準備("chainfont"),
        164137,
        164137
    );
    let 文書 = 組版する(&入力).unwrap();
    let 左 = 最初の箱(&最初の箱(&文書.ページ群[0].節群).節群);
    assert_eq!((左.幅, 左.高さ), (5 * PT, 10 * PT));
}

#[test]
fn 拡張文字の区切りを積む() {
    // '(' は拡張文字で、繰返し部品は x。
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        区切り数式の準備("extfont"),
        163840,
        167977
    );
    let 文書 = 組版する(&入力).unwrap();
    let 左 = 最初の箱(&最初の箱(&文書.ページ群[0].節群).節群);
    assert_eq!(左.種, 処理::箱種::縦);
    // 繰返し部品 x は高さ5pt・深さ0。4.5pt には1個で足りる。
    assert_eq!((左.幅, 左.高さ, 左.深さ), (5 * PT, 5 * PT, 0));
    let 部品 = 最初の箱(&左.節群);
    assert!(matches!(部品.節群[0], ノード::文字 { 文字: 'x', .. }));
}

#[test]
fn 根号は核を上棒で覆う() {
    // \sqrt は plain.tex と同じく \radical に区切りコードを渡すマクロ。
    // 163880 = 小 0:40, 大 0:40。
    let 入力 = format!(
        "{}\\def\\sqrt{{\\radical 163880 }}\\shipout\\hbox{{$\\sqrt a$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = 最初の箱(&文書.ページ群[0].節群);
    // tex.web の hpack は shift_amount を高さ・深さへ回すので、上へ
    // 11.25pt ずらした区切りの深さ2.5ptは外側の深さに残らない。
    assert_eq!((箱.幅, 箱.高さ, 箱.深さ), (PT * 15 / 2, 1392640, 0));
    let 区切り = 最初の箱(&箱.節群);
    // shift = -(height(a)+clr) = -(5pt+6.25pt)。
    assert_eq!(区切り.移動量, -737280);
    let 上棒 = match &箱.節群[1] {
        ノード::箱(b) => b,
        _ => panic!("上棒がありません"),
    };
    assert_eq!(上棒.高さ, 1392640);
    // [kern 5pt, rule 5pt, kern 6.25pt, a]。
    assert_eq!(箱のカーン群(上棒), [5 * PT, 409600]);
    let 罫 = 上棒
        .節群
        .iter()
        .find_map(|節| match 節 {
            ノード::罫(罫) => Some(*罫),
            _ => None,
        })
        .unwrap();
    assert_eq!(罫.高さ, Some(5 * PT));
}

#[test]
fn 数式アクセントは核の上に置く() {
    // 555 = 族2の '+'。
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\mathaccent 555 a$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = 最初の箱(&文書.ページ群[0].節群);
    assert_eq!((箱.幅, 箱.高さ), (5 * PT, 5 * PT));
    // 高さを核に合わせるため先頭に kern 1.25pt を足す。
    assert!(matches!(箱.節群[0], ノード::カーン { 量, 明示: true } if 量 == PT * 5 / 4));
    let アクセント = 最初の箱(&箱.節群[1..]);
    assert_eq!(
        (アクセント.幅, アクセント.高さ, アクセント.移動量),
        (0, PT * 5 / 2, 0)
    );
    assert!(matches!(箱.節群[2], ノード::カーン { 量: -327680, .. }));

    // 下付きがあるときは核と下付きをまとめた箱の上に置く。
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\mathaccent 555 a_2$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = 最初の箱(&文書.ページ群[0].節群);
    assert_eq!((箱.幅, 箱.高さ), (10 * PT, 5 * PT));
}

#[test]
fn 中央揃えは軸に合わせる() {
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\vcenter{{\\hbox{{y}}}}$}}\\end",
        数式の準備()
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = 最初の箱(&文書.ページ群[0].節群);
    // delta = 5pt+1.25pt。height = axis(2.5pt)+half(delta)、depth = 残り。
    assert_eq!((箱.幅, 箱.高さ, 箱.深さ), (5 * PT, 368640, 40960));
}

#[test]
fn 区切りをDVIへ往復する() {
    let 入力 = format!(
        "{}\\delcode`(={} \\delcode`)={}\\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        数式の準備(),
        163880,
        167977
    );
    let 文書 = 組版する(&入力).unwrap();
    let tfm = 試験字体();
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    let 読込 = 版面::読み込む(&バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), &tfm).unwrap())
    })
    .unwrap();
    let 文字群 = &読込.ページ群[0].文字群;
    assert_eq!(文字群.len(), 3);
    assert_eq!(文字群[1].位置.x - 文字群[0].位置.x, PT * 5 / 2);
    assert_eq!(文字群[2].位置.x - 文字群[1].位置.x, 5 * PT);
    // 区切りは軸に合わせて 1.25pt 上へ寄る（DVI の縦位置は下向きが正）。
    assert_eq!(文字群[0].位置.y - 文字群[1].位置.y, -PT * 5 / 4);
}

#[test]
fn 区切りと根号の誤りを診断する() {
    // \right がない。
    let 入力 = format!("{}\\shipout\\hbox{{$\\left( x$}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
    // 対応しない \right。
    let 入力 = format!("{}\\shipout\\hbox{{$x\\right)$}}\\end", 数式の準備());
    assert!(組版する(&入力).is_err());
    // 区切りコードのない文字。
    let 入力 = format!(
        "{}\\shipout\\hbox{{$\\left( x \\right)$}}\\end",
        数式の準備()
    );
    assert!(組版する(&入力).is_err());
}

#[test]
fn アクセントはスキュー文字のカーンだけ右へ寄る() {
    // 'a' の lig/kern はスキュー文字 0 へのカーン 3pt。
    let 入力 = format!(
        "{}\\skewchar\\df=0 \\shipout\\hbox{{$\\mathaccent 555 a$}}\\end",
        区切り数式の準備("skewfont")
    );
    let 文書 = 組版する(&入力).unwrap();
    let 箱 = 最初の箱(&文書.ページ群[0].節群);
    let アクセント = 最初の箱(&箱.節群[1..]);
    // s=3pt、half(5pt-5pt)=0。
    assert_eq!(アクセント.移動量, 3 * PT);
}

#[test]
fn 数式の文字番号は数式コードを通る() {
    // tex.web の mmode+char_num: scan_char_num の後 set_math_char(ho(math_code(cur_chr)))。
    let 参照 = 組版する(&format!("{}\\shipout\\hbox{{$A$}}\\end", 数式の準備())).unwrap();
    let 実測 = 組版する(&format!(
        "{}\\shipout\\hbox{{$\\char65$}}\\end",
        数式の準備()
    ))
    .unwrap();
    assert_eq!(実測.ページ群[0].幅, 参照.ページ群[0].幅);
    assert_eq!(実測.ページ群[0].高さ, 参照.ページ群[0].高さ);
    assert_eq!(実測.ページ群[0].深さ, 参照.ページ群[0].深さ);
}
