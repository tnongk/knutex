//! 最小METAFONTサブセットの解析と点描。
use knutex::{mf, エラー};

const SIMPLE: &str = r#"
% A very small METAFONT subset font for knutex.
beginchar("A", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (0,0) -- (w/2,h) -- (w,0);
draw (w/6,h*0.35) -- (w*5/6,h*0.35);
endchar;

beginchar("V", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (0,h) -- (w/2,0) -- (w,h);
endchar;

beginchar("H", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (0,0) -- (0,h);
draw (w,0) -- (w,h);
draw (0,h/2) -- (w,h/2);
endchar;

beginchar("O", 6pt#, 7pt#, 0pt);
pickup pencircle scaled 0.8pt;
draw (w/2,h){1,0} .. {0,-1}(w,h/2) .. {-1,0}(w/2,0) .. {0,1}(0,h/2) .. cycle;
endchar;
"#;

#[test]
fn 最小サブセットの字形を読む() {
    let 字形群 = mf::読み込む(SIMPLE).unwrap();
    assert_eq!(字形群.len(), 4);
    let a = &字形群[&'A'];
    assert_eq!((a.幅, a.高さ, a.深さ), (6 * 65536, 7 * 65536, 0));
    assert_eq!(a.図形.len(), 3);
    assert!(matches!(a.図形[0], mf::図形::線分 { .. }));
    assert_eq!(字形群[&'V'].図形.len(), 2);
    assert_eq!(字形群[&'H'].図形.len(), 3);
    assert!(!字形群[&'O'].図形.is_empty());
}

#[test]
fn 直線字形を点描する() {
    let 字形群 = mf::読み込む(SIMPLE).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.幅 > 0 && 点描.高さ > 0);
    assert!(点描.黒画素数() > 10);
    assert!(点描.最小x < 0.0 && 点描.最大x() > 6.0);
    assert!(点描.最小y < 0.0 && 点描.最大y() > 7.0);
    assert_eq!(点描.画素.len(), 点描.幅 * 点描.高さ);
    // ペン幅0.8ptは72dpiでは1画素に満たず、辺の数字化で消える画素がある。
    // 1画素を確実に超える150dpiで線の付き方を確かめる。
    let h = mf::点描する(&字形群[&'H'], 150).unwrap();
    assert!(h.黒画素数() > 10);
    let o = mf::点描する(&字形群[&'O'], 150).unwrap();
    assert!(o.黒画素数() > h.黒画素数() / 2, "{}", o.黒画素数());
}

#[test]
fn 未対応構文と不正な数値を拒む() {
    for 入力 in [
        r#"beginchar("A", 6pt, 7pt, 0pt); draw (0,0) -- (x,1); endchar;"#,
        r#"beginchar("A", 6pt, 7pt, 0pt); draw (0,0) -- (1/0,1); endchar;"#,
        r#"beginchar("AB", 6pt, 7pt, 0pt); endchar;"#,
        r#"beginchar("A", 6pt, 7pt, 0pt);"#,
        r#"input plain.mf;"#,
        r#"beginchar("A", 6pt, 7pt, 0pt); endchar; beginchar("A", 6pt, 7pt, 0pt); endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
    assert!(
        mf::点描する(
            &mf::字形 {
                文字: 'A',
                幅: 65536,
                高さ: 65536,
                深さ: 0,
                図形: Vec::new(),
            },
            0
        )
        .is_err()
    );
}

#[test]
fn 小数と単位をscaledへ丸める() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 1pt, 2pt, 0pt);
draw (0.1pt,0.5) -- (1pt,2pt);
endchar;"#,
    )
    .unwrap();
    let a = &字形群[&'A'];
    assert_eq!((a.幅, a.高さ), (65536, 131072));
    let mf::図形::線分 {
        始点, 終点, 太さ
    } = &a.図形[0]
    else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (6554, 32768));
    assert_eq!((終点.x, 終点.y), (65536, 131072));
    assert_eq!(*太さ, 32768);
}

#[test]
fn 方向指定が曲線の制御点を変える() {
    let 無指定 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0) .. (1pt,0) .. (2pt,1pt); endchar;"#,
    )
    .unwrap();
    let 指定 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0){0,1} .. (1pt,0) .. (2pt,1pt); endchar;"#,
    )
    .unwrap();
    assert_ne!(無指定[&'A'].図形, 指定[&'A'].図形);
}

#[test]
fn 点の前後の方向指定を別々に持つ() {
    // mf.webは入ってくる側と出ていく側を別に保存する。直後の指定は出ていく接線。
    let (点, _) = 操作後の線分(
        "path p; p := {1,0}(0,0){0,1}..(1pt,0); draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(0,0);",
    );
    assert!(点.y > 0, "{点:?}");
    let (点, _) = 操作後の線分(
        "path p; p := {1,0}(0,0)..(1pt,0); draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(0,0);",
    );
    assert_eq!(点.y, 0, "{点:?}");
}

#[test]
fn 張力が曲線の制御点を変える() {
    let 標準 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0) .. (1pt,1pt) .. (2pt,0); endchar;"#,
    )
    .unwrap();
    let 強 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0) .. tension 2 .. (1pt,1pt) .. (2pt,0); endchar;"#,
    )
    .unwrap();
    let 左右 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0) .. tension 1 and 2 .. (1pt,1pt) .. (2pt,0); endchar;"#,
    )
    .unwrap();
    assert_ne!(標準[&'A'].図形, 強[&'A'].図形);
    assert_ne!(標準[&'A'].図形, 左右[&'A'].図形);
    assert!(
        mf::読み込む(
            r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0) .. tension 0 .. (1pt,1pt); endchar;"#,
        )
        .is_err()
    );
}

#[test]
fn curl指定を受理する() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0){curl 1} .. (1pt,1pt){curl 2}; endchar;"#,
    )
    .unwrap();
    assert!(!字形群[&'A'].図形.is_empty());
}

#[test]
fn 長さとスカラーの次元を検査する() {
    for 入力 in [
        r#"beginchar("A", 1, 2pt, 0pt); endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); pickup pencircle scaled 1; endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); draw (0,0) .. tension 1pt .. (1pt,1pt); endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); draw (0,0){curl 1pt} .. (1pt,1pt); endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); draw (0deg,0) -- (1pt,1pt); endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); x := w + 1; endchar;"#,
        r#"beginchar("A", 1pt, 2pt, 0pt); x := w * w; endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
    // 座標のScalar/Length混在はMETAFONT互換のため許す。
    assert!(
        mf::読み込む(
            r#"beginchar("A", 1pt, 2pt, 0pt); draw (0,h) -- (w/2,0) -- (w,h); endchar;"#,
        )
        .is_ok()
    );
}

#[test]
fn pathとclosedpathの意味型を検査する() {
    let 正常 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
path p; p := (0,0) -- (1pt,0) -- (1pt,1pt);
draw p;
path r; r := (0,0) -- (1pt,0) -- cycle; r := (0,0) -- (1pt,0);
closedpath q; q := (0,0) -- (1pt,0) -- (1pt,1pt) -- cycle;
fill q;
endchar;"#,
    )
    .unwrap();
    assert!(!正常[&'A'].図形.is_empty());

    for 入力 in [
        r#"beginchar("A", 2pt, 2pt, 0pt); fill (0,0) -- (1pt,0) -- (1pt,1pt); endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); path p; p := (0,0) -- (1pt,0); fill p; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); closedpath q; q := (0,0) -- (1pt,0); endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); path p; p := (0,0) -- (1pt,0); x := p + 1; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); path p; p := (0,0) -- (1pt,0); p := 1; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); closedpath q; fill q; endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
}

#[test]
fn 経路の変換と連結() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 3pt, 3pt, 0pt);
path p; p := (0,0) -- (1pt,0);
p := p scaled 2;
p := p shifted (1pt,1pt);
draw p;
closedpath q; q := p & (2pt,1pt) -- (2pt,2pt) -- cycle;
fill q;
endchar;"#,
    )
    .unwrap();
    let a = &字形群[&'A'];
    assert!(a.図形.iter().any(|図形| matches!(
        図形,
        mf::図形::線分 { 始点, 終点, .. }
            if 始点.x == 65536 && 始点.y == 65536
                && 終点.x == 3 * 65536 && 終点.y == 65536
    )));
    assert!(
        a.図形
            .iter()
            .any(|図形| matches!(図形, mf::図形::多角形 { .. }))
    );

    for 入力 in [
        r#"beginchar("A", 2pt, 2pt, 0pt); path p; p := (0,0) -- (1pt,0); p := p scaled 1pt; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); closedpath p; p := (0,0) -- (1pt,0) -- cycle; p := p & (1pt,0) -- (2pt,0); endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
}

#[test]
fn 経路の回転() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
path p; p := (0,0) -- (1pt,0); p := p rotated 90deg; draw p;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), (0, 65536));
}

#[test]
fn 点とベクトルをshiftedに使う() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 3pt, 3pt, 0pt);
point p; p := (1pt,2pt);
vector v; v := (1pt,0pt);
path q; q := (0,0) -- (1pt,0);
q := q shifted p;
q := q shifted v;
draw q;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (2 * 65536, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (3 * 65536, 2 * 65536));

    for 入力 in [
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; p := 1; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; p := (1pt,2pt); w := p; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); path q; q := (0,0) -- (1pt,0); q := q shifted 1; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; p := (1pt,2pt); w := p; endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
}

#[test]
fn 点とベクトルの加減算とスカラー倍() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 4pt, 0pt);
point a, b; vector v;
a := (0,0); b := (2pt,1pt);
v := b - a;
a := a + v;
v := 2 * v;
v := v / 2;
path q; q := (0,0) -- (1pt,0);
q := q shifted v;
draw q;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (2 * 65536, 65536));
    assert_eq!((終点.x, 終点.y), (3 * 65536, 65536));

    for 入力 in [
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; vector v; p := (1pt,1pt); v := (1pt,0); v := v - p; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); vector v; v := (1pt,1pt); v := v * 2pt; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; vector v; p := v; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; vector v; v := p; endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
}

#[test]
fn 点の加減乗除は共通の値で優先順位を保つ() {
    // 乗除は加減より強く、同じ段は左からまとめる。
    let (a, _) = 操作後の線分(
        "pair p; p := 2 * (1pt,2pt) + 3 * (4pt,5pt) - (1pt,1pt); draw p--p;",
    );
    assert_eq!((a.x, a.y), (13 * 65536, 18 * 65536));
    let (a, _) = 操作後の線分("pair p; p := (1pt,2pt) / 2 * 3; draw p--p;");
    assert_eq!((a.x, a.y), (98304, 196608));
    // 括弧はまとまりを変える。
    let (a, _) = 操作後の線分("pair p; p := 2 * ((1pt,2pt) + (3pt,4pt)); draw p--p;");
    assert_eq!((a.x, a.y), (8 * 65536, 12 * 65536));
    let (a, _) = 操作後の線分("pair p; p := ((1pt,2pt) + (3pt,4pt)) * 2; draw p--p;");
    assert_eq!((a.x, a.y), (8 * 65536, 12 * 65536));
}

#[test]
fn 点の内積と外積を共通の値で評価する() {
    let (a, _) = 操作後の線分(
        "primarydef w dot z = (xpart w * xpart z + ypart w * ypart z) enddef;
         primarydef w cross z = (xpart w * ypart z - ypart w * xpart z) enddef;
         pair p,q; p := (1pt,2pt); q := (3pt,4pt);
         numeric n,m; n := p dot q; m := (1pt,2pt) cross (3pt,4pt);
         draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (11 * 65536, -2 * 65536));
    // 演算子は加減より強く結合する。
    let (a, _) = 操作後の線分(
        "primarydef w dot z = (xpart w * xpart z + ypart w * ypart z) enddef;
         numeric n; n := (1pt,2pt) dot (3pt,4pt) + 5; draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 16 * 65536);
    let (a, _) = 操作後の線分(
        "primarydef w dot z = (xpart w * xpart z + ypart w * ypart z) enddef;
         numeric n; n := 1 + (2pt,3pt) dot (4pt,5pt); draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 24 * 65536);
    // expr 引数の区切りは、点の括弧の中のカンマを取らない。
    let (a, _) = 操作後の線分(
        "primarydef w dot z = (xpart w * xpart z + ypart w * ypart z) enddef;
         vardef add(expr a,b) = a + b enddef;
         numeric n; n := add((1pt,2pt) dot (3pt,4pt), 5); draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 16 * 65536);
}

#[test]
fn 座標の取り出しは点の式の境界で止まる() {
    // xpart は直後の primary だけを取り、後続の加減は外側で行う。
    let (a, _) = 操作後の線分(
        "pair p; p := (1pt,2pt); numeric n; n := xpart p + 1/2; draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 98304);
    let (a, _) = 操作後の線分(
        "pair p; p := (1pt,2pt); numeric n; n := xpart (p + (1,1)); draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 2 * 65536);
    let (a, _) = 操作後の線分(
        "numeric n; n := xpart (1pt,2pt) + ypart (3pt,4pt); draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 5 * 65536);
    // 入れ子の括弧と媒介 a[b,c]。
    let (a, _) = 操作後の線分("pair p; p := ((1pt,2pt)); draw p--p;");
    assert_eq!((a.x, a.y), (65536, 131072));
    let (a, _) = 操作後の線分("pair p; p := 0.5[(0,0),(4pt,4pt)]; draw p--p;");
    assert_eq!((a.x, a.y), (2 * 65536, 2 * 65536));
}

#[test]
fn 点と数値の混ざった演算を拒む() {
    for 本体 in [
        "pair p; p := (1pt,2pt) + 3;",
        "pair p; p := (1pt,2pt) * (3pt,4pt);",
        "numeric n; n := xpart 3;",
        "pair p; p := (1pt,2pt) / (3pt,4pt);",
    ] {
        assert!(
            mf::読み込む(&format!(
                r#"beginchar("A", 8pt, 8pt, 0pt); {本体} endchar;"#
            ))
            .is_err(),
            "{本体}"
        );
    }
}

#[test]
fn 経路の連接は共通の値で点と経路をまとめる() {
    // 点だけの連接は1点の経路に変換してからつなぐ。
    let (a, _) = 操作後の線分(
        "path p; p := (0,0)..(1pt,0)..(2pt,1pt); draw (xpart point 2 of p, ypart point 2 of p)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 65536));
    // 経路の左辺に点を足せる。
    let (a, _) = 操作後の線分(
        "path p; p := (0,0)--(1pt,0); p := p .. (2pt,1pt); draw (xpart point 2 of p, ypart point 2 of p)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 65536));
    // & は点を1点の経路として継ぐ。
    let (a, _) = 操作後の線分(
        "path p,q; p := (0,0)--(1pt,0); q := p & (2pt,2pt); draw (xpart point 2 of q, ypart point 2 of q)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 2 * 65536));
    // 連接は加減より弱い。
    let (a, _) = 操作後の線分(
        "path p; p := (0,0) -- (1pt,0) + (1pt,1pt); draw (xpart point 1 of p, ypart point 1 of p)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 65536));
    // 括弧は連接のまとまりを変える。
    let (a, _) = 操作後の線分(
        "path p; p := ((0,0) -- (1pt,0)); draw (xpart point 1 of p, ypart point 1 of p)--(0,0);",
    );
    assert_eq!((a.x, a.y), (65536, 0));
    // 連接は expr 引数の区切りを越えない。
    let (a, _) = 操作後の線分(
        "def firstpoint(expr p) = point 0 of p enddef;
         draw (xpart firstpoint((1pt,2pt) -- (3pt,4pt)), ypart firstpoint((1pt,2pt) -- (3pt,4pt)))--(0,0);",
    );
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
    // 閉経路には開経路を継げない。
    assert!(
        mf::読み込む(
            r#"beginchar("A", 2pt, 2pt, 0pt); closedpath p; p := (0,0) -- (1pt,0) -- cycle; p := p & (1pt,0) -- (2pt,0); endchar;"#
        )
        .is_err()
    );
}

#[test]
fn 三点リーダは値の連接で張力一の曲線になる() {
    let 制御 = |本体: &str| {
        let (点, _) = 操作後の線分(&format!(
            "def ... = .. tension atleast 1 .. enddef; path p; p := (0,0){本体}(10,10); draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(0,0);"
        ));
        (点.x, 点.y)
    };
    assert_eq!(制御("..."), 制御("..tension 1.."));
}

#[test]
fn マクロの戻り値は共通の値として優先順位を保つ() {
    // vardef の戻り値は数値・点のどちらも同じ式走査で読み、後続の演算と結合する。
    let (a, _) = 操作後の線分("vardef f=2 enddef; n:=1+f*3; draw (n,0)--(n,0);");
    assert_eq!(a.x, 7 * 65536);
    let (a, _) = 操作後の線分("vardef f=2 enddef; n:=(1+f)*3; draw (n,0)--(n,0);");
    assert_eq!(a.x, 9 * 65536);
    // 媒介 a[b,c] の a にも戻り値を使える。
    let (a, _) = 操作後の線分("vardef f=2 enddef; n:=f[0,4]; draw (n,0)--(n,0);");
    assert_eq!(a.x, 8 * 65536);
    // 点を返すマクロも乗除の右に出せる。
    let (a, _) = 操作後の線分("vardef f=(1pt,2pt) enddef; pair p; p:=2*f; draw p--p;");
    assert_eq!((a.x, a.y), (2 * 65536, 4 * 65536));
}

#[test]
fn マクロの戻り値は引数と括弧の境界を越えない() {
    // expr 引数の区切りは、マクロの戻り値の中のカンマを取らない。
    let (a, _) = 操作後の線分(
        "vardef pv=(1pt,2pt) enddef; vardef sum(expr a,b)=a+b enddef; pair r; r:=sum(pv,(3pt,4pt)); draw r--r;",
    );
    assert_eq!((a.x, a.y), (4 * 65536, 6 * 65536));
    // 入れ子の呼出しは戻り値を一度ずつ評価する。
    let (a, _) = 操作後の線分("vardef f(expr v)=v+1 enddef; n:=f(f(1)); draw (n,0)--(n,0);");
    assert_eq!(a.x, 3 * 65536);
    // 戻り値の点は接続の右辺にも置ける。
    let (a, _) = 操作後の線分(
        "vardef f=(2pt,1pt) enddef; path p; p:=(0,0)..f; draw (xpart point 1 of p, ypart point 1 of p)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 65536));
    // 変換を返すマクロも共通の値から変換として取り出す。
    let (始点, 終点) = 操作後の線分(
        "vardef f=transform t; t:=identity scaled 2; t enddef; path p; p:=(1pt,1pt)--(2pt,2pt); p:=p transformed f; draw p;",
    );
    assert_eq!((始点.x, 始点.y), (2 * 65536, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (4 * 65536, 4 * 65536));
    // 文脈に合わない戻り値は診断する。
    for 本体 in [
        "vardef f=(1pt,2pt) enddef; n:=1+f;",
        "vardef f=(0,0)--(2pt,0) enddef; n:=1+f;",
        "vardef f=2 enddef; pair p; p:=f+(1,1);",
    ] {
        assert!(
            mf::読み込む(&format!(
                r#"beginchar("A", 2pt, 2pt, 0pt); {本体} endchar;"#
            ))
            .is_err(),
            "{本体}"
        );
    }
}

#[test]
fn 変換型とtransformed() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 4pt, 0pt);
transform T; T := identity scaled 2;
path q; q := (0,0) -- (1pt,0);
q := q transformed T;
draw q;
point p; p := (1pt,0);
T := identity rotated 90deg;
p := p transformed T;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), (2 * 65536, 0));

    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 4pt, 0pt);
transform T; T := identity shifted (1pt,1pt);
point p; p := (1pt,0);
p := p transformed T;
path q; q := (0,0) -- (1pt,0);
q := q transformed T;
draw q;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (65536, 65536));
    assert_eq!((終点.x, 終点.y), (2 * 65536, 65536));

    for 入力 in [
        r#"beginchar("A", 2pt, 2pt, 0pt); transform T; T := (1pt,1pt); endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); transform T; T := identity scaled 1pt; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); transform T; T := identity rotated 1pt; endchar;"#,
        r#"beginchar("A", 2pt, 2pt, 0pt); point p; p := (1pt,0); p := p transformed 1; endchar;"#,
    ] {
        assert!(mf::読み込む(入力).is_err(), "{入力}");
    }
}

#[test]
fn 変換の回転と閉路の保持() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 4pt, 0pt);
transform T; T := identity rotated 90deg;
point p; p := (1pt,0);
p := p transformed T;
closedpath q; q := (0,0) -- (1pt,0) -- (1pt,1pt) -- cycle;
q := q transformed T;
fill q;
endchar;"#,
    )
    .unwrap();
    assert!(
        字形群[&'A']
            .図形
            .iter()
            .any(|図形| matches!(図形, mf::図形::多角形 { .. }))
    );
}

#[test]
fn mfのinputを読み込む() {
    const COMMON: &str = r#"numeric shift; shift := 1pt;"#;
    let 本体 = r#"input common;
beginchar("O", 2pt, 2pt, 0pt);
draw (0,0) -- (shift, shift);
endchar;"#;
    let mut 読み込み = |名前: &str| -> Result<String, エラー> {
        if 名前 == "common" || 名前 == "common.mf" {
            Ok(COMMON.to_owned())
        } else {
            Err(エラー::新規(format!("見つかりません: {名前}")))
        }
    };
    let 字形群 = mf::読み込むと読み込み(本体, &mut 読み込み).unwrap();
    assert!(字形群.contains_key(&'O'));
    let mf::図形::線分 { 終点, .. } = &字形群[&'O'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((終点.x, 終点.y), (65536, 65536));

    let mut なし = |_: &str| Err(エラー::新規("なし"));
    assert!(mf::読み込むと読み込み(本体, &mut なし).is_err());

    let mut 循環 = |_: &str| Ok("input common;".to_owned());
    assert!(mf::読み込むと読み込み(本体, &mut 循環).is_err());
}

#[test]
fn defとletを展開する() {
    let 字形群 = mf::読み込む(
        r#"def one = 1pt enddef;
let origin = (0,0);
beginchar("A", 2pt, 2pt, 0pt);
draw origin -- (one,one);
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), (65536, 65536));

    let 字形群 = mf::読み込む(
        r#"def one = 1pt enddef;
def one = 2pt enddef;
beginchar("A", 3pt, 3pt, 0pt);
draw (0,0) -- (one,0);
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!(終点.x, 2 * 65536);
}

#[test]
fn input先のマクロを共有する() {
    const COMMON: &str = r#"def one = 1pt enddef;
let origin = (0,0);"#;
    let 本体 = r#"input common;
beginchar("A", 2pt, 2pt, 0pt);
draw origin -- (one,one);
endchar;"#;
    let mut 読み込み = |名前: &str| -> Result<String, エラー> {
        if 名前 == "common" {
            Ok(COMMON.to_owned())
        } else {
            Err(エラー::新規(format!("見つかりません: {名前}")))
        }
    };
    let 字形群 = mf::読み込むと読み込み(本体, &mut 読み込み).unwrap();
    assert!(字形群.contains_key(&'A'));
}

#[test]
fn マクロの循環を拒む() {
    let 循環 = r#"def loop = loop enddef;
beginchar("A", 2pt, 2pt, 0pt); draw (loop,0) -- (1pt,0); endchar;"#;
    assert!(mf::読み込む(循環).is_err());
    let 引数付き = r#"def loop #1 = loop #1 enddef;
beginchar("A", 2pt, 2pt, 0pt); draw loop 1pt -- (1pt,0); endchar;"#;
    assert!(mf::読み込む(引数付き).is_err());
}

#[test]
fn パラメータ付きdefを展開する() {
    let 字形群 = mf::読み込む(
        r#"def connect #1,#2 = #1 -- #2 enddef;
def add #1#2 = #1 + #2 enddef;
beginchar("A", add 1pt 2pt, 3pt, 0pt);
draw connect (0,0),(1pt,1pt);
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), (65536, 65536));
}

#[test]
fn 引数不一致を拒む() {
    let 入力 = r#"def f #1,#2 = #1 -- #2 enddef; beginchar("A", 2pt, 2pt, 0pt); draw f (0,0) (1pt,1pt); endchar;"#;
    assert!(mf::読み込む(入力).is_err(), "{入力}");
}

#[test]
fn input先のパラメータ付きマクロを共有する() {
    const COMMON: &str = r#"def addone #1 = #1 + 1pt enddef;"#;
    let 本体 = r#"input common;
beginchar("A", addone 2pt, 3pt, 0pt);
draw (0,0) -- (1pt,0);
endchar;"#;
    let mut 読み込み = |名前: &str| -> Result<String, エラー> {
        if 名前 == "common" {
            Ok(COMMON.to_owned())
        } else {
            Err(エラー::新規(format!("見つかりません: {名前}")))
        }
    };
    let 字形群 = mf::読み込むと読み込み(本体, &mut 読み込み).unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
}

#[test]
fn 型付きexprパラメータを展開する() {
    let 字形群 = mf::読み込む(
        r#"def addone expr x = x + 1pt enddef;
def move expr p = p shifted (1pt,1pt) enddef;
beginchar("A", addone 2pt, 3pt, 0pt);
draw move (0,0) -- (1pt,0);
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!((始点.x, 始点.y), (65536, 65536));
    assert_eq!((終点.x, 終点.y), (2 * 65536, 65536));
}

#[test]
fn 型付きtextと複数exprを展開する() {
    let 字形群 = mf::読み込む(
        r#"def hide(text t) = t enddef;
def add expr x, expr y = x + y enddef;
beginchar("A", add 1pt, 2pt, 3pt, 0pt);
draw hide((0,0) -- (1pt,1pt));
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
    assert!(!字形群[&'A'].図形.is_empty());

    let 未対応 = r#"def f point p = p enddef;
beginchar("A", 2pt, 2pt, 0pt); endchar;"#;
    let 失敗 = mf::読み込む(未対応).unwrap_err();
    assert!(失敗.説明.contains("型付きdefパラメータ"), "{失敗}");
}

#[test]
fn if_elseで分岐する() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
if 1 < 2: draw (0,0) -- (1pt,0); else: draw (0,0) -- (2pt,0); fi;
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!(終点.x, 65536);

    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
x := 1pt; y := 2pt;
if numeric x and not unknown y: draw (0,0) -- (1pt,0); fi;
if 0: draw (0,0) -- (2pt,0); else: draw (0,0) -- (3pt,0); fi;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 2);
}

#[test]
fn for_uptoで繰り返す() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
for i = 1 upto 2: draw (0,0) -- (i * 1pt,0); endfor;
i := 5;
for i = 2 downto 1: draw (0,0) -- (i * 1pt,0); endfor;
if i = 5: draw (0,0) -- (3pt,0); fi;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 5);
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .filter_map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => Some(終点.x),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [65536, 131072, 131072, 65536, 3 * 65536]);
}

#[test]
fn マクロ内のifを実行する() {
    let 字形群 = mf::読み込む(
        r#"def choose = if 1 = 1: draw (0,0) -- (1pt,0); fi enddef;
beginchar("A", 2pt, 2pt, 0pt);
choose;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 1);
}

#[test]
fn elseifで分岐する() {
    for (条件, 期待) in [
        (
            "if 0: draw (0,0) -- (1pt,0); elseif 1: draw (0,0) -- (2pt,0); else: draw (0,0) -- (3pt,0); fi;",
            2,
        ),
        (
            "if 0: draw (0,0) -- (1pt,0); elseif 0: draw (0,0) -- (2pt,0); else: draw (0,0) -- (3pt,0); fi;",
            3,
        ),
        (
            "if 1: draw (0,0) -- (1pt,0); elseif 1: draw (0,0) -- (2pt,0); else: draw (0,0) -- (3pt,0); fi;",
            1,
        ),
    ] {
        let 入力 = format!("beginchar(\"A\", 4pt, 2pt, 0pt); {条件} endchar;");
        let 字形群 = mf::読み込む(&入力).unwrap();
        let mf::図形::線分 { 終点, .. } = &字形群[&'A'].図形[0] else {
            panic!("line expected");
        };
        assert_eq!(終点.x, 期待 * 65536, "{条件}");
    }

    let 不正 = r#"beginchar("A", 2pt, 2pt, 0pt);
if 0: draw (0,0) -- (1pt,0); else: draw (0,0) -- (2pt,0); elseif 1: draw (0,0) -- (3pt,0); fi;
endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn forの値リストを繰り返す() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 2pt, 0pt);
for i = 1, 2, 3: draw (0,0) -- (i * 1pt,0); endfor;
endchar;"#,
    )
    .unwrap();
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => 終点.x,
            _ => panic!("line expected"),
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [65536, 131072, 3 * 65536]);

    let 不正 = r#"beginchar("A", 2pt, 2pt, 0pt);
for i = 1, 2pt: draw (0,0) -- (1pt,0); endfor;
endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn forの点と経路の値リスト() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 4pt, 0pt);
for p = (0,0), (1pt,1pt): draw (0,0) -- p; endfor;
path a, b;
a := (0,0) -- (1pt,0);
b := (0,0) -- (0,1pt);
for q = a, b: draw q; endfor;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 4);

    let 不正 = r#"beginchar("A", 2pt, 2pt, 0pt);
for x = (0,0), 1pt: draw (0,0) -- (1pt,0); endfor;
endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn forsuffixesで接尾辞を繰り返す() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 3pt, 2pt, 0pt);
xa := 1pt; xb := 2pt;
forsuffixes $ = a, b:
  draw (0,0) -- (x$,0);
endfor;
endchar;"#,
    )
    .unwrap();
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => 終点.x,
            _ => panic!("line expected"),
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [65536, 131072]);

    let 字形群 = mf::読み込む(
        r#"beginchar("A", 3pt, 2pt, 0pt);
x1 := 1pt; x2 := 2pt;
forsuffixes $ = 1, 2:
  for i = 1 upto 1: draw (0,0) -- (x$,0); endfor;
endfor;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 2);

    let 不正 = r#"beginchar("A", 2pt, 2pt, 0pt);
forsuffixes $ = a:
  draw (0,0) -- (1pt,0);
endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn forsuffixesは接尾辞境界の識別子だけを置換する() {
    // `cycle`の末尾の`e`を`cycll`/`cyclr`に変えず、`path_.e`の`.e`は置換する。
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 3pt, 2pt, 0pt);
forsuffixes e = l, r:
  path_.e := (0,0) -- (1pt,0) -- (0,0) -- cycle;
endfor;
fill path_.l;
fill path_.r;
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 2);
}

#[test]
fn forsuffixesの空接尾辞() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 4pt, 2pt, 0pt);
x := 3pt; xa := 1pt; xb := 2pt;
forsuffixes $ = a, , b:
  draw (0,0) -- (x$,0);
endfor;
endchar;"#,
    )
    .unwrap();
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => 終点.x,
            _ => panic!("line expected"),
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [65536, 3 * 65536, 131072]);
}

#[test]
fn vardefの式とprimaryパラメータ() {
    let 字形群 = mf::読み込む(
        r#"vardef addone primary u = u + 1pt enddef;
vardef plus expr x, expr y = x + y enddef;
beginchar("A", addone 2pt, plus 1pt, 1pt, 0pt);
draw (0,0) -- (addone(1pt),0);
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
    let mf::図形::線分 { 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("line expected");
    };
    assert_eq!(終点.x, 2 * 65536);

    let 不正 = r#"vardef = 1pt enddef;
beginchar("A", 2pt, 2pt, 0pt); endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn primarydefとsecondarydefの演算子() {
    let 字形群 = mf::読み込む(
        r#"primarydef x plus y = x + y enddef;
primarydef x ** y = x * y enddef;
secondarydef x twice y = x - y enddef;
tertiarydef p softjoin q = p enddef;
beginchar("A", 1pt plus 2pt, 4pt, 0pt);
draw (0,0) -- (1pt * (2 * 1 plus 1),0);
draw (0,0) -- (1pt * (2 ** 3),0);
draw (0,0) -- (1pt - 1pt twice 2pt,0);
endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 3 * 65536);
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => 終点.x,
            _ => panic!("line expected"),
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [3 * 65536, 6 * 65536, -2 * 65536]);

    let 不正 = r#"primarydef x plus x = x enddef;
beginchar("A", 2pt, 2pt, 0pt); endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn 接尾辞パラメータをマクロ本体内で置換する() {
    let 字形群 = mf::読み込む(
        r#"x1 := 1pt; x2 := 2pt;
pa0 := 2pt; pb0 := 3pt;
vardef secant suffix $ = draw (0,0) -- (x$,0); enddef;
vardef atline suffix @ = draw (0,0) -- (p@0,0); enddef;
vardef shiftline(suffix $)(expr dx) = draw (0,0) -- (x$ + dx,0); enddef;
beginchar("A", 4pt, 2pt, 0pt);
secant 1; secant 2;
atline a; atline b;
shiftline(1)(1pt);
endchar;"#,
    )
    .unwrap();
    let 終点群 = 字形群[&'A']
        .図形
        .iter()
        .map(|図形| match 図形 {
            mf::図形::線分 { 終点, .. } => 終点.x,
            _ => panic!("line expected"),
        })
        .collect::<Vec<_>>();
    assert_eq!(終点群, [65536, 2 * 65536, 2 * 65536, 3 * 65536, 2 * 65536]);

    let 不正 = r#"beginchar("A", 2pt, 2pt, 0pt);
vardef secant suffix $ = draw (0,0) -- (x$,0); enddef;
secant (1+1);
endchar;"#;
    assert!(mf::読み込む(不正).is_err());
}

#[test]
fn 自動接尾辞とグループとforever() {
    let 字形群 = mf::読み込む(
        r#"x1 := 1pt; y1 := 2pt;
vardef z@# = (x@#, y@#) enddef;
base := 1pt;
begingroup base := 2pt; endgroup;
n := 0;
forever: n := n + 1; exitif n = 3; endfor;
beginchar("A", 6pt, 3pt, 0pt);
draw (0,0) -- z1;
draw (0,0) -- (base,0);
draw (0,0) -- (n * 1pt,0);
endchar;"#,
    )
    .unwrap();
    let 図形 = &字形群[&'A'].図形;
    let mf::図形::線分 { 終点, .. } = &図形[0] else {
        panic!("line expected");
    };
    assert_eq!((終点.x, 終点.y), (65536, 2 * 65536));
    let mf::図形::線分 { 終点, .. } = &図形[1] else {
        panic!("line expected");
    };
    // mf.web: saveしていないbaseはグループを抜けても残る。
    assert_eq!(終点.x, 2 * 65536);
    let mf::図形::線分 { 終点, .. } = &図形[2] else {
        panic!("line expected");
    };
    assert_eq!(終点.x, 3 * 65536);
}

#[test]
fn 接尾辞の先頭が英字なら自動接尾辞マクロにしない() {
    // mf.web の字句は英字と `_` を同じシンボリックトークンに続けるので、
    // `z_stem` は `z` と接尾辞 `_stem` ではなく一つの名前である。
    let 字形群 = mf::読み込む(
        r#"vardef z@# = 1 enddef;
numeric z_stem;
z_stem := 3pt;
beginchar("A", 6pt, 3pt, 0pt);
draw (0,0) -- (z_stem,0);
draw (0,0) -- (z1 * 1pt,0);
endchar;"#,
    )
    .unwrap();
    let 図形 = &字形群[&'A'].図形;
    let mf::図形::線分 { 終点, .. } = &図形[0] else {
        panic!("線分が必要です");
    };
    assert_eq!(終点.x, 3 * 65536);
    let mf::図形::線分 { 終点, .. } = &図形[1] else {
        panic!("線分が必要です");
    };
    assert_eq!(終点.x, 65536);
}

#[test]
fn 接続の右辺のマクロはtertiaryとして評価する() {
    // mf.web の接続の右辺は scan_tertiary なので、点を返すマクロの後に続く
    // `---` や `cycle` は外側の経路へ属する（`top z1r --- cycle`）。
    mf::読み込む(
        r#"beginchar("A", 6pt, 3pt, 0pt);
vardef f = (1pt,1pt) enddef;
path p; p := (0,0) .. f --- cycle;
draw p;
endchar;"#,
    )
    .unwrap();
}

#[test]
fn foreverの後のコロンが無ければ挿入してendforまでを本文にする() {
    // mf.web の begin_iteration は missing_err(":") の後 back_error で
    // 読み過ぎたトークンを戻し、endfor までをループ本文として続行する。
    // TRAP の INIMF 8行目は `... := if not cycle "":1.1 forever;fi;` で、
    // `forever` の直後が `;` である。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分(
        "n:=0; if true: n:=if true: 1 forever; fi n:=n+1; exitif n>1 endfor; fi draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 2 * 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("foreverの後に:")),
        "{警告群:?}"
    );
}

#[test]
fn exitifの脱出ではセミコロンを要求せず文末のセミコロンも省略できる() {
    // mf.web の exit_test は脱出するときセミコロンを要求しない。
    // セミコロンは文の区切りであり、`m:=2 draw ...` のように続けられる。
    let (始点, _) =
        操作後の線分("n:=0; forever: n:=n+1; exitif n=3 endfor; m:=2 draw (n+m,0)--(0,0);");
    assert_eq!(始点.x, 5 * 65536);
}

#[test]
fn ASCIIは文字列の先頭文字コードを返す() {
    // mf.web の str_to_num: 空文字列は -1、それ以外は先頭文字の ASCII コード。
    let (始点, 終点) = 操作後の線分(r#"a:=ASCII""; b:=ASCII"Az"; draw (a+1,0)--(b,0);"#);
    assert_eq!(始点.x, 0);
    assert_eq!(終点.x, 65 * 65536);
}

#[test]
fn charの直後の数字は数値の引数として読む() {
    // mf.web の字句は英字と数字を別のクラスにするので `char65` は
    // `char` と 65 になる。knutex の識別子は数字を含むため、同じ意味に読む。
    let (始点, 終点) = 操作後の線分(
        r#"string s; s:=char0&"A"; a:=ASCII s; b:=ASCII char65; draw (a,0)--(b,0);"#,
    );
    assert_eq!(始点.x, 0);
    assert_eq!(終点.x, 65 * 65536);
}

#[test]
fn 未定義の条件は偽として続行する() {
    // mf.web の get_boolean: 式の型が boolean でなければ
    // 「Undefined condition will be treated as `false'」で偽にする。
    // TRAP の23行目 `exitif p` は単一パスで p が未定義になる。
    mf::警告を捨てる();
    let (始点, _) = 操作後の線分("exitif p draw (2,0)--(0,0);");
    assert_eq!(始点.x, 2 * 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("Undefined condition")),
        "{警告群:?}"
    );
}

#[test]
fn ループの外のexitifは脱出せず診断する() {
    // mf.web の exit_test: loop_ptr が null なら「No loop is in progress」。
    mf::警告を捨てる();
    let (始点, _) = 操作後の線分("exitif true; draw (1,0)--(0,0);");
    assert_eq!(始点.x, 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("No loop is in progress")),
        "{警告群:?}"
    );
}

#[test]
fn ループの外のendforは無視する() {
    // mf.web の main_control: 実行中の for ループが無い endfor は診断だけ。
    mf::警告を捨てる();
    let (始点, _) = 操作後の線分("endfor draw (1,0)--(0,0);");
    assert_eq!(始点.x, 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("Extra `endfor'")),
        "{警告群:?}"
    );
}

#[test]
fn 型名は入れ子のprimaryを読む() {
    // mf.web の type_name は unary 演算で、`boolean pen pencircle` は
    // `boolean (pen pencircle)` として真になる。
    let (始点, _) = 操作後の線分(
        "if boolean pen pencircle: draw (1,0)--(0,0); else: draw (2,0)--(0,0); fi;",
    );
    assert_eq!(始点.x, 65536);
}

#[test]
fn scantokensは文字列の内容を入力として実行する() {
    // mf.web の scan_tokens: 文字列を一行の入力として実行する。
    let (始点, _) = 操作後の線分(r#"scantokens "draw (3,0)--(0,0);";"#);
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn plainとcmbaseとcmr10の定義を読み込める() {
    let 入力 = format!(
        "{}\n{}\n{}",
        include_str!("../upstream/knuth/lib/plain.mf"),
        include_str!("../upstream/cm/mf/cmbase.mf"),
        include_str!("../upstream/cm/mf/cmr10.mf"),
    );
    let mut 読み込み = |_: &str| Ok::<String, エラー>(String::new());
    mf::定義を読み込む(&入力, &mut 読み込み).unwrap();
}

#[test]
fn 変換の合成は左から順に適用する() {
    for (合成, 始点期待, 終点期待) in [
        ("T transformed U", (2, 4), (4, 4)),
        ("U transformed T", (1, 2), (3, 2)),
        (
            "T transformed (identity scaled 2) transformed identity",
            (2, 4),
            (4, 4),
        ),
    ] {
        let 入力 = format!(
            r#"
beginchar("A", 8pt, 8pt, 0pt);
transform T,U,V;
T := identity shifted (1pt,2pt);
U := identity scaled 2;
V := {合成};
path p; p := (0,0) -- (1pt,0);
p := p transformed V;
draw p;
endchar;
"#
        );
        let 字形群 = mf::読み込む(&入力).unwrap();
        let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
            panic!("線分が必要です");
        };
        assert_eq!((始点.x, 始点.y), (始点期待.0 * 65536, 始点期待.1 * 65536));
        assert_eq!((終点.x, 終点.y), (終点期待.0 * 65536, 終点期待.1 * 65536));
    }
}

#[test]
fn 変換の合成に数値は使えない() {
    assert!(
        mf::読み込む(
            r#"
beginchar("A", 2pt, 2pt, 0pt);
transform T; T := identity transformed 2;
endchar;
"#
        )
        .is_err()
    );
}

fn 操作後の線分(本体: &str) -> (mf::点, mf::点) {
    let 入力 = format!(r#"beginchar("A", 20pt, 20pt, 0pt); {本体} endchar;"#);
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    (始点, 終点)
}

#[test]
fn 逆変換で拡大回転傾斜平行移動を戻す() {
    let (始点, 終点) = 操作後の線分(
        r#"
transform T,U;
T := identity xscaled 2 yscaled 4 slanted 0.5 rotated 90 shifted (3pt,5pt);
U := inverse T;
path p; p := (1pt,2pt) -- (3pt,4pt);
p := p transformed T; p := p transformed U;
draw p;
"#,
    );
    assert_eq!((始点.x, 始点.y), (65536, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (3 * 65536, 4 * 65536));
}

#[test]
fn 特異な逆変換と異なる次元を拒む() {
    for 本体 in [
        "transform T; T := inverse (identity scaled 0);",
        "transform T; T := inverse 2;",
        "transform T; T := identity slanted 1pt;",
        "path p; p := (0,0)--(1pt,0); p := p xscaled 1pt;",
    ] {
        assert!(
            mf::読み込む(&format!(
                r#"beginchar("A", 2pt, 2pt, 0pt); {本体} endchar;"#
            ))
            .is_err()
        );
    }
}

#[test]
fn 軸変形を経路に直接適用する() {
    let (始点, 終点) = 操作後の線分(
        "path p; p := (1pt,2pt)--(3pt,4pt); p := p xscaled 2 yscaled 3 slanted 0.5; draw p;",
    );
    assert_eq!((始点.x, 始点.y), (5 * 65536, 6 * 65536));
    assert_eq!((終点.x, 終点.y), (12 * 65536, 12 * 65536));
}

#[test]
fn 開経路の点取得は補間して端点で止まる() {
    for (時刻, 期待) in [("-2", 0), ("0.5", 2), ("(0.5)", 2), ("1", 4), ("5", 4)] {
        let (始点, 終点) = 操作後の線分(&format!(
            "path p; p := (0,0)--(4pt,0); point a; a := point {時刻} of p; draw a--a;"
        ));
        assert_eq!((始点.x, 始点.y), (期待 * 65536, 0));
        assert_eq!(始点, 終点);
    }
}

#[test]
fn 閉路の点取得は負時刻も周回する() {
    for 時刻 in ["-0.5", "3.5", "7.5"] {
        let (始点, _) = 操作後の線分(&format!(
            "closedpath p; p := (0,0)--(4pt,0)--(4pt,4pt)--(0,4pt)--cycle; point a; a := point {時刻} of p; draw a--a;"
        ));
        assert_eq!((始点.x, 始点.y), (0, 2 * 65536));
    }
}

#[test]
fn 経路の長さは区間数で反転は始点を守る() {
    let (始点, 終点) = 操作後の線分("path p; p := (0,0)--(4pt,0); p := reverse p; draw p;");
    assert_eq!((始点.x, 終点.x), (4 * 65536, 0));
    let (始点, 終点) = 操作後の線分(
        "closedpath p; p := (0,0)--(4pt,0)--(0,4pt)--cycle; p := reverse p; draw p;",
    );
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), (0, 4 * 65536));
    let (始点, _) = 操作後の線分(
        "path p; p := (0,0)--(4pt,0)--(4pt,4pt); n := length p; point a; a := (n,0); draw a--a;",
    );
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn 明示制御点の曲線上の点を求める() {
    let (始点, _) = 操作後の線分(
        "path p; p := (0,0)..controls (0,4pt) and (4pt,4pt)..(4pt,0); point a; a := point 0.5 of p; draw a--a;",
    );
    assert_eq!((始点.x, 始点.y), (2 * 65536, 3 * 65536));
    let (始点, _) = 操作後の線分(
        "path p; p := (0,0)..controls (0,4pt) and (4pt,4pt)..(4pt,0); p := p shifted (1pt,2pt) scaled 2; p := reverse p; point a; a := point 0.5 of p; draw a--a;",
    );
    assert_eq!((始点.x, 始点.y), (6 * 65536, 10 * 65536));
}

#[test]
fn subpathは直線の部分区間と逆方向と端点を扱う() {
    for (範囲, a, b) in [
        ("(0.5,1.5)", (2, 0), (4, 2)),
        ("(1.5,0.5)", (4, 2), (2, 0)),
        ("(-1,9)", (0, 0), (4, 4)),
        ("(1,1)", (4, 0), (4, 0)),
    ] {
        let 入力 = format!(
            r#"beginchar("A", 8pt, 8pt, 0pt); path p,q; p := (0,0)--(4pt,0)--(4pt,4pt); q := subpath {範囲} of p; draw q; endchar;"#
        );
        let 字形群 = mf::読み込む(&入力).unwrap();
        let 図形 = &字形群[&'A'].図形;
        let mf::図形::線分 { 始点, .. } = 図形[0] else {
            panic!()
        };
        let mf::図形::線分 { 終点, .. } = 図形[図形.len() - 1] else {
            panic!()
        };
        assert_eq!((始点.x, 始点.y), (a.0 * 65536, a.1 * 65536));
        assert_eq!((終点.x, 終点.y), (b.0 * 65536, b.1 * 65536));
    }
}

#[test]
fn subpathは閉路の継ぎ目を越え曲線の形を保つ() {
    let (始点, _) = 操作後の線分(
        "path p,q; p := (0,0)..controls (0,4pt) and (4pt,4pt)..(4pt,0); q := subpath (0.25,0.75) of p; point a; a := point 0.5 of q; draw a--a;",
    );
    assert!((始点.x - 2 * 65536).abs() <= 2 && (始点.y - 3 * 65536).abs() <= 2);
    let (始点, 終点) = 操作後の線分(
        "closedpath p; path q; p := (0,0)--(4pt,0)--(4pt,4pt)--(0,4pt)--cycle; q := subpath (-0.5,0.5) of p; draw q;",
    );
    assert_eq!((始点.x, 始点.y), (0, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (0, 0));
}

#[test]
fn 空経路や不正な経路操作を診断する() {
    for 本体 in [
        "path p; point a; a := point 0 of p;",
        "path p,q; q := subpath (0,1) of p;",
        "path p,q; p := (0,0)--(1pt,0); q := subpath (0pt,1) of p;",
        "path p; p := (0,0)--controls (0,0)..(1pt,0);",
        "path p; p := (0,0)--(1pt,0); point a; a := point 1pt of p;",
        "closedpath p; path q; p := (0,0)--(1pt,0)--cycle; q := subpath (0,100002) of p;",
    ] {
        assert!(
            mf::読み込む(&format!(
                r#"beginchar("A", 2pt, 2pt, 0pt); {本体} endchar;"#
            ))
            .is_err(),
            "{本体}"
        );
    }
}

#[test]
fn 閉曲線の反転は制御点と描画領域を保つ() {
    let 本体 = r#"beginchar("A", 6pt, 6pt, 0pt);
closedpath p;
p := (0,0)..controls (0,4pt) and (4pt,4pt)..(4pt,0)--cycle;
REVERSE
fill p;
endchar;"#;
    let 順 = mf::読み込む(&本体.replace("REVERSE", "")).unwrap();
    let 逆 = mf::読み込む(&本体.replace("REVERSE", "p := reverse p;")).unwrap();
    let a = mf::点描する(&順[&'A'], 150).unwrap();
    let b = mf::点描する(&逆[&'A'], 150).unwrap();
    assert_eq!((a.幅, a.高さ), (b.幅, b.高さ));
    assert_eq!(
        a.画素.iter().zip(&b.画素).filter(|(a, b)| a != b).count(),
        0
    );
}

#[test]
fn 単一制御点と経路変換も曲線へ反映する() {
    let (始点, _) = 操作後の線分(
        "path p; p := (0,0)..controls (4pt,4pt)..(8pt,0); p := p rotated 90; point a; a := point 0.5 of p; draw a--a;",
    );
    assert_eq!((始点.x, 始点.y), (-3 * 65536, 4 * 65536));
}

#[test]
fn 線形方程式の依存関係を後続の式で解く() {
    let (a, b) = 操作後の線分("numeric x,y; 2x+y=10; x-y=2; draw (x,y)--(x+1,y+1);");
    assert_eq!((a.x, a.y), (4 * 65536, 2 * 65536));
    assert_eq!((b.x, b.y), (5 * 65536, 3 * 65536));
}

#[test]
fn 解ける変数だけ確定し不足する関係を保持する() {
    let (a, _) =
        操作後の線分("numeric x,y,z; x+y=6; z=3; if unknown x: y=2; fi; draw (x,y)--(z,z);");
    assert_eq!((a.x, a.y), (4 * 65536, 2 * 65536));
}

#[test]
fn 方程式の未知数を数値式から読み未定義と区別する() {
    // 方程式系で確定した未知数は数値式から読める。
    let (a, _) = 操作後の線分("numeric x; x+1=3; n:=x; draw (n,0)--(n,0);");
    assert_eq!(a.x, 2 * 65536);
    // 未確定の未知数を含む代入は依存値として方程式へ登録し、後から確定する。
    let (a, _) = 操作後の線分("numeric x,y; x+y=3; n:=x+1; y=1; draw (n,0)--(n,0);");
    assert_eq!(a.x, 3 * 65536);
    // 未定義の名前は従来どおり未定義として診断する。
    let 未定義 = mf::読み込む(
        r#"beginchar("A", 8pt, 8pt, 0pt); n:=q; draw (n,0)--(n,0); endchar;"#,
    )
    .unwrap_err();
    assert!(未定義.説明.contains("未定義"), "{未定義}");
    // 方程式系にあるが未確定の名前は「未知」として診断する。
    let 未知 = mf::読み込む(
        r#"beginchar("A", 8pt, 8pt, 0pt); numeric x,y; x+y=3; n:=x; draw (n,0)--(n,0); endchar;"#,
    )
    .unwrap_err();
    assert!(未知.説明.contains("未知の値"), "{未知}");
}

#[test]
fn 方程式の右辺でもifの枝を選ぶ() {
    let (a, b) = 操作後の線分(
        "numeric x,y; x=1; y=if true: 2 else: 1/0 fi; draw (x,y)--(x,y);",
    );
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
    let (a, _) = 操作後の線分(
        "numeric x,y; x=1; y=if false: 1/0 else: 3 fi; draw (x,y)--(x,y);",
    );
    assert_eq!((a.x, a.y), (65536, 3 * 65536));
}

#[test]
fn 線形方程式の有理数を最後にscaledへ丸める() {
    let (a, _) = 操作後の線分("numeric x,y; 3x=1; y=x/2; draw (x,y)--(x,y);");
    assert_eq!(a.x, 21845);
    assert_eq!(a.y, 10923);
}

#[test]
fn 連鎖等式と冗長な方程式を扱う() {
    let (a, _) = 操作後の線分("numeric x,y,z; x=y=z; z=2; x+y=4; draw (x,y)--(z,z);");
    assert_eq!((a.x, a.y), (2 * 65536, 2 * 65536));
}

#[test]
fn 方程式の矛盾と非線形と未解決値を診断する() {
    for 本体 in [
        "numeric x; x=1; x=2;",
        "numeric x,y; x+y=1; x+y=2;",
        "numeric x,y; x*y=1;",
        "numeric x,y; x/y=1;",
        "numeric x; x/0=1;",
        "numeric x; x=1pt;",
        "numeric x,y; x+y=1; draw (x,y)--(0,0);",
    ] {
        assert!(
            mf::読み込む(&format!(
                r#"beginchar("A", 8pt, 8pt, 0pt); {本体} endchar;"#
            ))
            .is_err(),
            "{本体}"
        );
    }
}

#[test]
fn グループ内の代入はsaveしなければ残る() {
    // mf.web: endgroup は save した名前だけを戻す。
    let (a, _) = 操作後の線分(
        "numeric x,y; x+y=6; begingroup y=2; draw (x,y)--(x,y); endgroup; draw (x,y)--(x,y);",
    );
    assert_eq!((a.x, a.y), (4 * 65536, 2 * 65536));
    // グループを抜けても y=2 のままなので、y=1 は矛盾になる。
    assert!(
        mf::読み込む(
            r#"beginchar("A", 8pt, 8pt, 0pt);
numeric x,y; x+y=6; begingroup y=2; endgroup; y=1;
draw (x,y)--(x,y); endchar;"#
        )
        .is_err()
    );
    // save すれば元へ戻る。
    let 入力 = r#"beginchar("A", 8pt, 8pt, 0pt);
numeric x,y; x+y=6; begingroup save y; y=2; endgroup; y=1;
draw (x,y)--(x,y); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!()
    };
    assert_eq!((始点.x, 始点.y), (5 * 65536, 65536));
}

#[test]
fn 解決済み変数を再宣言して別の式を解く() {
    let (a, _) = 操作後の線分("numeric x; x=1; numeric x; 2x=6; draw (x,0)--(x,0);");
    assert_eq!(a.x, 3 * 65536);
}

#[test]
fn vardefの局所計算から数値を返す() {
    // mf.web の endgroup は save した名前だけを戻すので、宣言した a は呼出し元に残る。
    let (a, _) = 操作後の線分(
        "a:=9; vardef f(expr v)= numeric a; a:=v+1; a enddef; n:=f(3); draw (n,a)--(n,a);",
    );
    assert_eq!((a.x, a.y), (4 * 65536, 4 * 65536));
}

#[test]
fn 入れ子のvardefとグループ式を式の途中で評価する() {
    let (a, _) = 操作後の線分(
        "vardef twice primary v = v*2 enddef; vardef f(expr v)= numeric t; t:=twice v; t+1 enddef; n:=1+f(2)*2; m:=begingroup numeric z; z:=2; z+3 endgroup; draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (11 * 65536, 5 * 65536));
}

#[test]
fn vardefから点と経路と変換を返す() {
    // 宣言はグループを抜けても残るため、各 vardef の局所名を分ける。
    let (a, b) = 操作後の線分(
        "vardef origin= pair oq; oq:=(1pt,2pt); oq enddef; vardef linepath=path lq; lq:=(0,0)--(2pt,0); lq enddef; vardef enlarge=transform eT; eT:=identity scaled 2; eT enddef; point p; path q; transform U; p:=origin; q:=linepath; U:=enlarge; q:=q transformed U shifted p; draw q;",
    );
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
    assert_eq!((b.x, b.y), (5 * 65536, 2 * 65536));
}

#[test]
fn vardef内の線形方程式の解を返す() {
    let (a, _) = 操作後の線分(
        "vardef solve(expr v)=numeric x,y; x+y=v; x-y=2; x enddef; n:=solve(10); draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 6 * 65536);
}

#[test]
fn 有理数の解に同じ等式を重ねても矛盾しない() {
    let (a, _) = 操作後の線分("numeric x,y; 3x=1; 3x=1; y+x=1; draw (x,y)--(x,y);");
    assert_eq!((a.x, a.y), (21845, 43691));
}

#[test]
fn vardefの条件分岐から局所計算の値を返す() {
    for (v, 期待) in [(3, 4), (-3, 5), (0, 7)] {
        let (a, _) = 操作後の線分(&format!(
            "vardef f(expr v)=numeric t; if v>0: t:=v+1; t elseif v<0: t:=-v+2; t else: 7 fi enddef; n:=f({v}); draw (n,0)--(n,0);"
        ));
        assert_eq!(a.x, 期待 * 65536);
    }
}

#[test]
fn 式の条件分岐は選択した枝だけ評価する() {
    let (a, _) = 操作後の線分(
        "n:=if false: 1/0 elseif true: 3 else: undefined fi; m:=1+if true: 2 else: 1/0 fi; draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (3 * 65536, 3 * 65536));
}

#[test]
fn 真偽演算の短絡でも右辺のトークンを消費する() {
    let (a, _) = 操作後の線分(
        "if false and true: n:=0; else: n:=1; fi; if true or false: m:=2; else: m:=0; fi; draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
}

#[test]
fn 再帰的なvardefは入れ子上限で診断する() {
    let 失敗 = mf::読み込む(
        r#"vardef recurse= recurse enddef; beginchar("A",2pt,2pt,0pt); n:=recurse; endchar;"#,
    )
    .unwrap_err();
    assert!(失敗.説明.contains("上限"), "{失敗}");
}

#[test]
fn expr引数は呼出し側の数値と優先順位を保つ() {
    // v は呼出し側の a+1=4 として評価される。本体の numeric a は呼出し後に残り 1。
    let (a, _) = 操作後の線分(
        "a:=3; vardef square(expr v)=numeric a; a:=1; v*v enddef; n:=square(a+1); draw (n,a)--(n,a);",
    );
    assert_eq!((a.x, a.y), (16 * 65536, 65536));
}

#[test]
fn 同じ型指定に続けて複数の引数名を定義する() {
    let (a, _) =
        操作後の線分("vardef plus(expr a,b)=a+b enddef; n:=plus(2,3); draw (n,0)--(n,0);");
    assert_eq!(a.x, 5 * 65536);
}

#[test]
fn 多変数の連立方程式を順序を変えて解く() {
    let mut 本体 = format!(
        "numeric {};",
        (0..16)
            .map(|i| format!("x{i}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    for i in (0..16).rev() {
        let j = (i + 1) % 16;
        本体.push_str(&format!("3x{i}+x{j}={};", 3 * (i + 1) + j + 1));
    }
    本体.push_str("draw (x0,x15)--(x7,x8);");
    let (a, b) = 操作後の線分(&本体);
    assert_eq!((a.x, a.y), (65536, 16 * 65536));
    assert_eq!((b.x, b.y), (8 * 65536, 9 * 65536));
}

#[test]
fn vardef内の定義はsaveしない限り外へ残る() {
    // mf.web では vardef 本体も begingroup だが、save していない名前は endgroup で戻らない。
    let (a, _) = 操作後の線分(
        "def localvalue=3 enddef; vardef f=def localvalue=9 enddef; 1 enddef; n:=f; draw (localvalue,n)--(localvalue,n);",
    );
    assert_eq!((a.x, a.y), (9 * 65536, 65536));
}

#[test]
fn グループ式の点コンストラクタを戻り値にできる() {
    let (a, _) = 操作後の線分("vardef f=point(1pt,2pt) enddef; point p; p:=f; draw p--p;");
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
}

#[test]
fn マクロ途中のinputは呼出し側の残りと混線しない() {
    let 入力 = r#"def f = input common; draw (0,0)--(a,0); enddef;
beginchar("A",4pt,4pt,0pt); f; endchar;"#;
    let 字形群 = mf::読み込むと読み込み(入力, &mut |_| Ok("a:=2pt;".into())).unwrap();
    let mf::図形::線分 { 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!()
    };
    assert_eq!(終点.x, 2 * 65536);
    let 失敗 =
        mf::読み込むと読み込み("input common;", &mut |_| Ok("n:=undefined;".into())).unwrap_err();
    assert!(失敗.説明.contains("common:"), "{失敗}");
}

#[test]
fn 八進数と十六進数を読み不正な値を拒む() {
    let (a, _) = 操作後の線分(r#"x:=oct"10"; y:=hex"a"; draw (x,y)--(x,y);"#);
    assert_eq!((a.x, a.y), (8 * 65536, 10 * 65536));
    for 式 in [
        r#"oct"8""#,
        r#"hex"g""#,
        r#"oct"-1""#,
        r#"hex"""#,
        r#"hex"ffffffffffffffffffff""#,
    ] {
        assert!(
            mf::読み込む(&format!(r#"beginchar("A",2pt,2pt,0pt); n:={式}; endchar;"#)).is_err()
        );
    }
}

#[test]
fn expr引数は点と経路と変換も呼出し側で確定する() {
    let (a, b) = 操作後の線分(
        "point a; path p; transform T; a:=(1pt,2pt); p:=(0,0)--(2pt,0); T:=identity scaled 2; vardef apply(expr origin,shape,matrix)=pair a; path p; transform T; a:=(9pt,9pt); p:=(0,0)--(9pt,0); T:=identity scaled 9; shape transformed matrix shifted origin enddef; path result; result:=apply(a,p,T); draw result;",
    );
    assert_eq!((a.x, a.y), (65536, 2 * 65536));
    assert_eq!((b.x, b.y), (5 * 65536, 2 * 65536));
}

#[test]
fn 使用しないexpr引数も評価時の異常を診断する() {
    let 失敗 = mf::読み込む(
        r#"vardef ignore(expr v)=1 enddef; beginchar("A",2pt,2pt,0pt); n:=ignore(1/0); endchar;"#,
    )
    .unwrap_err();
    assert!(失敗.説明.contains("0除算"), "{失敗}");
}

#[test]
fn 方程式の資源上限と有理数の桁あふれを診断する() {
    let 名前群 = (0..129).map(|i| format!("x{i}")).collect::<Vec<_>>();
    let 入力 = format!("numeric {}; {}=1;", 名前群.join(","), 名前群.join("+"));
    let mut 読み込み = |_: &str| Ok(String::new());
    let 失敗 = mf::定義を読み込む(&入力, &mut 読み込み).unwrap_err();
    assert!(失敗.説明.contains("上限"), "{失敗}");
    let 入力 = "numeric x; 140737488355327*140737488355327*140737488355327*140737488355327*x=1;";
    let 失敗 = mf::定義を読み込む(入力, &mut 読み込み).unwrap_err();
    assert!(失敗.説明.contains("128ビット"), "{失敗}");
}

#[test]
fn letは一つの意味をコピーし条件の終わりを読み過ぎない() {
    let (a, _) = 操作後の線分(
        "def value=2 enddef; if true: let copied=value fi; def value=9 enddef; draw (copied,value)--(copied,value);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 9 * 65536));
}

#[test]
fn letの左辺は任意の記号トークンを受け取る() {
    // mf.web の get_symbol は数値・文字列以外の記号トークンを名前として
    // 受け取る（TRAP の INIMF 5行目 `let=,` は `=` を左辺にする）。
    mf::inimfとして読み込む("let = = ,;").unwrap();
}

#[test]
fn letの等号が無ければ挿入して右辺を読む() {
    // mf.web の do_let は missing_err("=") の後 back_error で読み過ぎた
    // トークンを入力へ戻し、それを右辺の記号として読む（TRAP の
    // INIMF 5行目 `let=,` は `,` を右辺にする）。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分("def b=2 enddef; let a b; draw (a,0)--(a,0);");
    assert_eq!(a.x, 2 * 65536);
    let 警告群 = mf::警告を取る();
    assert_eq!(警告群.len(), 1, "{警告群:?}");
    assert!(
        警告群[0].説明.contains("letには=が必要です"),
        "{警告群:?}"
    );
    // 記号の右辺でも同じ回復を通る。
    mf::警告を捨てる();
    mf::inimfとして読み込む("let = ,;").unwrap();
    assert!(mf::警告を取る().iter().any(|警告| 警告
        .説明
        .contains("letには=が必要です")));
}

#[test]
fn delimitersは数値にINACCESSIBLEを挿入して続行する() {
    // mf.web の def_delims は get_clear_symbol で二つの記号を読む。
    // 数値なら get_symbol が INACCESSIBLE を挿入して続行し、
    // 文の後に残ったトークンは do_statement がセミコロンまで読み飛ばす
    // （TRAP 21行目 `delimiters ^~7! fi`）。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分("delimiters ^~7!; draw (1,0)--(1,0);");
    assert_eq!(a.x, 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("Missing symbolic token")),
        "{警告群:?}"
    );
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("Extra tokens will be flushed")),
        "{警告群:?}"
    );
}

#[test]
fn delimitersの文末の読み飛ばしはendgroupで止まる() {
    // mf.web の flush はセミコロン・end_group・stop で止まり、
    // end_group 自体はその後の文として処理される。
    let (a, _) = 操作後の線分("begingroup delimiters ^~7! endgroup draw (2,0)--(2,0);");
    assert_eq!(a.x, 2 * 65536);
}

#[test]
fn 区切りの一次式はカンマを点の対にして右区切りを確かめる() {
    // mf.web の scan_primary の left_delimiter: `^~7,8` は (7,8) の対になる。
    // 右区切りが続かなければ check_delimiter が診断して回復する
    // （TRAP 23行目 `^~7,endgroup`）。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分(
        "delimiters ^~7!; numeric n,m; n := xpart ^~7,8; m := ypart ^~7,8; draw (n,m)--(0,0);",
    );
    assert_eq!((a.x, a.y), (7 * 65536, 8 * 65536));
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("Missing ` INACCESSIBLE'")),
        "{警告群:?}"
    );
}

#[test]
fn 区切りの後の式はトークンを残して零を挿入する() {
    // mf.web の bad_exp: `endgroup` は primary を始めないので 0 を挿入し、
    // 読み過ぎたトークンは入力へ戻す。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分(
        "delimiters ^~7!; numeric n,m; begingroup n:=xpart ^~7,endgroup; m:=2; endgroup draw (n,m)--(0,0);",
    );
    assert_eq!((a.x, a.y), (7 * 65536, 2 * 65536));
    assert!(
        mf::警告を取る()
            .iter()
            .any(|警告| 警告.説明.contains("0を挿入して続行します")),
    );
}

#[test]
fn 区切り付きtext引数は呼出し側の区切りで読む() {
    // mf.web の macro_call は定義時の括弧ではなく、呼出し側の左区切り
    // （この場合は begintext/endtext）を引数の終端にする。
    mf::警告を捨てる();
    let (a, b) = 操作後の線分(
        "delimiters (); delimiters begintext endtext; vardef foo(text t)=t enddef; foo begintext draw (3,0)--(4,0); endtext;",
    );
    assert_eq!((a.x, b.x), (3 * 65536, 4 * 65536));
}

#[test]
fn ifの枝の中のforはfiの後のendforまで続く() {
    // mf.web の条件は入力の流れの中で処理されるので、枝の中で開いた for は
    // fi の後ろにある endfor と対になる（TRAP 17行目）。
    let (a, _) =
        操作後の線分("if 1>0: n:=7; for k=1 step 1 until 2: fi endfor draw (n,0)--(n,0);");
    assert_eq!(a.x, 7 * 65536);
}

#[test]
fn 宣言名はtag接尾辞を連結する() {
    // mf.web の scan_declared_variable は tag トークンを名前へ連結する
    // （TRAP 18行目の `path p~;`）。
    let (a, b) = 操作後の線分("numeric p~; p~=2; draw (p~,0)--(p~,0);");
    assert_eq!((a.x, b.x), (2 * 65536, 2 * 65536));
}

#[test]
fn delimitersの後の括弧式は右括弧の不足を回復する() {
    // mf.web の check_delimiter: `(-.5;` は `)' を挿入して -.5 を返す。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分("delimiters (); n:=(-.5; draw (n,0)--(n,0);");
    assert_eq!(a.x, -32768);
    assert!(
        mf::警告を取る()
            .iter()
            .any(|警告| 警告.説明.contains("Missing `)'")),
    );
}

#[test]
fn 捨てた試行の警告は残さない() {
    // mf.web は `(1,2)--(3,4)` を secondary の経路演算として一度で読み、
    // check_delimiter の警告を出さない。knutex は数値式として読めない前置きを
    // 試してから値として読み直すので、捨てた試行の警告を残してはいけない。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分(
        "delimiters (); n = length ((1,2)--(3,4)); draw (0,0)--(1,0);",
    );
    assert_eq!(a.x, 0);
    let 警告群 = mf::警告を取る();
    assert!(
        !警告群
            .iter()
            .any(|警告| 警告.説明.contains("Missing `)'")),
        "{警告群:?}"
    );
}

#[test]
fn 記号トークンの意味もletで変わり宣言名になる() {
    // mf.web の eqtb では `=` も `,` も同じシンボル表の項目で、`let=,` の後は
    // `=` が区切りとして読まれる。TRAP の INIMF 5行目 `newinternal $=,` は
    // `$` と `,` を内部量にする（`=` はカンマの意味）。
    let (a, _) = 操作後の線分("let = ,; newinternal $=,; draw ($,0)--($,0);");
    assert_eq!((a.x, a.y), (0, 0));
}

#[test]
fn 内部量への未知の代入は診断して無視する() {
    // mf.web の do_assignment: 内部量は既知の値しか受け取れない。
    // 右辺の x は find_variable が未知数として作るが、代入は捨てる
    // （TRAP の INIMF 12行目 `$:=x`）。
    mf::警告を捨てる();
    let (a, _) = 操作後の線分("newinternal $; $:=7; $:=x; draw ($,0)--($,0);");
    assert_eq!(a.x, 7 * 65536);
    let 警告群 = mf::警告を取る();
    assert!(
        警告群
            .iter()
            .any(|警告| 警告.説明.contains("既知の値しか受け取れません")),
        "{警告群:?}"
    );
}

#[test]
fn inimfのdumpはbase保存の判断待ちで止まる() {
    // TRAP の INIMF 22行目: 2行目の `if not known inimf` が真なので21行目の
    // `elseif` は飛ばされ、20行目の `let next=dump` のまま `next\;` が
    // dump を実行する。mf.web の INIMF はここで base を書き出して終わるため、
    // 保存形式を決める D-08 の判断待ちとして止まる。
    let 失敗 = mf::inimfとして読み込む(
        "if not known inimf: let next=dump; elseif known \"\": let next=1; fi; next;",
    )
    .unwrap_err();
    assert!(失敗.説明.contains("D-08"), "{失敗}");
    // inimf が既知なら elseif の枝が実行され、next は dump にならない。
    let (a, _) = 操作後の線分(
        "inimf:=0; if not known inimf: let next=dump; elseif known \"\": let next=1; fi; draw (next,0)--(next,0);",
    );
    assert_eq!(a.x, 65536);
}

#[test]
fn 経路以外へのcycleは偽を返す() {
    // mf.web の cycle_op は経路以外の型で bad_unary にせず false を返す。
    let (a, _) = 操作後の線分("if not cycle \"\": draw (1pt,0)--(1pt,0); fi;");
    assert_eq!(a.x, 65536);
}

#[test]
fn 展開中のletとsaveでマクロ名を局所変数にできる() {
    let (a, _) = 操作後の線分(
        "def small=1 enddef; def setup=let alias=small enddef; setup; begingroup save small; small:=4; endgroup; draw (small,alias)--(small,alias);",
    );
    assert_eq!((a.x, a.y), (65536, 65536));
}

#[test]
fn sharp接尾辞の置換と三つ以上の連鎖代入() {
    let (a, _) = 操作後の線分(
        "a#:=2pt; b#:=3pt; forsuffixes $=a,b: $:=$.#; endfor; x=y=z=4; draw (a,b)--(x,z);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 3 * 65536));
}

#[test]
fn ループに入れたforeverと内側の脱出を区別する() {
    let (a, _) = 操作後の線分(
        "n:=0; for i=1 upto 2: forever: n:=n+1; exitif true; endfor; endfor; forsuffixes $=a,b: forever: n:=n+1; exitif true; endfor; endfor; draw (n,0)--(n,0);",
    );
    assert_eq!(a.x, 4 * 65536);
}

#[test]
fn 空マクロを挟んだ演算子と入力終端を扱う() {
    let (a, _) =
        操作後の線分("def empty= enddef; n:=1 empty +2 empty *3; draw (n,0)--(n,0); empty");
    assert_eq!(a.x, 7 * 65536);
}

#[test]
fn 一つの括弧で複数のパラメータ群を呼び出す() {
    let (a, _) = 操作後の線分(
        "vardef plus(expr a)(text rest)=numeric n; n:=a; for x=rest: n:=n+x; endfor; n enddef; y:=plus(1,2,3); draw (y,0)--(y,0);",
    );
    assert_eq!(a.x, 6 * 65536);
}

#[test]
fn 値をマクロ引数に渡して型検査する() {
    let (a, _) = 操作後の線分(
        "vardef f(expr v)=if numeric v: 2 elseif pair v: 3 else: 4 fi enddef; n:=f(1); m:=f((0,0)); draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 3 * 65536));
}

#[test]
fn モードの解像度に応じて座標を換算し物理寸法を保つ() {
    for dpi in [72, 150, 300, 600] {
        let 入力 = format!(
            r#"mode_def preview=pixels_per_inch:={dpi}; blacker:=0; enddef;
mode:=preview; mag:=1; mode_setup;
beginchar("A",6pt#,7pt#,0pt#);
pickup pencircle scaled 0.5pt;
draw (0,0)--(w,h);
endchar;"#
        );
        let 字形群 = mf::読み込む(&入力).unwrap();
        let 字形 = &字形群[&'A'];
        assert_eq!((字形.幅, 字形.高さ), (6 * 65536, 7 * 65536));
        let mf::図形::線分 { 終点, 太さ, .. } = 字形.図形[0] else {
            panic!()
        };
        assert!((終点.x - 6 * 65536).abs() <= 1 && (終点.y - 7 * 65536).abs() <= 1);
        assert!((太さ - 32768).abs() <= 1);
    }
}

#[test]
fn モード内のsharp寸法と画素寸法を分ける() {
    let 入力 = r#"mode_def preview=pixels_per_inch:=144.54; enddef; mode:=preview; mag:=1; mode_setup; u#:=3pt#; u:=u#*hppp; beginchar("A",6pt#,7pt#,0pt#); pickup pencircle scaled .4pt; draw (u,0)--(u,0); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!()
    };
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn 不正なモードと字形途中の切替を拒む() {
    for 入力 in [
        "mode_def p=pixels_per_inch:=0; enddef; mode:=p; mode_setup;",
        "mode_def p=pixels_per_inch:=10000; enddef; mode:=p; mode_setup;",
        "mode_def p=pixels_per_inch:=300; enddef; mode:=p; mag:=0; mode_setup;",
        "mode_def p=pixels_per_inch:=300; enddef; mode:=p; aspect_ratio:=2; mode_setup;",
        "mode:=999; mode_setup;",
        "mode_def p=pixels_per_inch:=300; enddef; mode:=p; beginchar(\"A\",2pt,2pt,0pt); mode_setup; endchar;",
    ] {
        assert!(
            mf::定義を読み込む(入力, &mut |_| Ok(String::new())).is_err(),
            "{入力}"
        );
    }
}

#[test]
fn quoteしたdefを定義の入れ子に数えない() {
    let 入力 = r#"def factory=quote def enddef;
mode_def proof=pixels_per_inch:=72.27; enddef;
mode_setup;
beginchar("A",2pt#,2pt#,0pt#); pickup pencircle scaled .4pt; draw (0,0)--(w,h); endchar;"#;
    assert!(mf::読み込む(入力).is_ok());
}

#[test]
fn sharp寸法と補間式とプライム付き変数を扱う() {
    let (a, _) = 操作後の線分(
        "stem':=2pt; cap_stem':=6pt; n:=.25[stem',cap_stem']; m:=(-.5)[stem',cap_stem']; draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (3 * 65536, 0));
}

#[test]
fn 解像度と倍率を繰り返し設定しても二重に掛けない() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef;
mode:=p; mag:=2; mode_setup; mode_setup;
beginchar("A",2pt#,2pt#,0pt#); pickup pencircle scaled .4pt;
draw (hppp,0)--(hppp,0); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!()
    };
    assert_eq!(始点.x, 65536);
}

#[test]
fn モードの設定値は局所グループから復元する() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef;
mode_def q=pixels_per_inch:=144.54; enddef;
mode:=p; mode_setup;
begingroup mode:=q; mode_setup; endgroup;
beginchar("A",4pt#,2pt#,0pt#); pickup pencircle scaled .4pt;
if hppp=1: draw (2,0)--(2,0); else: draw (3,0)--(3,0); fi endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!()
    };
    // mf.web: saveしていないmode/hpppはグループを抜けても残る。
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn primary引数とforの値リストに数値関数を使える() {
    let (a, _) = 操作後の線分(
        "vardef f primary x=x+1 enddef; n:=f sqrt 9; m:=0; for v=sqrt 4,sqrt 9: m:=m+v; endfor; draw (n,m)--(n,m);",
    );
    assert_eq!((a.x, a.y), (4 * 65536, 5 * 65536));
}

#[test]
fn 入力末尾の空マクロは正常に終了する() {
    mf::定義を読み込む("def nothing= enddef; nothing", &mut |_| Ok(String::new())).unwrap();
}

#[test]
fn mode_setupの再帰とゼロへ丸まる換算率を診断する() {
    for 入力 in [
        "mode_def p=mode_setup; enddef; mode:=p; mode_setup;",
        "mode_def p=pixels_per_inch:=0.00002; enddef; mode:=p; mode_setup;",
    ] {
        assert!(mf::定義を読み込む(入力, &mut |_| Ok(String::new())).is_err());
    }
}

#[test]
fn 記号接尾辞の名前とドット付き参照が一致する() {
    let (a, _) = 操作後の線分(
        "hair#:=2pt; forsuffixes $=hair: fudged$.#:=3pt; fudged$:=$.#; endfor; draw (fudged.hair,fudged.hair#)--(0,0);",
    );
    assert_eq!((a.x, a.y), (2 * 65536, 3 * 65536));
}

#[test]
fn 輪郭ペンと保存ペンで線分を描く() {
    let 入力 = r#"beginchar("A",8pt,8pt,0pt);
pickup makepen((-1pt,-2pt)--(1pt,-2pt)--(1pt,2pt)--(-1pt,2pt)--cycle);
n:=savepen;
pickup nullpen; draw (0,0)--(4pt,0);
pickup n; draw (0,0)--(4pt,0);
draw (0,0)--(4pt,0) withpen pencircle xscaled 8 yscaled 2 rotated 90;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 図形群 = &字形群[&'A'].図形;
    assert_eq!(図形群.len(), 2);
    for (図形, 高さ) in 図形群.iter().zip([2 * 65536, 2 * 65536]) {
        let mf::図形::多角形 { 点群 } = 図形 else {
            panic!("多角形が必要です")
        };
        assert_eq!(点群.iter().map(|p| p.y).max(), Some(高さ));
        assert_eq!(点群.iter().map(|p| p.y).min(), Some(-高さ));
    }
    assert!(mf::点描する(&字形群[&'A'], 150).unwrap().黒画素数() > 50);
}

#[test]
fn 条件付きpickupと添字付きペン番号を扱う() {
    let 入力 = r#"beginchar("A",8pt,8pt,0pt);
n:=0;
pickup if true: pencircle scaled 1pt; n:=3 else: nullpen fi;
p[n]:=savepen;
pickup nullpen; pickup p[1+2];
draw (n,0)--(4,0); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, 太さ, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(始点.x, 3 * 65536);
    assert_eq!(太さ, 65536);
}

#[test]
fn 線形方程式で補間の端点を求める() {
    let (始点, _) = 操作後の線分("numeric depth; .5[8,-depth]=3; draw (depth,0)--(3,0);");
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn 接尾辞ループは別名を展開せずに受け取る() {
    let (始点, _) = 操作後の線分(
        "def leftname=+1 enddef; xleftname:=2; forsuffixes $=leftname: n:=x$; endfor; draw (n,0)--(3,0);",
    );
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn plainの字形初期化で寸法を丸めて字形の状態を復元する() {
    // ピクチャ用のdrawマクロだけを避け、字形の管理に実際のplain定義を使う。
    let plain = include_str!("../upstream/knuth/lib/plain.mf")
        .replace("def draw expr p =", "def plain_draw expr p =");
    let 入力 = format!(
        r#"{}
mode_def testmode=pixels_per_inch:=72.27; enddef;
mode:=testmode; mode_setup;
beginchar(65,6.25pt#,7pt#,0);
if known charwd: charwd:=charwd+1; fi;
pickup pencircle scaled 1pt;
draw (0,0)--(w,h); endchar;
beginchar("B",6pt#,7pt#,0);
pickup pencircle scaled 1pt;
draw (0,0)--(w,h); endchar;"#,
        plain
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    assert_eq!(字形群[&'A'].幅, 7 * 65536 + 16384);
    assert_eq!(字形群[&'B'].幅, 6 * 65536);
    let mf::図形::線分 { 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(終点.x, 6 * 65536);
}

#[test]
fn 字形座標の連立と式に埋め込んだ条件を評価する() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar(65,8pt#,8pt#,0);
x1=x2+2; x1+x2=8;
a:=x1 if true: -1 fi;
b:=x2 if false: +99 fi;
draw (a,b)--(0,0); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (4 * 65536, 3 * 65536));
}

#[test]
fn 方程式で局所マクロの数値と確定済みの有理数を使う() {
    let (始点, _) = 操作後の線分(
        "vardef ratio(expr a)=numeric t,result; 3t=a; result=9t*t; result enddef;
         numeric x; x=ratio(2); draw (x,0)--(x,1);",
    );
    assert_eq!(始点.x, 4 * 65536);
}

#[test]
fn 既知の点に等しい座標対から連立方程式を作る() {
    let (始点, _) =
        操作後の線分("numeric x,y; (x+y,x-y)=(8,0) rotated 90; draw (x,y)--(1,1);");
    assert_eq!((始点.x, 始点.y), (4 * 65536, -4 * 65536));
}

#[test]
fn 式グループはsaveした名前だけを戻す() {
    let (始点, _) = 操作後の線分(
        "x1l=3; vardef f = x1l:=5; 0 enddef; a=f; draw (x1l,0)--(0,0);",
    );
    assert_eq!(始点.x, 5 * 65536);
    let (始点, _) = 操作後の線分(
        "x1l=3; vardef g = save x1l; x1l:=9; 0 enddef; b=g; draw (x1l,0)--(0,0);",
    );
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn vardef内で作った方程式の結果はグループを抜けても残る() {
    // mf.web: vardef の endgroup は save した名前だけを戻すので、
    // グループ内で作った方程式とその解は外でも生きている。
    let (始点, _) = 操作後の線分(
        "vardef f = numeric x,y; x+y=5; 0 enddef; n:=f; y:=2; draw (x,0)--(0,0);",
    );
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn saveした変数は方程式の意味も元へ戻す() {
    // save の後に作った方程式は save した名前から切り離される。
    let (始点, _) = 操作後の線分(
        "x:=1; vardef g = save x; numeric y; x+y=5; 0 enddef; n:=g; y:=2; draw (x,y)--(0,0);",
    );
    assert_eq!((始点.x, 始点.y), (65536, 2 * 65536));
    // save の前にあった方程式は元の名前へ戻る。
    let (始点, _) = 操作後の線分(
        "numeric x,y; x+y=6; begingroup save y; y=2; endgroup; y=1; draw (x,0)--(0,0);",
    );
    assert_eq!(始点.x, 5 * 65536);
}

#[test]
fn 配列宣言した名前の添字を方程式で使う() {
    // numeric q[] は mf.web では q1 や q[1] も宣言する。
    let (始点, _) = 操作後の線分("numeric q[]; 2q1=6; draw (q1,0)--(0,0);");
    assert_eq!(始点.x, 3 * 65536);
}

#[test]
fn 数値の分数は補間より先にまとめる() {
    // mf.webは `2/3[x,y]` を `(2/3)[x,y]` と読む。`2/(3[x,y])` ではない。
    let (始点, _) = 操作後の線分(
        "numeric x1,x2,x3; x2=0; x1 = 2/3[x2,x3]; x3=3; draw (x1,0)--(0,1);",
    );
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn ピタゴラス演算は加減算の後で評価する() {
    let (始点, _) = 操作後の線分("a:=1+2++4; b:=5+-+3; draw (a,b)--(0,0);");
    assert_eq!((始点.x, 始点.y), (5 * 65536, 4 * 65536));
}

#[test]
fn 日本語の命令と識別子で字形を描く() {
    let 入力 = r#"変数定義 幅を倍にする(expr 長さ) = 2*長さ 定義終わり;
字形開始("A", 6pt, 5pt, 0pt);
数値 終点２;
終点２ := 幅を倍にする(2pt);
ペン選択 pencircle scaled .5pt;
描く (0,0)--(終点２,0);
字形終了;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(終点.x, 4 * 65536);
}

#[test]
fn whateverの係数を独立に解いて直線の交点を求める() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef;
mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
z0=whatever[(0,0),(6,6)]=whatever[(0,4),(6,4)];
z1=whatever[(0,0),(6,6)]=whatever[(0,2),(6,2)];
draw (x0,y0)--(x1,y1); endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (4 * 65536, 4 * 65536));
    assert_eq!((終点.x, 終点.y), (2 * 65536, 2 * 65536));
}

#[test]
fn 未確定の式を含む座標対の等式を解ける() {
    // penpos の (x@#r-x@#l,y@#r-y@#l)=(b,0) rotated d は、b が未確定の式でも
    // 座標対の線形等式として解ける（右辺が既知の点として読めない場合）。
    let (始点, _) = 操作後の線分(
        "numeric alpha, left_stem, x2l, x2r; x2l=10; left_stem=2;
         alpha=x2r/4;
         (x2r-x2l,0)=(alpha*left_stem,0) rotated 0;
         draw (x2r,0)--(0,0);",
    );
    // x2r-10 = (x2r/4)*2 から x2r=20。点の座標は pt として尺度倍される。
    assert_eq!(始点.x, 20 * 65536);
}

#[test]
fn whateverの補間は平行線と未確定の方向を診断する() {
    for (式, 診断) in [
        ("z0=whatever[(0,0),(1,0)]=whatever[(0,1),(1,1)]", "矛盾"),
        ("z0=whatever[z1,z2]", "既知の方向"),
    ] {
        let 入力 = format!("mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup; {式};");
        let 失敗 = mf::定義を読み込む(&入力, &mut |_| Ok(String::new())).unwrap_err();
        assert!(失敗.説明.contains(診断), "{失敗}");
    }
}

#[test]
fn cmのpenposの座標を呼出し元の経路に使える() {
    let 基礎 = include_str!("../upstream/cm/mf/cmbase.mf");
    let 開始 = 基礎.find("vardef penpos@#").unwrap();
    let 定義 = 基礎[開始..].split_once("enddef;").unwrap().0;
    let 入力 = format!(
        r#"{定義}enddef;
mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
z1=(3,2); penpos1(2,0);
z2=(3,4); penpos2(2,0);
z3=whatever[z1r,z2r]=whatever[(1,3),(6,3)];
draw z1l--z3; endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (2 * 65536, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (4 * 65536, 3 * 65536));
}

#[test]
fn 数字と文字を含む接尾辞を名前に差し込む() {
    let (始点, 終点) = 操作後の線分(
        "def stroke(suffix $) = draw (x$,0)--(x$,1); enddef; x3l:=2pt; stroke(3l);",
    );
    assert_eq!(始点.x, 2 * 65536);
    assert_eq!(終点.x, 2 * 65536);
}

#[test]
fn 補正マクロを未知数に適用して座標を決める() {
    let (始点, _) = 操作後の線分(
        "vardef 補正 primary 値=値+2 enddef; numeric x; 補正 x=7; draw (x,0)--(0,0);",
    );
    assert_eq!(始点.x, 5 * 65536);
}

#[test]
fn 座標対の補間とマクロが返す曲線を経路へ接続する() {
    let (始点, 終点) =
        操作後の線分("vardef 弧=(2,1)..(3,2) enddef; draw 0.5[(0,0),(2,0)]--弧;");
    assert_eq!((始点.x, 始点.y), (65536, 0));
    assert_eq!((終点.x, 終点.y), (2 * 65536, 65536));
}

#[test]
fn 接尾辞の置換が別名の一部に及ばない() {
    let (始点, _) = 操作後の線分(
        "tiny.top:=2; x3l:=3; def stroke(suffix to)=draw (tiny.top,x.to)--(0,0); enddef; stroke(3l);",
    );
    assert_eq!((始点.x, 始点.y), (2 * 65536, 3 * 65536));
}

#[test]
fn penposへ渡したwhateverを回転後の座標差で求める() {
    let 基礎 = include_str!("../upstream/cm/mf/cmbase.mf");
    let 開始 = 基礎.find("vardef penpos@#").unwrap();
    let 定義 = 基礎[開始..].split_once("enddef;").unwrap().0;
    let 入力 = format!(
        r#"{定義}enddef;
mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
z1=(3,4); penpos1(whatever,angle((0,1)));
if true: y1r else: y1l fi=6;
draw z1l--z1r; endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (3 * 65536, 2 * 65536));
    assert_eq!((終点.x, 終点.y), (3 * 65536, 6 * 65536));
}

#[test]
fn plainのpenstrokeは左右の経路をつないで塗る() {
    let plain = include_str!("../upstream/knuth/lib/plain.mf");
    let 開始 = plain.find("def penstroke text t").unwrap();
    let 定義 = plain[開始..].split_once("enddef;").unwrap().0;
    let 入力 = format!(
        r#"{定義}enddef;
mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
z1l=(1,1); z2l=(6,1);
z1r=(1,3); z2r=(6,3);
penstroke z1e--z2e; endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::多角形 { 点群 } = &字形群[&'A'].図形[0] else {
        panic!("多角形が必要です")
    };
    assert_eq!(点群.len(), 4);
    assert_eq!(点群.iter().map(|点| 点.y).max(), Some(3 * 65536));
    assert!(mf::点描する(&字形群[&'A'], 150).unwrap().黒画素数() > 30);
}

#[test]
fn cmのセリフの基準点を回転と未知の補間から求める() {
    let 基礎 = include_str!("../upstream/cm/mf/cmbase.mf");
    let 定義 = |名前| {
        let 開始 = 基礎.find(名前).unwrap();
        基礎[開始..].split_once("enddef;").unwrap().0
    };
    let ペン位置 = 定義("vardef penpos@#");
    let 基準点 = 定義("def prime_points_inside");
    let 入力 = format!(
        r#"{ペン位置}enddef; {基準点}enddef;
mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
pickup pencircle scaled 1pt;
z1=(2,2); z2=(5,6);
penpos1(2,0);
prime_points_inside(1,2);
draw z1'l--z1'r;
endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert!(始点.x < 終点.x);
    assert_eq!(始点.y, 終点.y);
}

#[test]
fn 名前付き座標と保存ペンの偏りを等式で使う() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
pickup pencircle scaled 2pt; 保存:=savepen;
pickup pencircle scaled 1pt;
top y.a1=4;
pair 下向き; 下向き:=(0,1)-(0,3);
z.a1+penoffset 下向き of currentpen=penoffset 下向き of pen_[保存]+(4,3.5);
draw z.a1--(4,5);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (229376, 229376));
}

#[test]
fn 座標の片方を先に決めて残りを点の方程式で解く() {
    let (始点, 終点) =
        操作後の線分("pair p; ypart p=3; p=whatever[(0,0),(8,6)]; draw p--(ypart p,0);");
    assert_eq!((始点.x, 始点.y), (4 * 65536, 3 * 65536));
    assert_eq!(終点.x, 3 * 65536);
}

#[test]
fn 消去した画素は後から塗り直せる() {
    let 入力 = r#"beginchar("A",6pt,6pt,0pt);
fill (0,0)--(6pt,0)--(6pt,6pt)--(0,6pt)--cycle;
erase fill (1pt,1pt)--(5pt,1pt)--(5pt,5pt)--(1pt,5pt)--cycle;
fill (2pt,2pt)--(4pt,2pt)--(4pt,4pt)--(2pt,4pt)--cycle;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert_eq!(点描.黒画素数(), 24);
    assert!(点描.画素を得る(0, 0));
    assert!(!点描.画素を得る(1, 1));
    assert!(点描.画素を得る(2, 2));
}

#[test]
fn 未確定のexpr引数を後続の等式で解く() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",8pt#,8pt#,0);
numeric n;
def 座標を決める(expr 値) = x1=値; enddef;
座標を決める(n-1);
n=5;
draw (x1,0)--(0,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(始点.x, 4 * 65536);
}

#[test]
fn 座標を再代入しても古い値を参照する制約が残る() {
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",12pt#,8pt#,0);
x1+x2=10; x1:=x1+2; x2=3;
draw (x1,x2)--(0,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!((始点.x, 始点.y), (9 * 65536, 3 * 65536));
}

#[test]
fn 曲線と直線の交点時刻を求める() {
    let (点, _) = 操作後の線分(
        "path p,q; p:=(0,0)..controls (0,4pt) and (4pt,4pt)..(4pt,0); q:=(2pt,0)--(2pt,4pt); numeric t; t=xpart(p intersectiontimes q); point a; a:=point t of p; draw a--a;",
    );
    assert_eq!((点.x, 点.y), (2 * 65536, 3 * 65536));
}

#[test]
fn 交点がない経路では両方の時刻が負一になる() {
    let (点, _) = 操作後の線分(
        "path p,q; p:=(0,0)--(4pt,0); q:=(0,1pt)--(4pt,1pt); point a; a:=(p intersectiontimes q); draw a--a;",
    );
    assert_eq!((点.x, 点.y), (-65536, -65536));
}

#[test]
fn 記号トークンをマクロの区切りに使える() {
    let mut 読み込み = |_: &str| -> knutex::結果<String> { Err(エラー::新規("inputなし")) };
    mf::定義を読み込む("def f(text t,|)=t enddef;", &mut 読み込み).unwrap();
}

#[test]
fn 通常の字形は飽和の警告を出さない() {
    let _ = mf::読み込む(SIMPLE).unwrap();
    assert!(mf::警告を取る().is_empty());
}

/// 式を評価し、`期待` と等しいかを条件分岐で確かめてから固定の線を描く。
/// 一致しなければ描画される座標が変わるので、内部の assert で検出できる。
fn 値を確かめる(式: &str, 期待: i64, 長さ: bool) -> Vec<mf::警告> {
    let 期待値 = if 長さ {
        format!("{期待}sp")
    } else {
        期待.to_string()
    };
    let 入力 = format!(
        r#"beginchar("A", 2pt, 2pt, 0pt); n := {式}; if n = {期待値}: draw (1pt,0)--(1pt,0); else: draw (2pt,0)--(2pt,0); fi; endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    assert_eq!(始点.x, 65536, "式 `{式}` の値が {期待値} ではありません");
    mf::警告を取る()
}

fn 飽和の警告がある(警告群: &[mf::警告]) -> bool {
    警告群
        .iter()
        .any(|警告| 警告.説明.contains("飽和"))
}

#[test]
fn scaledの加減算は境界で飽和し警告を残す() {
    let 上限 = mf::尺度最大;
    // 上限ちょうどは飽和しない。
    assert!(値を確かめる("1073741823sp + 1073741824sp", 上限, true).is_empty());
    assert!(値を確かめる("-1073741823sp - 1073741824sp", -上限, true).is_empty());
    assert!(値を確かめる("2147483647sp - 1sp", 上限 - 1, true).is_empty());
    // 上限を1超えると el_gordo で止まり、警告が残る。
    let 警告群 = 値を確かめる("2147483647sp + 1sp", 上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    let 警告群 = 値を確かめる("2147483647sp + 2147483647sp", 上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    // 下限も -el_gordo で止まる。
    let 警告群 = 値を確かめる("-2147483647sp - 1sp", -上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    let 警告群 = 値を確かめる("-2147483647sp - 2147483647sp", -上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
}

#[test]
fn scaledの乗除算は境界で飽和し警告を残す() {
    let 上限 = mf::尺度最大;
    // 2^31-2 までは飽和しない。
    assert!(値を確かめる("1073741823sp * 2", 上限 - 1, true).is_empty());
    assert!(値を確かめる("-1073741823sp * 2", -(上限 - 1), true).is_empty());
    assert!(値を確かめる("2147483646sp / 1", 上限 - 1, true).is_empty());
    assert!(値を確かめる("-2147483646sp / 1", -(上限 - 1), true).is_empty());
    // 2^31 は el_gordo を超えるので飽和する。
    let 警告群 = 値を確かめる("1073741824sp * 2", 上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    let 警告群 = 値を確かめる("-1073741824sp * 2", -上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    let 警告群 = 値を確かめる("2147483647sp / 0.5", 上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
    let 警告群 = 値を確かめる("-2147483647sp / 0.5", -上限, true);
    assert!(飽和の警告がある(&警告群), "{警告群:?}");
}

#[test]
fn scaledの丸めは半分を零から遠い側へ丸める() {
    // 0.0000152587890625pt は scaled の 1。
    assert!(値を確かめる("0.0000152587890625pt * 0.5", 1, true).is_empty());
    assert!(値を確かめる("-0.0000152587890625pt * 0.5", -1, true).is_empty());
    // 1/65536pt を 2pt で割ると 1/2。*1pt は値を変えない。
    assert!(値を確かめる("0.0000152587890625pt / 2pt * 1pt", 1, true).is_empty());
    assert!(値を確かめる("-0.0000152587890625pt / 2pt * 1pt", -1, true).is_empty());
    // 丸めの境目のすぐ内側と外側。
    assert!(値を確かめる("0.0000152587890625pt * 0.4999847412109375", 0, true).is_empty());
    assert!(値を確かめる("0.0000152587890625pt * 0.5000152587890625", 1, true).is_empty());
}

#[test]
fn リテラルの飽和と範囲は警告として記録する() {
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt); draw (0,0)--(10000000000000000,0); endchar;"#,
    )
    .unwrap();
    assert_eq!(字形群[&'A'].図形.len(), 1);
    let mf::図形::線分 { 始点, 終点, .. } = &字形群[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    assert_eq!((始点.x, 始点.y), (0, 0));
    assert_eq!((終点.x, 終点.y), ((1 << 31) - 1, 0));
    let 警告群 = mf::警告を取る();
    assert!(飽和の警告がある(&警告群), "{警告群:?}");

    // i64 に収まる値は従来どおり保つ（D-04 の範囲の扱い）。
    let 字形群 = mf::読み込む(r#"beginchar("A", 2147483647sp, 2pt, 0pt); endchar;"#).unwrap();
    assert_eq!(字形群[&'A'].幅, mf::尺度最大);
    assert!(mf::警告を取る().is_empty());
    let 字形群 =
        mf::読み込む(r#"beginchar("A", 2147483648sp, 2pt, 0pt); endchar;"#).unwrap();
    assert_eq!(字形群[&'A'].幅, 2147483648);
    assert!(mf::警告を取る().is_empty());

    // 非常に長い数字列も桁あふれせず、el_gordo へ飽和する。
    let 長い = "9".repeat(60);
    let 字形群 = mf::読み込む(&format!(
        r#"beginchar("A", {長い}sp, 2pt, 0pt); endchar;"#
    ))
    .unwrap();
    assert_eq!(字形群[&'A'].幅, mf::尺度最大);
    assert!(飽和の警告がある(&mf::警告を取る()));

    // 小数は mf.web と同じ17桁までを見る。それ以降の桁は桁あふれしない。
    let 長い小数 = format!("0.{}sp", "9".repeat(100));
    let 字形群 = mf::読み込む(&format!(
        r#"beginchar("A", {長い小数}, 2pt, 0pt); endchar;"#
    ))
    .unwrap();
    assert_eq!(字形群[&'A'].幅, 1);
    assert!(mf::警告を取る().is_empty());
}

#[test]
fn 単独の点は読み捨てる() {
    // mf.web: 点の直後が点でも数字でもないとき、点は無視される。
    let (始点, _) = 操作後の線分("x := 1pt . ; draw (x,0)--(0,0);");
    assert_eq!((始点.x, 始点.y), (65536, 0));
}

#[test]
fn ホビーの制御点が原典の実行結果と一致する() {
    // 参照値は本物のMETAFONT 2.71828182（Nixシェル）で
    // p := (0,0)..(10,8)..(12,4)..(20,0); の制御点を show して得た。
    let (始点, 終点) = 操作後の線分(
        "path p; p := (0,0)..(10,8)..(12,4)..(20,0);\n         draw (xpart precontrol 1 of p, ypart precontrol 1 of p)\n         -- (xpart postcontrol 1 of p, ypart postcontrol 1 of p);",
    );
    let 近い = |a: i64, b: f64| (a as f64 / 65536.0 - b).abs() < 0.001;
    assert!(近い(始点.x, 4.61732) && 近い(始点.y, 14.17615), "{始点:?}");
    assert!(近い(終点.x, 10.98949) && 近い(終点.y, 6.86465), "{終点:?}");
}

#[test]
fn ホビーは閉路と張力も原典と同じく解く() {
    // 参照値は本物のMETAFONTで次の経路を show して得た。
    // p := (0,0){1,0}..(10,10)..(20,0){-1,0}..cycle;
    // p := (0,0)..tension 2..(10,8)..(20,0);
    let 閉 = mf::読み込む(
        r#"beginchar("A", 30pt, 30pt, 0pt);
path p; p := (0,0){1,0}..(10,10)..(20,0){-1,0}..cycle;
draw (xpart postcontrol 1 of p, ypart postcontrol 1 of p)--(xpart precontrol 2 of p, ypart precontrol 2 of p);
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 閉[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    let 近い = |a: i64, b: f64| (a as f64 / 65536.0 - b).abs() < 0.001;
    assert!(近い(始点.x, 21.94724) && 近い(始点.y, 21.94724), "{始点:?}");
    assert!(近い(終点.x, 31.58768) && 近い(終点.y, -0.00002), "{終点:?}");

    let 張 = mf::読み込む(
        r#"beginchar("A", 30pt, 30pt, 0pt);
path p; p := (0,0)..tension 2..(10,8)..(20,0);
draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(xpart precontrol 1 of p, ypart precontrol 1 of p);
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 張[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    assert!(近い(始点.x, 1.45697) && 近い(始点.y, 1.57619), "{始点:?}");
    assert!(近い(終点.x, 8.14244) && 近い(終点.y, 6.92456), "{終点:?}");
}

#[test]
fn ホビーはcurlの指定を端点条件に使う() {
    // 参照値は本物のMETAFONTで
    // p := (0,0){curl 2}..(10,8)..(20,0); を show して得た。
    let 字形 = mf::読み込む(
        r#"beginchar("A", 30pt, 30pt, 0pt);
path p; p := (0,0){curl 2}..(10,8)..(20,0);
draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(xpart precontrol 1 of p, ypart precontrol 1 of p);
endchar;"#,
    )
    .unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形[&'A'].図形[0] else {
        panic!("線分が必要です");
    };
    let 近い = |a: i64, b: f64| (a as f64 / 65536.0 - b).abs() < 0.001;
    assert!(近い(始点.x, -0.33739) && 近い(始点.y, 4.96425), "{始点:?}");
    assert!(近い(終点.x, 4.6173) && 近い(終点.y, 8.52046), "{終点:?}");
}

#[test]
fn 数値の分数は暗黙の乗算より先にまとめる() {
    // mf.web: 1/2x は (1/2)·x。1/(2x) ではない。
    let (始点, _) = 操作後の線分("x:=4; draw (1/2x,0)--(0,0);");
    assert_eq!((始点.x, 始点.y), (2 * 65536, 0));
}

#[test]
fn floorは括弧なしの引数とoddを読む() {
    // mf.web の scan_unary は `floor .75u` のような括弧なしの primary を受ける。
    let (始点, _) = 操作後の線分("numeric x; x:=floor 3.7; draw (x,0)--(0,0);");
    assert_eq!(始点.x, 3 * 65536);
    // odd は round_unscaled の整数で判定し、真偽値は 0 と尺度で表す。
    let (始点, _) = 操作後の線分(
        "if odd 3: draw (1,0)--(0,0); else: draw (2,0)--(0,0); fi",
    );
    assert_eq!(始点.x, 65536);
    let (始点, _) = 操作後の線分(
        "if odd -2: draw (1,0)--(0,0); else: draw (2,0)--(0,0); fi",
    );
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn 保存ペンの添字付き配列とknownを扱える() {
    // cmbaseのpos/currentbreadthと同じ形。pen_[q]とbreadth_[q]を
    // 添字付きの名前として読み書きできるか確認する。
    let (始点, _) = 操作後の線分(
        "numeric n, breadth_[], currentbreadth; n := savepen; breadth_[n] := 3pt;
         currentbreadth := 0;
         if known breadth_[n]: currentbreadth := breadth_[n]; fi
         draw (currentbreadth,0)--(0,0);",
    );
    assert_eq!((始点.x, 始点.y), (3 * 65536, 0));
}

const CMR10の文字群: [char; 21] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V',
    'W', 'X', 'Y',
];

fn cmr10の字形(文字群: &[char]) -> std::collections::BTreeMap<char, mf::字形> {
    cmr10の字形を試す(文字群).unwrap()
}

fn cmr10の字形を試す(
    文字群: &[char],
) -> knutex::結果<std::collections::BTreeMap<char, mf::字形>> {
    cmr10を試す(文字群, None)
}

fn cmr10の小文字の字形(
    文字群: &[char],
) -> std::collections::BTreeMap<char, mf::字形> {
    cmr10の小文字の字形を試す(文字群).unwrap()
}

fn cmr10の小文字の字形を試す(
    文字群: &[char],
) -> knutex::結果<std::collections::BTreeMap<char, mf::字形>> {
    cmr10を試す(文字群, Some("generate romanl"))
}

fn cmr10の数字の字形(
    文字群: &[char],
) -> std::collections::BTreeMap<char, mf::字形> {
    cmr10を試す(文字群, Some("generate romand")).unwrap()
}

fn cmr10の入力と読み込み器<'a>(
    plain: &'a str,
    生成する文: Option<&'a str>,
) -> (String, impl FnMut(&str) -> knutex::結果<String> + 'a) {
    let job = r#"
mode_def knutex_preview =
 proofing:=0; fontmaking:=1; tracingtitles:=0;
 pixels_per_inch:=600; blacker:=0; fillin:=0; o_correction:=1;
enddef;
mode:=knutex_preview; mag:=1;
input cmr10
"#;
    let 入力 = format!("{plain}\n{job}");
    let 読み込み = move |名前: &str| -> knutex::結果<String> {
        let 基底 = 名前.strip_suffix(".mf").unwrap_or(名前);
        if 名前 == "plain.mf" {
            return Ok(plain.to_owned());
        }
        let 本文 = std::fs::read_to_string(format!("upstream/cm/mf/{基底}.mf"))
            .map_err(|e| エラー::新規(e.to_string()))?;
        if let Some(文) = 生成する文
            && 基底 == "cmr10"
        {
            // romanu の Y が未確定の y0 で止まるため、小文字・数字・記号の
            // 段階では roman.mf の初期化だけを行って対象のファイルを直接読む。
            return Ok(本文.replace("generate roman", &format!("mode_setup; font_setup; {文}")));
        }
        Ok(本文)
    };
    (入力, 読み込み)
}

fn cmr10を試す(
    文字群: &[char],
    生成する文: Option<&str>,
) -> knutex::結果<std::collections::BTreeMap<char, mf::字形>> {
    let plain = std::str::from_utf8(include_bytes!("../upstream/knuth/lib/plain.mf")).unwrap();
    let (入力, mut 読み込み) = cmr10の入力と読み込み器(plain, 生成する文);
    let 字形群 =
        mf::必要な字形を読み込む(&入力, &mut 読み込み, 文字群.iter().copied().collect())?;
    let 警告群 = mf::警告を取る();
    // W の floor は引数が既知でないため、mf.web の bad_unary と同じ回復で
    // 引数をそのまま返す（警告として記録する）。飽和などの他の警告は認めない。
    let 想定外: Vec<_> = 警告群
        .into_iter()
        .filter(|警告| !警告.説明.contains("floor"))
        .collect();
    assert!(
        想定外.is_empty(),
        "CMR10の評価で想定外の警告が起きました: {想定外:?}"
    );
    Ok(字形群)
}

fn cmr10の寸法を確かめる(
    字形群: &std::collections::BTreeMap<char, mf::字形>,
    文字群: &[char],
) {
    use knutex::字幅;
    let フォント = 字幅::フォント::読み込む(
        "cmr10".into(),
        include_bytes!("../upstream/cm/cmr10.tfm"),
    )
    .unwrap();
    let 近い = |a: i64, b: i32| (a - i64::from(b)).abs() <= 1;
    for 文字 in 文字群 {
        let tfm = フォント.字形寸法を得る(*文字).unwrap();
        let 字形 = &字形群[文字];
        assert!(
            近い(字形.幅, tfm.幅),
            "{文字}の幅: {} と {}",
            字形.幅,
            tfm.幅
        );
        assert!(
            近い(字形.高さ, tfm.高さ),
            "{文字}の高さ: {} と {}",
            字形.高さ,
            tfm.高さ
        );
        assert!(
            近い(字形.深さ, tfm.深さ),
            "{文字}の深さ: {} と {}",
            字形.深さ,
            tfm.深さ
        );
    }
}

/// 点描の幅・高さ・黒画素数と黒画素の配置を一つの値にまとめる。
fn 画素の摘要(点描: &mf::点描) -> u64 {
    let mut 値: u64 = 0xcbf2_9ce4_8422_2325;
    for (i, 黒) in 点描.画素.iter().enumerate() {
        if *黒 {
            値 ^= i as u64;
            値 = 値.wrapping_mul(0x100_0000_01b3);
        }
    }
    for 数 in [点描.幅 as u64, 点描.高さ as u64, 点描.黒画素数() as u64] {
        値 ^= 数;
        値 = 値.wrapping_mul(0x100_0000_01b3);
    }
    値
}

#[test]
#[ignore = "重い: CMR10の20字形を600dpiで点描する（全件は cargo test -- --include-ignored）"]
fn CMの字形幅と高さがcmr10のtfmと一致する() {
    let 字形群 = cmr10の字形(&CMR10の文字群);
    cmr10の寸法を確かめる(&字形群, &CMR10の文字群);
    // Sは字形数も確かめる（旧 cmr10のSを生成する を統合）。
    assert_eq!(字形群[&'S'].図形.len(), 5, "Sの図形数");
    // 600dpiの点描の回帰。寸法が同じでも画素が変わればここで検出する。
    // 2026-12-10: 辺の数字化を mf.web の fill_spec（biased coordinates と
    // 端点補正）へ替え、円形ペンの包絡を一枚の輪郭にした後の値。
    let 期待: [(char, u64); 21] = [
        ('A', 0x08889614cf62338f), // 黒 686
        ('B', 0xd5c6cf7c420f3e2e), // 黒 1057
        ('C', 0xa0a1ee146b9b423f), // 黒 716
        ('D', 0x7e8fe1aee61db6d2), // 黒 990
        ('E', 0x7645cdd40112c90d), // 黒 885
        ('F', 0xe96efb37d924bbe7), // 黒 739
        ('G', 0xd7fe320d3c852a79), // 黒 897
        ('H', 0x875e582b6a3cd683), // 黒 1073
        ('I', 0x4fc07f31c144ecf4), // 黒 511
        ('J', 0x1155e50d9c477ebc), // 黒 555
        // O はピクチャの重み累積と cull を mf.web に合わせた後、
        // 数字化の変更で 942→930→933 になった（参照 934）。
        ('O', 0x34dbde779b65b4ab), // 黒 933
        ('P', 0xbdc4ef32b31c36ae), // 黒 790
        // Q もピクチャの重み累積と cull、数字化の変更で変わった（黒 1167）。
        ('Q', 0x6614610a7878bf74), // 黒 1167
        ('R', 0xd372b4cb89997ae8), // 黒 1027
        ('S', 0xcda616f58e4d410a), // 黒 819
        ('T', 0xa5f9ce1a8286beea), // 黒 703
        ('U', 0xed4654e114bd65bd), // 黒 665
        ('V', 0x4e7ab4c60336565c), // 黒 616
        ('W', 0x14e8ea30f31e3a67), // 黒 933
        ('X', 0x851cfd548445e2cb), // 黒 792
        ('Y', 0xa4d52d5a0335781c), // 黒 656
    ];
    for (文字, 期待値) in 期待 {
        let 点描 = mf::点描する(&字形群[&文字], 600).unwrap();
        assert_eq!(
            画素の摘要(&点描),
            期待値,
            "{文字}の画素が変わりました（黒画素数 {}）",
            点描.黒画素数()
        );
        if 文字 == 'S' {
            assert!(点描.黒画素数() > 100, "Sの黒画素数 {}", 点描.黒画素数());
        }
    }
}

const 参照の黒画素数: [(char, usize); 10] = [
    ('A', 720),
    ('B', 971),
    ('C', 677),
    ('D', 1015),
    ('E', 883),
    ('F', 760),
    ('G', 830),
    ('H', 1115),
    ('I', 550),
    ('O', 934),
];

#[test]
fn CMの字形の境界枠と黒画素を600dpiの参照と比べる() {
    // 参照は cmr10.pk（TeX Live）。画素の一致ではなく、字形ごとの黒画素数の
    // 比と境界枠を記録する。比の許容幅は現状の差を追跡するためのもの。
    let 文字群: Vec<char> = 参照の黒画素数.iter().map(|&(c, _)| c).collect();
    let 字形群 = cmr10の字形(&文字群);
    let 出力先 = std::path::Path::new("target/cm-comparison");
    std::fs::create_dir_all(出力先).unwrap();
    let mut 記録 = String::from("字形 参照 knutex 比 幅 高さ 最小x(pt) 最小y(pt)\n");
    let 画素寸法 = 72.27 / 600.0;
    for (文字, 参照) in 参照の黒画素数 {
        let 点描 = mf::点描する(&字形群[&文字], 600).unwrap();
        let 黒 = 点描.黒画素数();
        let 比 = 黒 as f64 / 参照 as f64;
        assert!(
            (0.85..=1.20).contains(&比),
            "{文字}: 参照 {参照} に対し {黒}（比 {比:.2}）"
        );
        // 境界枠は字形の寸法の枠をペンの半径と丸めの分だけ広げた範囲に収まること。
        let 字形 = &字形群[&文字];
        let 枠幅 = 字形.幅 as f64 / 65536.0 / 画素寸法;
        let 枠高 = (字形.高さ + 字形.深さ) as f64 / 65536.0 / 画素寸法;
        assert!(
            点描.幅 as f64 <= 枠幅 + 8.0 && 点描.高さ as f64 <= 枠高 + 8.0,
            "{文字}: 点描 {}x{} が枠 {枠幅:.1}x{枠高:.1} を超えました",
            点描.幅,
            点描.高さ
        );
        // 残った差を画像で確かめられるよう、点描をそのままPBMで残す。
        let mut 画像 = format!("P1\n{} {}\n", 点描.幅, 点描.高さ);
        for 行 in (0..点描.高さ).rev() {
            for 列 in 0..点描.幅 {
                画像.push_str(if 点描.画素を得る(列, 行) { "1 " } else { "0 " });
            }
            画像.push('\n');
        }
        std::fs::write(出力先.join(format!("{文字}.pbm")), 画像).unwrap();
        記録.push_str(&format!(
            "{文字} {参照} {黒} {比:.3} {} {} {:.3} {:.3}\n",
            点描.幅, 点描.高さ, 点描.最小x, 点描.最小y
        ));
    }
    std::fs::write(出力先.join("summary.txt"), 記録).unwrap();
}

// h は従来の回帰、m〜y は h_stroke のグループ式と good.y を解いた後に
// 生成・照合できる小文字。z はまだ停止する（残りの停止の試験を見よ）。
const CMR10の小文字群: [char; 14] =
    ['h', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y'];

const CMR10の数字群: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];

const CMR10の記号群: [(&str, &str, &[char]); 3] = [
    (
        "punct",
        "generate punct",
        &[
            '!', '#', '%', '\'', '(', ')', '*', '+', ',', '.', '/', ':', ';', '=', '@', '[',
            ']', '`',
        ],
    ),
    ("comlig", "generate comlig", &['"', '-', '\\', '{', '|']),
    ("accent", "generate accent", &['^', '~']),
];

#[test]
#[ignore = "重い: CMR10の記号の寸法を600dpiで点描して照合する（全件は cargo test -- --include-ignored）"]
fn CMの記号の寸法がcmr10のtfmと一致する() {
    for (部分, 生成する文, 文字群) in CMR10の記号群 {
        let 字形群 = cmr10を試す(文字群, Some(生成する文))
            .unwrap_or_else(|失敗| panic!("{部分}: {失敗:?}"));
        cmr10の寸法を確かめる(&字形群, 文字群);
    }
}

#[test]
#[ignore = "重い: CMR10の数字10字形を600dpiで点描する（全件は cargo test -- --include-ignored）"]
fn CMの数字の寸法がcmr10のtfmと一致する() {
    let 字形群 = cmr10の数字の字形(&CMR10の数字群);
    cmr10の寸法を確かめる(&字形群, &CMR10の数字群);
}

#[test]
fn 三つの点の接続とテキスト引数を使える() {
    // plain の `...` はマクロ、cmbase の `{{...}}` は let で作ったグループ。
    // 生のトークン列を取る text 引数と、経路の途中の if 展開を回帰する。
    for 本体 in [
        "path p; p := (0,0) .. (10,10); draw p;",
        "path p; p := (0,0) .. tension 1 .. (10,10); draw p;",
        "path p; p := (0,0) .. tension atleast 1 .. (10,10); draw p;",
        "def ... = .. tension atleast 1 .. enddef; path p; p := (0,0) ... (10,10); draw p;",
        "def ... = .. tension atleast 1 .. enddef; vardef f = (0,0) ... (10,10) enddef; path p; p := f; draw p;",
        "def ... = .. tension atleast 1 .. enddef; superness:=1/sqrt2; pair center,corner,outer_point; center=(0,10); corner=(10,0); outer_point=(5,5); vardef f = (0,0) ... superpull[superness[center,corner],outer_point] ... (10,10) enddef; superpull:=.5; path p; p := f; draw p;",
        "def ... = .. tension atleast 1 .. enddef; superness:=1/sqrt2; superpull:=.5; pair center,corner,outer_point; center=(0,10); corner=(10,0); outer_point=(5,5); vardef f = (0,0) ... superpull[superness[center,corner],outer_point] ... (10,10) enddef; vardef g = (10,10) ... (20,20) enddef; vardef s text t = forsuffixes e=l,r: path_.e:=t; endfor path_.l & path_.r enddef; path p; p := s f & g; draw p;",
        "let {{=begingroup; let }}=endgroup; def ... = .. tension atleast 1 .. enddef; superness:=1/sqrt2; superpull:=.5; vardef f@#(suffix $,$$)(expr sp) = pair center,corner,outer_point; center=(0,10); corner=(10,0); outer_point=(5,5); (0,0){corner-(0,0)} ... sp[superness[center,corner],outer_point] ... {corner}(10,10) enddef; path p; {{interim superness:=.7; p=f.l(3,4)(.5)}}; draw p;",
        "let {{=begingroup; let }}=endgroup; def ... = .. tension atleast 1 .. enddef; vardef z@#=(x@#,y@#) enddef; superness:=1/sqrt2; superpull:=.5; numeric x1l,y1l,x2l,y2l; x1l=0; y1l=0; x2l=10; y2l=10; vardef f(suffix $,$$)(expr sp) = pair center,corner,outer_point; center=(0,10); corner=(10,0); outer_point=(5,5); z$l{corner-z$l} ... sp[superness[center,corner],outer_point] ... {z$$l-corner}z$$l enddef; path p; {{interim superness:=.7; p=f(1,2)(.5)}}; draw p;",
        "let {{=begingroup; let }}=endgroup; def ... = .. tension atleast 1 .. enddef; def .... = .. tension atleast .9 .. enddef; def less_tense = save ...; let ...=.... enddef; path p; {{less_tense; p := (0,0) ... (10,10)}}; draw p;",
    ] {
        mf::読み込む(&format!(
            r#"beginchar("A", 2pt, 2pt, 0pt); {本体} endchar;"#
        ))
        .unwrap_or_else(|失敗| panic!("{本体}: {失敗}"));
    }
}

#[test]
#[ignore = "重い: CMR10の小文字12字形を600dpiで点描する（全件は cargo test -- --include-ignored）"]
fn CMの小文字の寸法がcmr10のtfmと一致する() {
    let 字形群 = cmr10の小文字の字形(&CMR10の小文字群);
    cmr10の寸法を確かめる(&字形群, &CMR10の小文字群);
}

#[test]
#[ignore = "重い: CMR10の小文字zを600dpiで点描する（全件は cargo test -- --include-ignored）"]
fn cmr10の小文字zの寸法がtfmと一致する() {
    // z_stem は mf.web では一つのシンボリックトークンで、z@# の接尾辞ではない。
    // 接尾辞の先頭が英字か `_` なら接尾辞にしない規則で、数値宣言の位置に
    // 展開キュー由来の begingroup が現れる停止を解いた（docs/mf.md）。
    // h〜y の評価には既知の `Missing `)'` 警告の回帰が残る
    // （implementation-checklist）ので、ここでは既知の警告だけを確かめる。
    let plain = std::str::from_utf8(include_bytes!("../upstream/knuth/lib/plain.mf")).unwrap();
    let (入力, mut 読み込み) = cmr10の入力と読み込み器(plain, Some("generate romanl"));
    let 字形群 =
        mf::必要な字形を読み込む(&入力, &mut 読み込み, ['z'].into_iter().collect()).unwrap();
    let 想定外: Vec<_> = mf::警告を取る()
        .into_iter()
        .filter(|警告| {
            !警告.説明.contains("Missing `)' has been inserted")
                && !警告.説明.contains("floor")
        })
        .collect();
    assert!(想定外.is_empty(), "想定外の警告: {想定外:?}");
    cmr10の寸法を確かめる(&字形群, &['z']);
}

#[test]
#[ignore = "重い: CMR10のソース全体を先頭から末尾まで評価する（全件は cargo test -- --include-ignored）"]
fn cmr10のソース全体を末尾まで評価する() {
    // cmr10.mf の既定の順（cmbase・roman と romanu〜comlig の全ドライバ）を
    // 字形を指定せずに一度に評価する。末尾まで届けば全字形が生成される。
    // 2026-12-11 時点の最初の停止は romanu の Y: z0=whatever[...]=whatever[...]
    // の連鎖の後、if y0>y2+cap_notch_cut が未確定の y0 を読む所（docs/mf.md）。
    // 先へ進んだらこの記録を更新し、末尾に達したら寸法の照合へ切り替える。
    let plain = std::str::from_utf8(include_bytes!("../upstream/knuth/lib/plain.mf")).unwrap();
    let (入力, mut 読み込み) = cmr10の入力と読み込み器(plain, None);
    match mf::読み込むと読み込み(&入力, &mut 読み込み) {
        Ok(字形群) => {
            let フォント = knutex::字幅::フォント::読み込む(
                "cmr10".into(),
                include_bytes!("../upstream/cm/cmr10.tfm"),
            )
            .unwrap();
            let 文字群: Vec<char> = (0..=255u32)
                .filter_map(char::from_u32)
                .filter(|文字| フォント.存在する(*文字))
                .collect();
            let 欠け: Vec<char> = 文字群
                .iter()
                .copied()
                .filter(|文字| !字形群.contains_key(文字))
                .collect();
            assert!(
                欠け.is_empty(),
                "cmr10.tfm にあって生成されない字形: {欠け:?}"
            );
            cmr10の寸法を確かめる(&字形群, &文字群);
        }
        Err(失敗) => {
            // Z を越えた先、romspu の経路でコロンの位置に右括弧が来て止まる。
            assert!(失敗.説明.contains("romspu"), "{失敗}");
            assert!(失敗.説明.contains("コロン"), "{失敗}");
        }
    }
}

#[test]
#[ignore = "重い: CMR10のZを600dpiで点描する（全件は cargo test -- --include-ignored）"]
fn cmr10のZの寸法がtfmと一致する() {
    // Z は z_stem を数値変数として宣言し、`top z1r --- cycle` の接続を
    // 右辺の tertiary 評価で読むことで生成できる（docs/mf.md）。
    let 字形群 = cmr10の字形(&['Z']);
    cmr10の寸法を確かめる(&字形群, &['Z']);
}

#[test]
fn messageとshowは文字列と数値を評価する() {
    // 出力は標準エラーへ。ここでは評価できること（エラーにならないこと）を確かめる。
    let 字形群 = mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
string s; s := "ab" & "cd";
message s & char 33;
show 1/2x;
show 3pt;
draw (0,0)--(1pt,0);
endchar;"#,
    );
    assert!(字形群.is_err(), "x は未定義なので show 1/2x は失敗するはず");
    mf::読み込む(
        r#"beginchar("A", 2pt, 2pt, 0pt);
string s; s := "ab" & "cd";
message s & char 33;
show 1/2*4;
show 3pt;
draw (0,0)--(1pt,0);
endchar;"#,
    )
    .unwrap();
}

#[test]
fn 保存ペンのpickupはcurrentbreadthを設定する() {
    // cmbaseのnumeric_pickup_と同じ形。posはcurrentbreadthをペン幅から引く。
    let (始点, _) = 操作後の線分(
        "numeric n, breadth_[], currentbreadth;
         pickup pencircle scaled 1pt; n := savepen; breadth_[n] := 3pt;
         pickup n;
         draw (currentbreadth,0)--(0,0);",
    );
    assert_eq!((始点.x, 始点.y), (3 * 65536, 0));
}

#[test]
fn 三本線は無限大の張力で曲線として扱う() {
    // plain.mf: def --- = .. tension infinity ..
    let 制御 = |本体: &str| {
        let (点, _) = 操作後の線分(&format!(
            "def ... = .. tension atleast 1 .. enddef; path p; p := (0,0){本体}(10,10); draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(0,0);"
        ));
        (点.x, 点.y)
    };
    let 直線 = 制御("--");
    let 曲線 = 制御("..");
    let 無限 = 制御("---");
    assert_ne!(無限, 直線);
    assert_ne!(無限, 曲線);
    // 張力が大きいほど制御点は端点に近づく。
    let 長さ = |(x, y): (i64, i64)| ((x * x + y * y) as f64).sqrt();
    assert!(長さ(無限) < 長さ(曲線));
}

#[test]
fn 交点時刻は直線との交点を正確に返す() {
    // 非対称な3次ベジェと垂直線。折れ線近似では時刻が数scaledずれる。
    let (点, _) = 操作後の線分(
        "path p,q; p:=(0,0)..controls (0,1pt) and (1pt,4pt)..(4pt,0); q:=(1.234pt,-1pt)--(1.234pt,5pt); numeric t; t=xpart(p intersectiontimes q); point a; a:=point t of p; draw a--a;",
    );
    // 直線のxは80871。点取得のscaled丸めで1単位以内に収まる。
    assert!((点.x - 80871).abs() <= 2, "{}", 点.x);
}

#[test]
fn 連鎖代入の符号は内側の変数に付く() {
    // plain.mf: right=-left=(1,0) なので left=(-1,0)、right=(1,0)。
    let (左, _) = 操作後の線分("pair right,left; right=-left=(1,0); draw (xpart left,0)--(0,0);");
    assert_eq!(左.x, -65536);
    let (右, _) = 操作後の線分("pair right,left; right=-left=(1,0); draw (xpart right,0)--(0,0);");
    assert_eq!(右.x, 65536);
}

#[test]
fn curlは点の左右で別に扱う() {
    // 参照値は本物のMETAFONTで
    // p := (0,0){curl 2}..(10,8)..(20,0); を show して得た。
    let (始点, 終点) = 操作後の線分(
        "path p; p := (0,0){curl 2}..(10,8)..(20,0);\n\
         draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)\n\
         -- (xpart precontrol 1 of p, ypart precontrol 1 of p);",
    );
    let 近い = |a: i64, b: f64| (a as f64 / 65536.0 - b).abs() < 0.001;
    assert!(近い(始点.x, -0.33739) && 近い(始点.y, 4.96425), "{始点:?}");
    assert!(近い(終点.x, 4.6173) && 近い(終点.y, 8.52046), "{終点:?}");
}

#[test]
fn tension_atleastは通常の張力と同じく読む() {
    // 境界三角形による縮小が起きない通常の経路では、at least は同じ張力。
    let 制御 = |本体: &str| {
        let (点, _) = 操作後の線分(&format!(
            "path p; p := (0,0){本体}(10,8)..(20,0); draw (xpart postcontrol 0 of p, ypart postcontrol 0 of p)--(0,0);"
        ));
        (点.x, 点.y)
    };
    assert_eq!(制御("..tension atleast 2.."), 制御("..tension 2.."));
}

#[test]
fn lengthは点ならベクトルの長さを返す() {
    // mf.web: length(pair) はそのベクトルの大きさ。経路なら区間数。
    let (始点, _) = 操作後の線分("draw (length((3pt,4pt)),0)--(0,0);");
    assert_eq!(始点.x, 5 * 65536);
    let (始点, _) = 操作後の線分("path p; p := (0,0)--(1pt,0)--(2pt,0); draw (length p,0)--(0,0);");
    assert_eq!(始点.x, 2 * 65536);
}

#[test]
fn 小文字で使う式の構文を読む() {
    // 点名の点は区切りとして無視する（mf.web の x.a1.r と x.a1r）。
    let (始点, _) = 操作後の線分("x.a1r:=3; draw (x.a1.r,0)--(0,0);");
    assert_eq!(始点.x, 3 * 65536);

    // not は真偽値 0/1。
    let (始点, _) = 操作後の線分("draw (not false, not true)--(0,0);");
    assert_eq!((始点.x, 始点.y), (65536, 0));

    // グループの値が点でも、続く接続を経路として読む。
    let (始点, 終点) = 操作後の線分(
        "path p; p := begingroup (1pt,2pt) endgroup..(2pt,3pt); draw p;",
    );
    assert_eq!((始点.x, 始点.y), (65536, 131072));
    assert_eq!((終点.x, 終点.y), (131072, 196608));

    // 経路を左辺にする二次演算子を値として評価する。
    let (点, _) = 操作後の線分(
        "secondarydef p apart q = ((xpart point 0 of p), (ypart point 0 of q)) enddef;
         path p,q; p:=(1pt,2pt)--(3pt,4pt); q:=(5pt,6pt)--(7pt,8pt);
         point a; a:=p apart q; draw a--a;",
    );
    assert_eq!((点.x, 点.y), (65536, 6 * 65536));

    // intersectiontimes は経路の二項演算として原始的に読む。
    let (点, _) = 操作後の線分(
        "path p,q; p:=(0,0)--(4pt,0); q:=(2pt,-1pt)--(2pt,1pt);
         point a; a:=(p intersectiontimes q); draw a--a;",
    );
    assert_eq!((点.x, 点.y), (32768, 32768));
}


#[test]
fn ペン変数を宣言してpickupできる() {
    // mf.web: pen 変数は値として代入でき、pickup は任意のペン式を受ける。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pen p; p := pencircle scaled 2pt;
pickup p;
draw (0,0)--(4pt,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 太さ, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(太さ, 2 * 65536);
}

#[test]
fn makepenは凸でない経路を原典どおり診断する() {
    // mf.web の make_pen は連続する同一点・右回り・360度を超える回転を拒む。
    for 経路 in [
        "(0,0)--(2pt,0)--(0,2pt)--(2pt,2pt)--cycle", // 自己交差
        "(0,0)--(0,2pt)--(2pt,0)--cycle",            // 右回り
        "(0,0)--(0,0)--(2pt,0)--cycle",              // 連続する同一点
    ] {
        let 入力 = format!(
            "beginchar(\"A\",10pt,10pt,0pt); pickup makepen({経路}); draw (0,0)--(1pt,0); endchar;"
        );
        assert!(mf::読み込む(&入力).is_err(), "{経路}");
    }
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pickup makepen((0,0)--(2pt,0)--(2pt,2pt)--(0,2pt)--cycle);
draw (0,0)--(1pt,0); endchar;"#;
    assert!(mf::読み込む(入力).is_ok());
}

#[test]
fn ピクチャの重みを累積して塗る() {
    // mf.web の ship_out は画素の累積重みが正なら黒くする。外側 +1 と
    // 内側 -1 の重なりは 0 になり、穴が開く。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p contour (0,0)--(6pt,0)--(6pt,6pt)--(0,6pt)--cycle withweight 1;
addto p contour (2pt,2pt)--(4pt,2pt)--(4pt,4pt)--(2pt,4pt)--cycle withweight -1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 1), "外側の輪");
    assert!(点描.画素を得る(5, 1), "外側の輪");
    assert!(!点描.画素を得る(3, 3), "内側の穴");
    assert!(!点描.画素を得る(8, 8), "外側の外");
}

#[test]
fn 同じ向きの重なりは重みの和で塗る() {
    // 偶数奇数規則なら重なりは白になるが、mf.web は重み 2 で黒にする。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p contour (0,0)--(4pt,0)--(4pt,4pt)--(0,4pt)--cycle withweight 1;
addto p contour (2pt,2pt)--(6pt,2pt)--(6pt,6pt)--(2pt,6pt)--cycle withweight 1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(3, 3), "重なりは黒");
    assert!(点描.画素を得る(1, 1), "一重の内側");
    assert!(点描.画素を得る(5, 5), "一重の内側");
}

#[test]
fn cullは画素の累積重みを正規化する() {
    // plain の cutoff と同じ形: keeping (2,2) で重み 2 を -1 に変え、
    // 既に描いた +1 の四角から内側をくり抜く。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
addto currentpicture contour (0,0)--(6pt,0)--(6pt,6pt)--(0,6pt)--cycle withweight 1;
picture p; p := nullpicture;
addto p contour (2pt,2pt)--(4pt,2pt)--(4pt,4pt)--(2pt,4pt)--cycle withweight 2;
cull p keeping (2,2) withweight -1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 1), "外側の輪");
    assert!(!点描.画素を得る(3, 3), "cull で -1 になった内側");
}

#[test]
fn addtoのdoublepathはペンでなぞった輪郭を加える() {
    // mf.web: doublepath は往復の経路をペンで太らせた包絡を塗る。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p doublepath (1pt,1pt)--(5pt,1pt)
  withpen pencircle scaled 2pt withweight 1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(2, 1), "線の芯");
    assert!(点描.画素を得る(4, 1), "線の芯");
    assert!(点描.画素を得る(3, 0), "半径1ptの広がり");
    assert!(!点描.画素を得る(3, 3), "ペンの外");
    assert!(!点描.画素を得る(7, 1), "端点の外");
}

#[test]
fn saveはピクチャとペンをグループ終了で戻す() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p contour (0,0)--(6pt,0)--(6pt,6pt)--(0,6pt)--cycle withweight 1;
pen q; q := pencircle scaled 1pt;
begingroup save p,q;
  p := nullpicture; q := pencircle scaled 3pt;
endgroup;
pickup q; draw (0,0)--(2pt,0);
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 太さ, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(太さ, 65536, "ペンは save 前の1ptへ戻る");
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 1), "ピクチャは save 前の四角へ戻る");
}

#[test]
fn totalweightは画素重みの和を返す() {
    // mf.web は totalweight の結果を unity 倍せずに scaled として返す。
    let (始点, _) = 操作後の線分(
        "picture p; p:=nullpicture;
         addto p contour (0,0)--(2pt,0)--(2pt,2pt)--(0,2pt)--cycle withweight 1;
         addto p contour (1pt,1pt)--(3pt,1pt)--(3pt,3pt)--(1pt,3pt)--cycle withweight 1;
         n:=totalweight p; draw (n,0)--(0,0);",
    );
    // 4画素 + 4画素（重なりは2重だが和は8）。
    assert_eq!(始点.x, 8);
}

#[test]
fn ペンの変換とmakepathを値として扱う() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pickup pencircle scaled 1pt;
pen q; q := currentpen scaled 2;
pickup q; draw (0,0)--(2pt,0);
path r; r := makepath makepen((0,0)--(2pt,0)--(0,2pt)--cycle);
n := length r;
draw (n,0)--(n,1pt);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 太さ, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(太さ, 2 * 65536, "scaled 2 でペン幅が2倍");
    let mf::図形::線分 { 始点, .. } = 字形群[&'A'].図形[1] else {
        panic!("線分が必要です")
    };
    assert_eq!(始点.x, 3 * 65536, "三角形の閉路は3区間");
}

#[test]
fn 標準のペンマクロをpickupできる() {
    let plain = include_str!("../upstream/knuth/lib/plain.mf");
    let 入力 = format!(
        r#"{plain}
beginchar("A",10pt,10pt,0pt);
pen q; q := pensquare scaled 2pt;
pickup q;
draw (0,0)--(4pt,0);
endchar;"#
    );
    let 字形群 = mf::読み込む(&入力).unwrap();
    let mf::図形::多角形 { 点群 } = &字形群[&'A'].図形[0] else {
        panic!("多角形が必要です: {:?}", 字形群[&'A'].図形);
    };
    // 2pt 角の四角ペン。線の上下に 1pt ずつ広がる。
    assert_eq!(点群.iter().map(|p| p.y).max(), Some(65536));
    assert_eq!(点群.iter().map(|p| p.y).min(), Some(-65536));
}

#[test]
fn 輪郭ペンのfilldrawはペン形の包絡を塗る() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pickup makepen((-1pt,-1pt)--(1pt,-1pt)--(1pt,1pt)--(-1pt,1pt)--cycle);
filldraw (2pt,2pt)--(6pt,2pt)--(6pt,6pt)--(2pt,6pt)--cycle;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 1), "ペン幅だけ外へ広がる");
    assert!(点描.画素を得る(5, 5), "内側");
    assert!(!点描.画素を得る(0, 0), "ペンの外");
}

#[test]
fn ピクチャをshiftedしてから足す() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p contour (0,0)--(2pt,0)--(2pt,2pt)--(0,2pt)--cycle withweight 1;
addto currentpicture also p shifted (4pt,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(!点描.画素を得る(1, 1), "移動前の位置は空");
    assert!(点描.画素を得る(5, 1), "移動後の位置");
}

#[test]
fn 時計回りのcontourは重みの符号を反転する() {
    // mf.web の turning_check: null pen で turning number が負なら cur_wt を反転。
    let 入力 = r#"beginchar("A",6pt,6pt,0pt);
picture p; p := nullpicture;
addto p contour (0,0)--(0,4pt)--(4pt,4pt)--(4pt,0)--cycle withweight 1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(2, 2), "時計回りでも内側は黒");
}

#[test]
fn ペン配列を宣言してpickupできる() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pen p[]; p[1] := pencircle scaled 2pt;
pickup p[1];
draw (0,0)--(4pt,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 太さ, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(太さ, 2 * 65536);
}

#[test]
fn 等式の未使用の名前は暗黙の乗算で未知数として作る() {
    // mf.web の find_variable は等式に現れた未使用の名前を数値型の未知数として
    // 作る（初期値0）。INIMF の `.inimf.=.0.` と次行の `inimf;` は
    // `inimf = 0 inimf` になる。
    let (a, _) = 操作後の線分("inimf = 0\ninimf; draw (inimf,0)--(1,0);");
    assert_eq!(a.x, 0);
    // 暗黙に作った未知数は後続の等式で確定し、他の未知数へ伝わる。
    let (a, _) = 操作後の線分("a = 2 b; b = 1; draw (a,0)--(0,0);");
    assert_eq!(a.x, 2 * 65536);
    // 代入 `:=` の右辺は従来どおり既知の値を要求する。
    assert!(
        mf::読み込む(r#"beginchar("A", 2pt, 2pt, 0pt); n := q; endchar;"#).is_err()
    );
}

#[test]
fn シンボリックトークンの連続は一つの変数名へ連結する() {
    // mf.web は同じ文字クラスの連続を一つのシンボリックトークンにまとめ、
    // 変数走査は tag トークンを接尾辞として連結する。TRAP の INIMF 4行目
    // （`<< == >> ...`）はこの規則で一つの変数名になる。`++` の右辺が
    // 文字列のとき、mf.web の bad_binary は右辺を返して続行する。
    mf::警告を捨てる();
    mf::inimfとして読み込む(
        r#"<< == >> ::: || `` '' -- !! ?? ## && @@ $$ [[ ]] {{ }} . (( 5.5.5 )) ++ "..";"#,
    )
    .unwrap();
    let 警告群 = mf::警告を取る();
    assert_eq!(警告群.len(), 1, "{警告群:?}");
    assert!(警告群[0].説明.contains("bad_binary"), "{警告群:?}");
    // 短い入力でも、未定義の名前は find_variable で未知数になり、
    // 右辺の文字列へ bad_binary の回復を適用する。
    mf::警告を捨てる();
    mf::inimfとして読み込む(r#"x ++ "abc";"#).unwrap();
    let 警告群 = mf::警告を取る();
    assert!(
        警告群.iter().any(|警告| 警告.説明.contains("bad_binary")),
        "{警告群:?}"
    );
}

#[test]
fn 変数走査の未定義の名前はfind_variableで未知数として作る() {
    // mf.web の scan_primary は tag トークンの変数を find_variable で作り、
    // 値を null（未確定）のままにする。文の値は捨てられるので裸の変数参照は
    // 誤りにならない。
    let (a, _) = 操作後の線分("x; x := 1; draw (x,0)--(0,0);");
    assert_eq!(a.x, 65536);
    // 等式に現れた名前も同時に作られ、後の等式で確定する。
    let (a, _) = 操作後の線分("x + y = 1; x = 2; draw (y,0)--(0,0);");
    assert_eq!(a.x, -65536);
    // グループ内で save した変数は、グループ終了で元の（未定義の）意味へ戻る。
    let (a, _) = 操作後の線分(
        "x; begingroup save x; x := 1; endgroup x := 3; draw (x,0)--(0,0);",
    );
    assert_eq!(a.x, 3 * 65536);
    // 代入 `:=` の右辺はこの段では従来どおり既知の値を要求する。mf.web の
    // do_assignment は未知数なら等式にするが、依存値の代入は後の段に残す。
    assert!(mf::読み込む(r#"beginchar("A", 2pt, 2pt, 0pt); n := q; endchar;"#).is_err());
}

#[test]
fn 行末の点をまたいで接尾辞を連結する() {
    // mf.web は点を読み捨てて次のトークンを続けて読むので、行末の点の後も
    // 次行の接尾辞が同じ変数名へ連結する（`p.` 改行 `1` は `p1`）。
    let (a, _) = 操作後の線分("x.\n1 := 3pt; n := x 1; draw (n,0)--(0,0);");
    assert_eq!(a.x, 3 * 65536);
    let (a, _) = 操作後の線分("p.a1 := 2pt; n := p a1; draw (n,0)--(0,0);");
    assert_eq!(a.x, 2 * 65536);
}

#[test]
fn 等式の右辺の数値関数は未知数にしない() {
    let (a, _) = 操作後の線分("x = sqrt 4; draw (x,0)--(0,0);");
    assert_eq!(a.x, 2 * 65536);
}

#[test]
fn 多角形ペンのfilldrawはペン幅だけ外へ広がる() {
    // 2pt 角の四角ペンで 4pt 四方の四角を塗ると、[1pt,7pt] 四方になる。
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
pickup makepen((-1pt,-1pt)--(1pt,-1pt)--(1pt,1pt)--(-1pt,1pt)--cycle);
filldraw (2pt,2pt)--(6pt,2pt)--(6pt,6pt)--(2pt,6pt)--cycle;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 1), "ペン幅だけ外へ広がる");
    assert!(点描.画素を得る(6, 6), "反対側の角");
    assert!(点描.画素を得る(3, 3), "内側");
    assert!(!点描.画素を得る(7, 7), "ペンの外");
    assert!(!点描.画素を得る(0, 3), "左の外");
}

#[test]
fn 多角形ペンのdoublepathは帯を塗る() {
    let 入力 = r#"beginchar("A",10pt,10pt,0pt);
picture p; p := nullpicture;
addto p doublepath (2pt,2pt)--(8pt,2pt)
  withpen makepen((-1pt,-1pt)--(1pt,-1pt)--(1pt,1pt)--(-1pt,1pt)--cycle)
  withweight 1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(5, 1), "線の下側の帯");
    assert!(点描.画素を得る(5, 2), "線の芯と上側の帯");
    assert!(!点描.画素を得る(5, 3), "帯の外");
    assert!(!点描.画素を得る(5, 5), "帯の外");
    assert!(!点描.画素を得る(9, 2), "端点の外");
}

#[test]
fn 多角形ペンの閉じたdoublepathは帯を塗る() {
    // mf.web は閉じた doublepath を経路とその逆の二重の閉路にして
    // fill_envelope へ掛ける。外側と内側の包絡が帯を作り、中心は抜ける。
    let 入力 = r#"beginchar("A",12pt,12pt,0pt);
picture p; p := nullpicture;
addto p doublepath (2pt,2pt)--(8pt,2pt)--(8pt,8pt)--(2pt,8pt)--cycle
  withpen makepen((-1pt,-1pt)--(1pt,-1pt)--(1pt,1pt)--(-1pt,1pt)--cycle)
  withweight 1;
addto currentpicture also p;
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let 点描 = mf::点描する(&字形群[&'A'], 72).unwrap();
    assert!(点描.画素を得る(1, 5), "外側の帯");
    assert!(点描.画素を得る(2, 5), "内側の帯");
    assert!(!点描.画素を得る(5, 5), "中心は帯でない");
    assert!(!点描.画素を得る(5, 0), "下の外");
    assert!(!点描.画素を得る(5, 10), "上の外");
}

#[test]
fn 楕円ペンはHobbyの多角形で軸に接する() {
    // make_ellipse の多角形は楕円の (±r,0)・(0,±r) を境界に含む。
    let (始点, 終点) = 操作後の線分(
        r#"
pen a; a := pencircle scaled 2pt xscaled 4 yscaled 2;
path q; q := makepath a;
numeric mx, my; mx := 0; my := 0;
for i = 0 upto length q - 1:
  if xpart point i of q > mx: mx := xpart point i of q; fi
  if ypart point i of q > my: my := ypart point i of q; fi
endfor
pickup pencircle scaled .1pt;
draw (mx,0) -- (0,my);
"#,
    );
    assert_eq!(始点.x, 4 * 65536, "長径8ptの半長径");
    assert_eq!(終点.y, 2 * 65536, "短径4ptの半短径");
}

#[test]
fn 直径1画素の円ペンは菱形になる() {
    // mf.web: 直径1の円は内接する菱形として表される。1画素=1ptのモードで
    // 座標の換算を恒等にし、菱形の頂点を直接見る。
    let 入力 = r#"mode_def p=pixels_per_inch:=72.27; enddef; mode:=p; mode_setup;
beginchar("A",4pt#,4pt#,0pt);
pickup pencircle scaled 1 rotated 30;
path q; q := makepath currentpen;
n := length q;
point a; a := point 0 of q;
pickup pencircle scaled .1pt;
draw a -- (n,0);
endchar;"#;
    let 字形群 = mf::読み込む(入力).unwrap();
    let mf::図形::線分 { 始点, 終点, .. } = 字形群[&'A'].図形[0] else {
        panic!("線分が必要です")
    };
    assert_eq!(終点.x, 4 * 65536, "菱形は4頂点");
    assert_eq!(始点, mf::点 { x: 0, y: -32768 }, "半径半画素の頂点");
}
