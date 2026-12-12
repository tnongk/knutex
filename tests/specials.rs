//! `\special` の走査と DVI の xxx 出力を tex.web §53 の規則から確かめる。
//!
//! 原典は `\special{...}` を `scan_toks(false,true)` で展開しながら読み、
//! whatsit ノードとして現在のリストへ付ける。shipout 時に `special_out` が
//! `show_token_list` の表記を xxx1（256 バイト未満）か xxx4 で出す。
use knutex::{
    処理,
    出力,
    形式::形式,
    字幅::フォント,
    版面,
};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");

fn 組版する(入力: &str) -> 処理::文書 {
    処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap()
}

fn 読み込む(バイト列: &[u8]) -> 版面::文書 {
    版面::読み込む(バイト列, |定義| {
        Ok(フォント::読み込む(定義.名前.clone(), CM).unwrap())
    })
    .unwrap()
}

fn 読む(入力: &str) -> 版面::文書 {
    読み込む(&出力::版面を書き出す(&組版する(入力)).unwrap())
}

fn 特別群(入力: &str) -> Vec<Vec<u8>> {
    読む(入力).ページ群[0].特別群.clone()
}

#[test]
fn 特別はxxx命令として箱の位置に出る() {
    assert_eq!(
        特別群(r"\shipout\hbox{\special{abc}}\end"),
        vec![b"abc".to_vec()]
    );
    // 空の内容も長さ0のxxx1になる。
    assert_eq!(
        特別群(r"\shipout\hbox{\special{}}\end"),
        vec![Vec::<u8>::new()]
    );
}

#[test]
fn 特別の内容は走査時に展開する() {
    // tex.web の scan_toks(false,true) は \xdef・\mark と同じくマクロを展開する。
    assert_eq!(
        特別群(r"\def\x{AB}\shipout\hbox{\special{[\x]}}\end"),
        vec![b"[AB]".to_vec()]
    );
    // 空の組はトークン列に残る（原典の scan_toks は外側の組だけを外す）。
    // 制御語の直後の空白は字句で読み飛ばされる。
    assert_eq!(
        特別群(r"\def\x{AB}\shipout\hbox{\special{\x{} C}}\end"),
        vec![b"AB{} C".to_vec()]
    );
    assert_eq!(
        特別群(r"\count0=123 \shipout\hbox{\special{\the\count0}}\end"),
        vec![b"123".to_vec()]
    );
}

#[test]
fn 入れ子の組は内容に残り外側だけを外す() {
    assert_eq!(
        特別群(r"\shipout\hbox{\special{a{b}c}}\end"),
        vec![b"a{b}c".to_vec()]
    );
}

#[test]
fn 制御綴は退避文字と名前で書く() {
    // print_cs: 退避文字、名前、制御語の後の空白。
    assert_eq!(
        特別群(r"\shipout\hbox{\special{\relax}}\end"),
        vec![b"\\relax ".to_vec()]
    );
    assert_eq!(
        特別群(r"\escapechar=64 \shipout\hbox{\special{\relax}}\end"),
        vec![b"@relax ".to_vec()]
    );
}

#[test]
fn 即時の特別は特別と同じくリストへ入る() {
    // tex.web の \immediate は cur_chr<=close_node（openout・write・closeout）
    // のときだけ再帰する。special_node は対象外なので入力を戻して通常処理。
    assert_eq!(
        特別群(r"\shipout\hbox{\immediate\special{abc}}\end"),
        vec![b"abc".to_vec()]
    );
}

#[test]
fn 特別は文字の位置を動かさない() {
    let 文書 = 読む(r"\font\a=cmr10\a\shipout\hbox{A\immediate\special{abc}B}\end");
    let ページ = &文書.ページ群[0];
    assert_eq!(ページ.特別群, vec![b"abc".to_vec()]);
    let 位置: Vec<i32> = ページ.文字群.iter().map(|文字| 文字.位置.x).collect();
    let Aの幅 = ページ.文字群[0].幅;
    assert_eq!(位置, vec![0, Aの幅]);
}

#[test]
fn 数式の特別もmlistを通って出る() {
    let 文書 = 読む(r"\shipout\hbox{$\special{abc}$}\end");
    assert_eq!(文書.ページ群[0].特別群, vec![b"abc".to_vec()]);
}

#[test]
fn 主垂直リストの特別は空のページでも捨てない() {
    // 最初の \shipout の後の特別は、\end の残余で組む次のページへ入る。
    let 文書 = 読む(r"\shipout\hbox{}\special{abc}\end");
    assert_eq!(文書.ページ群.len(), 2);
    assert_eq!(文書.ページ群[1].特別群, vec![b"abc".to_vec()]);
}

/// bop の直後の最初の xxx 命令の（opcode、長さ、内容）。
fn 最初のxxx(入力: &str) -> (u8, usize, Vec<u8>) {
    let バイト列 = 出力::版面を書き出す(&組版する(入力)).unwrap();
    let bop = バイト列.iter().position(|&b| b == 139).unwrap();
    // bop は opcode 1 バイト + カウンタ 10×4 + 前ページ 4 バイト。
    let mut 位置 = bop + 45;
    let 命令 = バイト列[位置];
    位置 += 1;
    let 長さ欄 = match 命令 {
        239..=242 => usize::from(命令 - 238),
        _ => panic!("xxx命令ではありません: {命令}"),
    };
    let mut 長さ = 0_usize;
    for _ in 0..長さ欄 {
        長さ = (長さ << 8) | usize::from(バイト列[位置]);
        位置 += 1;
    }
    (命令, 長さ, バイト列[位置..位置 + 長さ].to_vec())
}

#[test]
fn 長さの境界でxxx1とxxx4を選ぶ() {
    // special_out: cur_length<256 なら xxx1、それ以上は xxx4。
    for (長さ, 命令) in [(0, 239), (255, 239), (256, 242), (300, 242)] {
        let 内容 = "x".repeat(長さ);
        let 入力 = format!(r"\shipout\hbox{{\special{{{内容}}}}}\end");
        let (出た命令, 出た長さ, 出た内容) = 最初のxxx(&入力);
        assert_eq!(出た命令, 命令, "長さ{長さ}");
        assert_eq!(出た長さ, 長さ);
        assert_eq!(出た内容, 内容.into_bytes());
    }
}

#[test]
fn 形式に保存した特別を読み戻す() {
    let (_, 形式) = 処理::初期化する(r"\setbox0=\hbox{\special{abc}}\dump", |_| {
        Ok(CM.to_vec())
    })
    .unwrap();
    let 形式 = 形式::バイト列から(&形式.unwrap().バイト列へ().unwrap()).unwrap();
    let 文書 = 処理::形式から組版する(&形式, r"\shipout\box0\end", |_| {
        panic!("字体は形式に含まれている")
    })
    .unwrap();
    let バイト列 = 出力::版面を書き出す(&文書).unwrap();
    assert_eq!(
        読み込む(&バイト列).ページ群[0].特別群,
        vec![b"abc".to_vec()]
    );
}

#[test]
fn 展開抑制した制御綴はそのまま書く() {
    assert_eq!(
        特別群(r"\def\x{AB}\shipout\hbox{\special{[\noexpand\x]}}\end"),
        vec![b"[\\x ]".to_vec()]
    );
}

#[test]
fn 有効文字は退避文字を付けずに書く() {
    // print_cs: active character は eqtb の active_base 側なので生の文字を出す。
    assert_eq!(
        特別群(r"\catcode`\@=13 \shipout\hbox{\special{[\noexpand@]}}\end"),
        vec![b"[@]".to_vec()]
    );
}

#[test]
fn 八ビットの文字はそのままのバイトで出る() {
    // special_out の selector=new_string は改行文字の置換をしない。
    // TRIP の \special{^^80\the\prevdepth} と同じく 128 がそのまま入る。
    assert_eq!(
        特別群(r"\shipout\hbox{\special{^^80}}\end"),
        vec![vec![128_u8]]
    );
}
