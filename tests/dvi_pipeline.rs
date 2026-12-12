//! Independent decoding of the emitted DVI subset. No encoder helpers/constants.
mod support;
use knutex::{処理, 出力};
use std::collections::BTreeMap;

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
fn 組版する(s: &str) -> 処理::文書 {
    処理::組版する(s, |_| Ok(CM.to_vec())).unwrap()
}

struct 読取器<'a> {
    data: &'a [u8],
    pos: usize,
}
impl 読取器<'_> {
    fn 一バイト(&mut self) -> u8 {
        let b = self.data[self.pos];
        self.pos += 1;
        b
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let v = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        v
    }
    fn 整数(&mut self) -> i32 {
        i32::from_be_bytes(self.bytes(4).try_into().unwrap())
    }
    fn 短整数(&mut self) -> u16 {
        u16::from_be_bytes(self.bytes(2).try_into().unwrap())
    }
    fn 符号なし(&mut self, n: usize) -> u32 {
        self.bytes(n)
            .into_iter()
            .fold(0_u32, |集計, 値| (集計 << 8) | u32::from(値))
    }
    fn 符号付き(&mut self, n: usize) -> i32 {
        let mut 値 = self
            .bytes(n)
            .into_iter()
            .fold(0_i64, |集計, 値| (集計 << 8) | i64::from(値));
        let 幅 = 8 * n as u32;
        if 値 & (1_i64 << (幅 - 1)) != 0 {
            値 -= 1_i64 << 幅;
        }
        値 as i32
    }
    fn 字体(&mut self, 命令: u8) -> (u32, Vec<u8>) {
        let id = self.符号なし(usize::from(命令 - 242));
        let mut fields = self.bytes(12);
        let area = usize::from(self.一バイト());
        let len = usize::from(self.一バイト());
        fields.extend(self.bytes(area + len));
        (id, fields)
    }
}

struct 読戻し結果 {
    chars: Vec<(u32, u8)>,
    /// 移動命令のopcodeと実効移動量（右も下も正の向き）。
    moves: Vec<(u8, i32)>,
    罫群: Vec<(i32, i32)>,
    定義群: Vec<u32>,
    ページ群: u16,
    高さ: i32,
    幅: i32,
    stack: u16,
    /// 実際に出たpushの数（取り消されたpushは数えない）。
    プッシュ: u16,
}

fn 読み戻す(bytes: &[u8]) -> 読戻し結果 {
    let mut r = 読取器 {
        data: bytes,
        pos: 0,
    };
    assert_eq!(r.bytes(2), [247, 2]);
    let conversion = r.bytes(12);
    assert_eq!(
        i32::from_be_bytes(conversion[0..4].try_into().unwrap()),
        25_400_000
    );
    assert_eq!(
        i32::from_be_bytes(conversion[4..8].try_into().unwrap()),
        473_628_672
    );
    assert_eq!(
        i32::from_be_bytes(conversion[8..12].try_into().unwrap()),
        1000
    );
    let len = usize::from(r.一バイト());
    r.bytes(len);
    let mut 字体群 = BTreeMap::new();
    let mut chars = Vec::new();
    let mut moves = Vec::new();
    let mut 罫群 = Vec::new();
    let mut 定義群 = Vec::new();
    let mut last_bop = -1;
    let mut ページ群 = 0;
    let mut inside = false;
    let mut selected = None;
    let mut stack = 0_u16;
    let mut max_stack = 0;
    let mut プッシュ = 0_u16;
    let mut w = 0_i32;
    let mut x = 0_i32;
    let mut y = 0_i32;
    let mut z = 0_i32;
    let mut 保存 = Vec::new();
    loop {
        let location = r.pos as i32;
        let op = r.一バイト();
        match op {
            c @ 0..=127 => {
                assert!(inside);
                chars.push((selected.unwrap(), c));
            }
            128..=131 => {
                assert!(inside);
                let c = r.符号なし(usize::from(op - 127)) as u8;
                chars.push((selected.unwrap(), c));
            }
            132 | 137 => {
                assert!(inside);
                罫群.push((r.整数(), r.整数()));
            }
            133..=136 => {
                assert!(inside);
                let c = r.符号なし(usize::from(op - 132)) as u8;
                chars.push((selected.unwrap(), c));
            }
            138 => {}
            139 => {
                assert!(!inside);
                assert_eq!(stack, 0);
                for _ in 0..10 {
                    assert_eq!(r.整数(), 0);
                }
                assert_eq!(r.整数(), last_bop);
                last_bop = location;
                ページ群 += 1;
                inside = true;
                selected = None;
                w = 0;
                x = 0;
                y = 0;
                z = 0;
            }
            140 => {
                assert!(inside);
                assert_eq!(stack, 0);
                inside = false;
            }
            141 => {
                assert!(inside);
                stack += 1;
                プッシュ += 1;
                max_stack = max_stack.max(stack);
                保存.push((w, x, y, z));
            }
            142 => {
                assert!(stack > 0);
                stack -= 1;
                let (前w, 前x, 前y, 前z) = 保存.pop().unwrap();
                w = 前w;
                x = 前x;
                y = 前y;
                z = 前z;
            }
            op @ 143..=170 => {
                assert!(inside);
                match op {
                    143..=146 => moves.push((op, r.符号付き(usize::from(op - 142)))),
                    147 => moves.push((op, w)),
                    148..=151 => {
                        w = r.符号付き(usize::from(op - 147));
                        moves.push((op, w));
                    }
                    152 => moves.push((op, x)),
                    153..=156 => {
                        x = r.符号付き(usize::from(op - 152));
                        moves.push((op, x));
                    }
                    157..=160 => moves.push((op, r.符号付き(usize::from(op - 156)))),
                    161 => moves.push((op, y)),
                    162..=165 => {
                        y = r.符号付き(usize::from(op - 161));
                        moves.push((op, y));
                    }
                    166 => moves.push((op, z)),
                    167..=170 => {
                        z = r.符号付き(usize::from(op - 166));
                        moves.push((op, z));
                    }
                    _ => unreachable!(),
                }
            }
            171..=234 => {
                let f = u32::from(op - 171);
                assert!(字体群.contains_key(&f));
                selected = Some(f);
            }
            235..=238 => {
                let f = r.符号なし(usize::from(op - 234));
                assert!(字体群.contains_key(&f));
                selected = Some(f);
            }
            243..=246 => {
                let (id, fields) = r.字体(op);
                assert!(字体群.insert(id, fields).is_none());
                定義群.push(id);
            }
            248 => {
                assert!(!inside);
                assert_eq!(r.整数(), last_bop);
                assert_eq!(r.bytes(12), conversion);
                let 高さ = r.整数();
                let 幅 = r.整数();
                let 記録スタック = r.短整数();
                // 原典のmax_pushは取り消したpushも数えるので、実際以上であり得る。
                assert!(記録スタック >= max_stack);
                let count = r.短整数();
                assert_eq!(count, ページ群);
                let mut post_fonts = BTreeMap::new();
                while (243..=246).contains(&r.data[r.pos]) {
                    let op = r.一バイト();
                    let (id, fields) = r.字体(op);
                    assert!(post_fonts.insert(id, fields).is_none());
                }
                assert_eq!(post_fonts, 字体群);
                assert_eq!(r.一バイト(), 249);
                assert_eq!(r.整数(), location);
                assert_eq!(r.一バイト(), 2);
                let padding = &bytes[r.pos..];
                assert!(padding.len() >= 4 && padding.iter().all(|&b| b == 223));
                assert_eq!(bytes.len() % 4, 0);
                return 読戻し結果 {
                    chars,
                    moves,
                    罫群,
                    定義群,
                    ページ群: count,
                    高さ,
                    幅,
                    stack: 記録スタック,
                    プッシュ,
                };
            }
            op => panic!("unexpected DVI opcode {op} at {location}"),
        }
    }
}

#[test]
fn 字体のカーンと空白とページ寸法を読み戻す() {
    let doc = 組版する(r"\font\a=cmr10\a\shipout\hbox{AV H}\end");
    let bytes = 出力::版面を書き出す(&doc).unwrap();
    let s = 読み戻す(&bytes);
    assert_eq!(s.chars, [(0, b'A'), (0, b'V'), (0, b'H')]);
    // カーンはAとVの間にあり、空白はVとHの間にある。
    assert_eq!(s.moves, [(159, 447828), (145, -72819), (145, 218453)]);
    // A=491521, V=491521, H=491521; kern=-72819; space=218453 sp.
    assert_eq!(s.幅, 3 * 491521 - 72819 + 218453);
    assert_eq!(s.高さ, 447828);
    assert_eq!(s.ページ群, 1);
    assert_eq!(s.stack, 0);
    assert_eq!(s.定義群, [0]);
    assert_eq!(
        bytes,
        出力::版面を書き出す(&組版する(r"\font\a=cmr10\a\shipout\hbox{AV H}\end")).unwrap()
    );
}

#[test]
fn 同じ移動はwとyを再利用し違う移動はxとzへ切り替える() {
    let s = 読み戻す(
        &出力::版面を書き出す(&組版する(r"\font\a=cmr10\a\shipout\hbox{HH H H}\end")).unwrap(),
    );
    assert_eq!(
        s.moves,
        [
            (159, 447828),
            (150, 218453), // 直前のright3をw3へ書き換え
            (147, 218453), // w0
        ]
    );

    let s = 読み戻す(
        &出力::版面を書き出す(&組版する(
            r"\shipout\hbox{\kern 100pt\vrule width 1pt height 1pt\kern 200pt\vrule width 1pt height 1pt\kern 200pt\vrule width 1pt height 1pt\kern 100pt\vrule width 1pt height 1pt}\end",
        ))
        .unwrap(),
    );
    let moves: Vec<i32> = s.moves.iter().map(|&(_, n)| n).collect();
    assert_eq!(
        moves,
        [6_553_600, 65_536, 13_107_200, 13_107_200, 6_553_600]
    );
    // 先のright3はx3、次のright4はw4へ書き換わり、w0とx0が続く。
    let opcodes: Vec<u8> = s.moves.iter().map(|&(op, _)| op).collect();
    assert_eq!(opcodes, [155, 159, 151, 147, 152]);
    assert_eq!(s.罫群.len(), 4);

    let s = 読み戻す(
        &出力::版面を書き出す(&組版する(
            r"\shipout\vbox{\hrule height 1pt width 10pt\kern 100pt\hrule height 1pt width 10pt\kern 100pt\hrule height 1pt width 10pt}\end",
        ))
        .unwrap(),
    );
    assert_eq!(
        s.moves,
        [
            (159, 65_536),
            (164, 6_619_136), // 直前のdown3をy3へ書き換え（100pt+1pt）
            (161, 6_619_136), // y0
        ]
    );
}

#[test]
fn 入れ子の字体復元と出力の選択状態を区別する() {
    let doc = 組版する(
        r"\font\a=cmr10\a\shipout\hbox{H\hbox{\font\b=cmr10\b H}H}\shipout\hbox{H}\end",
    );
    let s = 読み戻す(&出力::版面を書き出す(&doc).unwrap());
    assert_eq!(s.chars, [(0, b'H'), (1, b'H'), (0, b'H'), (0, b'H')]);
    assert_eq!(s.moves, [(159, 447828), (145, 491521), (159, 447828)]);
    assert_eq!(s.ページ群, 2);
    assert_eq!(s.stack, 1);
    assert_eq!(s.幅, 3 * 491521);
    assert!(処理::組版する(r"\shipout\hbox{\font\b=cmr10}\b\end", |_| Ok(CM.to_vec())).is_err());
}

#[test]
fn 空の罫は描かないが幅は位置へ残す() {
    let s = 読み戻す(
        &出力::版面を書き出す(&組版する(
            r"\font\a=cmr10\a\shipout\hbox{\vrule height 0pt width 5pt H}\end",
        ))
        .unwrap(),
    );
    assert_eq!(s.chars, [(0, b'H')]);
    assert!(s.罫群.is_empty());
    // 空の罫は描かないが、hpackが数えた幅5ptは位置へ残る。
    assert_eq!(s.moves, [(145, 5 * 65536), (159, 447828)]);
}

#[test]
fn 未対応構文を近似せず診断する() {
    for source in [
        r"\count0=\toks1\end",
        r"\shipout\hbox{H}\end",
        r"\font\a=cmr10\a\shipout\hbox{日本語}\end",
        r"\shipout\hbox{",
        r"\shipout\hbox{}",
        r"\font\a=cmr10\a\shipout\hbox{$H$}\end",
        r"\font\font=cmr10\end",
    ] {
        let error = 処理::組版する(source, |_| Ok(CM.to_vec())).unwrap_err();
        assert!(error.位置.is_some(), "{source}: {error}");
    }
    let source = format!(
        "\\shipout\\hbox{{{}{}}}\\end",
        "{".repeat(70),
        "}".repeat(70)
    );
    assert!(処理::組版する(&source, |_| Ok(CM.to_vec())).is_err());
}

#[test]
fn 合字の置換後字形と寸法を書き出す() {
    let doc = 組版する(r"\font\a=cmr10\a\shipout\hbox{ff fi fl ffi ffl -- --- `` ''}\end");
    let s = 読み戻す(&出力::版面を書き出す(&doc).unwrap());
    let glyphs = [11_u8, 12, 13, 14, 15, 123, 124, 92, 34];
    assert_eq!(s.chars, glyphs.map(|c| (0, c)));
    let widths: i32 = glyphs
        .iter()
        .map(|&c| doc.字体群[0].字形寸法を得る(char::from(c)).unwrap().幅)
        .sum();
    assert_eq!(s.幅, widths + 8 * 218453);
    assert_eq!(s.高さ, 455111);
    assert_eq!(s.moves.iter().filter(|&&(_, n)| n == 218453).count(), 8);
}

#[test]
fn マクロ経由でも直接入力と同じ版面を書き出す() {
    let 文書 = 処理::組版する(include_str!("../examples/macros.tex"), |_| Ok(CM.to_vec())).unwrap();
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    let 対照 = 組版する(r"\font\tenrm=cmr10\tenrm\shipout\hbox{office office}\end");
    assert_eq!(バイト列, 出力::版面を書き出す(&対照).unwrap());
    let 読戻し = 読み戻す(&バイト列);
    assert_eq!(
        読戻し.chars,
        [
            (0, b'o'),
            (0, 14),
            (0, b'c'),
            (0, b'e'),
            (0, b'o'),
            (0, 14),
            (0, b'c'),
            (0, b'e')
        ]
    );
    assert_eq!(読戻し.ページ群, 1);
    assert!(!文書.展開記録.is_empty());
}

#[test]
fn 合字元と切れ目と直後のカーンを保持する() {
    use knutex::処理::ノード;
    let source = r"\font\a=cmr10\a\shipout\hbox{office}\end";
    let doc = 組版する(source);
    let ノード::合字 { 字形, .. } = &doc.ページ群[0].節群[1] else {
        panic!("missing ffi ligature");
    };
    let start = source.find("office").unwrap();
    assert_eq!(字形.文字, 14);
    assert_eq!(
        字形
            .元文字列
            .iter()
            .map(|s| (s.文字, s.位置))
            .collect::<Vec<_>>(),
        [('f', start + 1), ('f', start + 2), ('i', start + 3)]
    );
    for body in [
        r"f{}i",
        r"f\relax i",
        r"f\hbox{}i",
        r"f\a i",
        r"f\noboundary i",
    ] {
        let doc = 組版する(&format!(r"\font\a=cmr10\a\shipout\hbox{{{body}}}\end"));
        assert_eq!(
            読み戻す(&出力::版面を書き出す(&doc).unwrap()).chars,
            [(0, b'f'), (0, b'i')],
            "{body}"
        );
    }
    let doc = 組版する(r"\font\a=cmr10\a\shipout\hbox{ff!}\end");
    let s = 読み戻す(&出力::版面を書き出す(&doc).unwrap());
    assert_eq!(s.chars, [(0, 11), (0, b'!')]);
    assert!(s.moves.iter().any(|&(_, n)| n == 50973));
    assert_eq!(s.幅, 382295 + 50973 + 182045);
}

#[test]
fn 境界のカーンだけを書き出し仮想字形は出さない() {
    for (body, expected_moves, expected_width) in [
        ("A", vec![(144, -16384), (159, 32768)], 32768),
        (r"\noboundary A\noboundary", vec![(159, 32768)], 65536),
    ] {
        let doc = 処理::組版する(
            &format!(r"\font\a=fixture\a\shipout\hbox{{{body}}}\end"),
            |_| {
                Ok(support::試験字体を作る(
                    &[(b'A', 2)],
                    &[
                        [255, 255, 0, 0],
                        [128, b'A', 128, 0],
                        [128, 255, 128, 0],
                        [255, 0, 0, 1],
                    ],
                ))
            },
        )
        .unwrap();
        let s = 読み戻す(&出力::版面を書き出す(&doc).unwrap());
        assert_eq!(s.chars, [(0, b'A')]);
        assert_eq!(s.moves, expected_moves);
        assert_eq!(s.幅, expected_width);
    }
}

#[test]
fn 中身が出力を出さない箱はpushとpopを取り消す() {
    let s = 読み戻す(
        &出力::版面を書き出す(&組版する(
            r"\font\a=cmr10\a\shipout\hbox{\hbox{\penalty0}H}\end",
        ))
        .unwrap(),
    );
    assert_eq!(s.chars, [(0, b'H')]);
    assert_eq!(s.プッシュ, 0);
    // 原典のmax_pushは取り消す前の深さを記録する。
    assert_eq!(s.stack, 1);
}

#[test]
fn 外部組版環境なしで動作し失敗時に既存出力を保持する() {
    let root = std::env::temp_dir().join(format!("knutex-test-{}", std::process::id()));
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::write(root.join("fonts/cmr10.tfm"), CM).unwrap();
    std::fs::write(
        root.join("input.tex"),
        include_str!("../examples/hello.tex"),
    )
    .unwrap();
    let 実行する = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_knutex"))
            .current_dir(&root)
            .env_clear()
            .env("PATH", "")
            .args(["--font-dir", "fonts", "-o", "page.dvi", "input.tex"])
            .output()
            .unwrap()
    };
    let output = 実行する();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let 出力 = std::fs::read(root.join("page.dvi")).unwrap();
    assert_eq!(読み戻す(&出力).ページ群, 1);
    std::fs::write(root.join("input.tex"), "\\undefinedcs\\end").unwrap();
    let output = 実行する();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("input.tex:1:1:"));
    assert_eq!(std::fs::read(root.join("page.dvi")).unwrap(), 出力);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn 倍率はdviの前文に書く() {
    // tex.web の ship_out: prepare_mag の後 dvi_four(mag) を前文へ書く。
    let bytes = 出力::版面を書き出す(&組版する(r"\mag=2000 \shipout\hbox{}\end")).unwrap();
    assert_eq!(&bytes[..2], &[247, 2]);
    assert_eq!(
        i32::from_be_bytes(bytes[10..14].try_into().unwrap()),
        2000
    );
}
