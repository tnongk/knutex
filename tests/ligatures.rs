mod support;
use knutex::{
    処理,
    合字::{self, 元文字, 組版要素},
    字幅::{TFM命令, フォント},
};

fn 字体(programs: &[(u8, u8)], steps: &[[u8; 4]]) -> フォント {
    フォント::読み込む("fixture".into(), &support::試験字体を作る(programs, steps)).unwrap()
}
fn 合字を組む(f: &フォント, text: &str, left: bool, right: bool) -> Vec<組版要素> {
    let input: Vec<_> = text
        .char_indices()
        .map(|(位置, 文字)| 元文字 {
            文字,
            位置,
            展開元: None,
        })
        .collect();
    合字::合字を組む(f, &input, left, right).unwrap()
}
fn 字形列(items: &[組版要素]) -> Vec<u8> {
    items
        .iter()
        .filter_map(|i| match i {
            組版要素::字形(g) => Some(g.文字),
            _ => None,
        })
        .collect()
}

#[test]
fn 八命令の文字保持とカーソル前進を区別する() {
    // Additional A+X and X+B rules distinguish stay/pass-one/pass-two.
    for (op, expected) in [
        (0, "X"),
        (1, "Z"),
        (2, "Y"),
        (3, "YB"),
        (5, "XB"),
        (6, "AX"),
        (7, "AZ"),
        (11, "AXB"),
        (4, "X"),
        (127, "X"),
    ] {
        let f = 字体(
            &[(b'A', 0), (b'X', 2)],
            &[
                [0, b'B', op, b'X'],
                [128, b'X', 0, b'Y'],
                [128, b'B', 0, b'Z'],
            ],
        );
        let output = 合字を組む(&f, "AB", true, true);
        assert_eq!(字形列(&output), expected.as_bytes(), "operation {op}");
        let sources: String = output
            .iter()
            .flat_map(|item| match item {
                組版要素::字形(g) => g.元文字列.iter().map(|s| s.文字).collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(sources, "AB", "operation {op}: consumed originals");
    }
}

#[test]
fn 対照字体の合字を再処理する() {
    let f = フォント::読み込む("cmr10".into(), include_bytes!("../upstream/cm/cmr10.tfm")).unwrap();
    for (input, expected) in [
        ("ff", vec![11]),
        ("fi", vec![12]),
        ("fl", vec![13]),
        ("ffi", vec![14]),
        ("ffl", vec![15]),
        ("office", vec![b'o', 14, b'c', b'e']),
        ("--", vec![123]),
        ("---", vec![124]),
        ("``", vec![92]),
        ("''", vec![34]),
    ] {
        let output = 合字を組む(&f, input, true, true);
        assert_eq!(字形列(&output), expected, "{input}");
        let sources: String = output
            .iter()
            .flat_map(|i| match i {
                組版要素::字形(g) => g.元文字列.iter().map(|c| c.文字).collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(sources, input);
    }
}

#[test]
fn 仮想字形を出さず境界の合字を連鎖させる() {
    let f = 字体(
        &[(b'X', 2)],
        &[
            [255, 255, 0, 0],
            [128, b'A', 0, b'X'],
            [128, 255, 0, b'Y'],
            [255, 0, 0, 1],
        ],
    );
    let output = 合字を組む(&f, "A", true, true);
    assert_eq!(字形列(&output), b"Y");
    let 組版要素::字形(g) = &output[0] else {
        panic!();
    };
    assert_eq!(
        g.元文字列,
        [元文字 {
            文字: 'A',
            位置: 0,
            展開元: None
        }]
    );
    assert!(g.左境界 && g.右境界);
    assert!(合字を組む(&f, "", true, true).is_empty());
    // Missing literal 255 cannot accidentally match the phantom boundary.
    assert_eq!(f.命令を得る(Some(b'X'), Some(255)).unwrap(), None);
    assert_eq!(
        f.命令を得る(Some(b'X'), None).unwrap(),
        Some(TFM命令::合字 {
            operation: 0,
            replacement: b'Y'
        })
    );
}

#[test]
fn 消費した右境界を再生成しない() {
    let f = 字体(
        &[(b'A', 1), (b'X', 2)],
        &[[255, 255, 0, 0], [128, 255, 2, b'X'], [128, 255, 0, b'Y']],
    );
    let output = 合字を組む(&f, "A", true, true);
    assert_eq!(字形列(&output), b"AX"); // not AY: op2 consumed the right boundary
    let 組版要素::字形(g) = &output[1] else {
        panic!();
    };
    assert!(g.右境界 && g.元文字列.is_empty());
}

#[test]
fn 境界コードと同じ実在文字も処理する() {
    let f = 字体(&[(b'A', 1)], &[[255, b'B', 0, 0], [128, b'B', 0, b'X']]);
    assert_eq!(字形列(&合字を組む(&f, "A", true, true)), b"X");
    assert_eq!(字形列(&合字を組む(&f, "AB", true, true)), b"X");
}

fn 境界カーン字体() -> Vec<u8> {
    support::試験字体を作る(
        &[(b'A', 2)],
        &[
            [255, 255, 0, 0],
            [128, b'A', 128, 0],
            [128, 255, 128, 0],
            [255, 0, 0, 1],
        ],
    )
}

#[test]
fn 両側境界のカーンと抑制() {
    let f = フォント::読み込む("fixture".into(), &境界カーン字体()).unwrap();
    for (left, right) in [(true, true), (false, true), (true, false), (false, false)] {
        let output = 合字を組む(&f, "A", left, right);
        assert_eq!(字形列(&output), b"A");
        assert_eq!(output.len(), 1 + usize::from(left) + usize::from(right));
        if left {
            assert_eq!(output[0], 組版要素::カーン(-16384));
        }
        if right {
            assert_eq!(output[output.len() - 1], 組版要素::カーン(-16384));
        }
    }
    for (body, 幅) in [
        ("A", 32768),
        (r"\noboundary A", 49152),
        (r"A\noboundary", 49152),
        (r"\noboundary A\noboundary", 65536),
        (r"\def\nb{\noboundary}\nb A\nb", 65536),
        (r"A\relax A", 65536),
        (r"{A}A", 65536),
        (r"\noboundary {A}", 32768),
    ] {
        let doc = 処理::組版する(
            &format!(r"\font\a=fixture\a\shipout\hbox{{{body}}}\end"),
            |_| Ok(境界カーン字体()),
        )
        .unwrap();
        assert_eq!(doc.ページ群[0].幅, 幅, "{body}");
    }
}

#[test]
fn 再開命令は文字の入口だけで解釈する() {
    let f = 字体(&[(b'A', 0)], &[[129, 0, 0, 1], [128, b'B', 0, b'X']]);
    assert_eq!(字形列(&合字を組む(&f, "AB", true, true)), b"X");
    let f = 字体(
        &[(b'A', 0)],
        &[[255, 255, 0, 1], [128, b'B', 0, b'X'], [255, 0, 0, 0]],
    );
    // Left label points directly at a halt, not a restart to instruction 1.
    assert_eq!(字形列(&合字を組む(&f, "B", true, true)), b"B");
}

#[test]
fn 不正プログラムと無限書換えを診断する() {
    for steps in [
        vec![[0, b'B', 0, b'X']],
        vec![[128, b'B', 0, 64]],
        vec![[128, 255, 0, b'X']],
        vec![[129, 0, 0, 2]],
    ] {
        assert!(
            フォント::読み込む(
                "bad".into(),
                &support::試験字体を作る(&[(b'A', 0)], &steps)
            )
            .is_err()
        );
    }
    let mut bytes = support::試験字体を作る(&[(b'A', 0)], &[[128, b'B', 0, b'X']]);
    bytes[(8 + usize::from(b'X' - b'A')) * 4] = 0; // in-range replacement, absent glyph
    assert!(フォント::読み込む("bad".into(), &bytes).is_err());
    let f = 字体(&[(b'A', 0)], &[[128, b'B', 1, b'A']]); // A+B -> A+B, forever
    let input = [
        元文字 {
            文字: 'A',
            位置: 17,
            展開元: None,
        },
        元文字 {
            文字: 'B',
            位置: 18,
            展開元: None,
        },
    ];
    let err = 合字::合字を組む(&f, &input, true, true).unwrap_err();
    assert!(err.説明.contains("budget"));
    assert_eq!(err.位置, Some(17));
}
