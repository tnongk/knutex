//! `\immediate` と `\openout`・`\write`・`\closeout` の最小移植。
use knutex::{
    処理,
    書き出し::{ディレクトリ, 書き出し先, 記録},
};

fn 組版する(入力: &str, 書き出し: &mut dyn 書き出し先) -> 処理::文書 {
    処理::組版して書き出す(入力, |_| panic!("この入力は字体を使わない"), 書き出し).unwrap()
}

fn 記録へ組む(入力: &str) -> 記録 {
    let mut 記録 = 記録::default();
    組版する(入力, &mut 記録);
    記録
}

#[test]
fn 即時は直ちに書き保留はshipoutと終了で書く() {
    let 記録 = 記録へ組む(r"\write16{A}\immediate\write16{B}\shipout\hbox{}\write16{C}\end");
    assert_eq!(記録.取る(16), "BAC");
}

#[test]
fn 即時は書き出し命令以外を入力へ戻す() {
    let 記録 = 記録へ組む(
        r"\immediate\def\x{A}\immediate\relax\shipout\hbox{\immediate}\immediate\immediate\write16{\x}\end",
    );
    assert_eq!(記録.取る(16), "A");
}

#[test]
fn 書き出し本文は保存時に展開せず実行時に展開する() {
    let 記録 = 記録へ組む(
        r"\def\x{AB}\immediate\write16{\x C}\def\x{Z}\shipout\hbox{}\write16{\x}\end",
    );
    assert_eq!(記録.取る(16), "ABCZ");
}

#[test]
fn 非マクロの制御綴は名前を書く() {
    let 記録 = 記録へ組む(r"\immediate\write16{a\relax b}\shipout\hbox{}\end");
    assert_eq!(記録.取る(16), "a\\relaxb");
}

#[test]
fn 開いていないファイル流れは端末へ回す() {
    let 記録 = 記録へ組む(r"\shipout\hbox{}\immediate\write5{Z}\end");
    assert_eq!(記録.取る(17), "Z");
    assert_eq!(記録.取る(5), "");
}

#[test]
fn 出力を開いて書いて閉じる() {
    let 記録 = 記録へ組む(
        r"\immediate\openout3=note\immediate\write3{Hello}\immediate\write3{ world}\immediate\closeout3\shipout\hbox{}\end",
    );
    assert_eq!(記録.開いた, vec![(3, "note.tex".to_owned())]);
    assert_eq!(記録.取る(3), "Hello world");
    assert_eq!(記録.閉じた, vec![3]);
}

#[test]
fn 出力ファイルをディレクトリへ書く() {
    let 根 = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("tex-writes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&根);
    let mut 先 = ディレクトリ::新規(&根);
    組版する(
        r"\immediate\openout10=tripos\immediate\write10{first}\immediate\write10{ second}\immediate\closeout10\shipout\hbox{}\end",
        &mut 先,
    );
    assert_eq!(
        std::fs::read_to_string(根.join("tripos.tex")).unwrap(),
        "first second"
    );
    assert_eq!(先.記録().取る(10), "first second");
    std::fs::remove_dir_all(&根).unwrap();
}

#[test]
fn 不正な出力名と流れ番号を拒む() {
    let mut 先 = ディレクトリ::新規(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("tex-writes-invalid"),
    );
    let 失敗 =
        処理::組版して書き出す(r"\immediate\openout1=../escape", |_| panic!(), &mut 先)
            .unwrap_err();
    assert!(失敗.説明.contains("直下"), "{}", 失敗.説明);

    let mut 記録 = 記録::default();
    let 失敗 =
        処理::組版して書き出す(r"\immediate\openout16=x", |_| panic!(), &mut 記録).unwrap_err();
    assert!(失敗.説明.contains("0から15"), "{}", 失敗.説明);

    let 失敗 =
        処理::組版して書き出す(r"\immediate\write16 x", |_| panic!(), &mut 記録).unwrap_err();
    assert!(失敗.説明.contains("開始グループ"), "{}", 失敗.説明);
}
