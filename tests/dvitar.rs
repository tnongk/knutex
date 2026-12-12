//! dvitarの作成・検証を、外部の字体検索なしで往復させる。
use knutex::{処理, 出力, 束, 格納};
use std::{collections::BTreeMap, path::PathBuf};

const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
const SOURCE: &str = "\\font\\tenrm=cmr10\\tenrm\\shipout\\hbox{AV H}\\end";

fn 文書を作る() -> 処理::文書 {
    処理::組版する(SOURCE, |_| Ok(CM.to_vec())).unwrap()
}

fn 字形ソース() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (
            "cmr10.mf".to_owned(),
            include_bytes!("../upstream/cm/mf/cmr10.mf").to_vec(),
        ),
        (
            "plain.mf".to_owned(),
            include_bytes!("../upstream/knuth/lib/plain.mf").to_vec(),
        ),
    ])
}

fn 完全な束を作る() -> Vec<u8> {
    束::作る(&文書を作る(), SOURCE, &字形ソース(), 束::設定::default()).unwrap()
}

#[test]
fn mf資産とtfmと生成条件をひとつのtarに収める() {
    let バイト列 = 完全な束を作る();
    assert_eq!(バイト列, 完全な束を作る());
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    assert!(読込.欠落.is_empty());
    assert_eq!(読込.目録["completeness"]["complete"], true);
    assert_eq!(読込.目録["render"]["lookup"], "archive-only");
    assert_eq!(
        読込.目録["implementation"],
        serde_json::json!({"mf_interpreter": false, "pdf_writer": false})
    );
    let ファイル = 格納::読む(&バイト列).unwrap();
    assert!(ファイル.contains_key("document.dvi"));
    assert_eq!(ファイル["source.tex"], SOURCE.as_bytes());
    assert_eq!(
        ファイル["fonts/mf/cmr10.mf"],
        include_bytes!("../upstream/cm/mf/cmr10.mf")
    );
    assert_eq!(
        ファイル["fonts/mf/plain.mf"],
        include_bytes!("../upstream/knuth/lib/plain.mf")
    );
    let tfm = 読込.目録["fonts"][0]["tfm"].as_str().unwrap();
    assert_eq!(ファイル[tfm], CM);
    assert_eq!(
        出力::版面を書き出す(&文書を作る()).unwrap(),
        ファイル["document.dvi"]
    );
}

#[test]
fn at寸法の字体も目録の大きさで読み戻す() {
    let 入力 = "\\font\\tenrm=cmr10 at 5pt\\tenrm\\shipout\\hbox{AV}\\end";
    let 文書 = 処理::組版する(入力, |_| Ok(CM.to_vec())).unwrap();
    let バイト列 = 束::作る(&文書, 入力, &字形ソース(), 束::設定::default()).unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    let 字体 = &読込.目録["fonts"][0];
    assert_eq!(字体["design_size_sp"], 10 * 65536);
    assert_eq!(字体["size_sp"], 5 * 65536);
}

#[test]
fn 字形不足は失敗し作業用だけ欠落を明記する() {
    let 空 = BTreeMap::new();
    let 失敗 = 束::作る(&文書を作る(), SOURCE, &空, 束::設定::default()).unwrap_err();
    assert!(失敗.説明.contains("fonts/mf/cmr10.mf"), "{失敗}");
    assert!(失敗.説明.contains("--allow-missing-mf"), "{失敗}");

    let 設定 = 束::設定 {
        解像度: 300,
        欠落を許す: true,
    };
    let バイト列 = 束::作る(&文書を作る(), SOURCE, &空, 設定).unwrap();
    let 読込 = 束::検証して読む(&バイト列).unwrap();
    assert_eq!(読込.欠落, ["fonts/mf/cmr10.mf", "fonts/mf/plain.mf"]);
    assert_eq!(読込.目録["completeness"]["complete"], false);
    assert_eq!(読込.目録["render"]["dpi"], 300);
    assert_eq!(読込.目録["fonts"][0]["available"], false);
}

#[test]
fn 改竄された資産と目録を拒む() {
    let バイト列 = 完全な束を作る();
    let 位置 = バイト列
        .windows(b"document.dvi".len())
        .position(|窓| 窓 == b"document.dvi")
        .unwrap();
    let mut 改竄 = バイト列;
    改竄[位置 + 512] ^= 1;
    let 失敗 = 束::検証して読む(&改竄).unwrap_err();
    assert!(失敗.説明.contains("ハッシュまたは長さ"), "{失敗}");
}

#[test]
fn cliで作成と検証を行い欠落を区別する() {
    let ルート = std::env::temp_dir().join(format!("knutex-dvitar-{}", std::process::id()));
    std::fs::create_dir_all(&ルート).unwrap();
    std::fs::write(ルート.join("input.tex"), SOURCE).unwrap();
    let 原本 = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let 字体 = 原本.join("upstream/cm");
    let cm_mf = 原本.join("upstream/cm/mf");
    let plain = 原本.join("upstream/knuth/lib");
    let 実行 = |引数: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_knutex"))
            .current_dir(&ルート)
            .env_clear()
            .env("PATH", "")
            .args(引数)
            .output()
            .unwrap()
    };

    let 作成 = 実行(&[
        "--dvitar",
        "page.dvitar.gz",
        "--font-dir",
        字体.to_str().unwrap(),
        "--mf-dir",
        cm_mf.to_str().unwrap(),
        "--mf-dir",
        plain.to_str().unwrap(),
        "input.tex",
    ]);
    assert!(
        作成.status.success(),
        "{}",
        String::from_utf8_lossy(&作成.stderr)
    );
    assert!(String::from_utf8_lossy(&作成.stdout).contains("完全"));
    let 圧縮 = std::fs::read(ルート.join("page.dvitar.gz")).unwrap();
    assert!(圧縮.starts_with(&[0x1f, 0x8b]));
    assert!(束::検証して読む(&圧縮[..圧縮.len() - 1]).is_err());
    let 検証 = 実行(&["--verify-dvitar", "page.dvitar.gz"]);
    assert!(
        検証.status.success(),
        "{}",
        String::from_utf8_lossy(&検証.stderr)
    );
    let 表示 = String::from_utf8_lossy(&検証.stdout);
    assert!(表示.contains("完全") && 表示.contains("字体1件"), "{表示}");
    let 検査 = 実行(&["--inspect-dvitar", "page.dvitar.gz"]);
    assert!(
        検査.status.success(),
        "{}",
        String::from_utf8_lossy(&検査.stderr)
    );
    let 表示 = String::from_utf8_lossy(&検査.stdout);
    assert!(
        表示.contains("ページ 0") && 表示.contains("'A'") && 表示.contains("x=0"),
        "{表示}"
    );
    let pdf出力 = 実行(&["--pdf-dvitar", "page.dvitar.gz", "-o", "page.pdf"]);
    assert!(
        pdf出力.status.success(),
        "{}",
        String::from_utf8_lossy(&pdf出力.stderr)
    );
    assert!(String::from_utf8_lossy(&pdf出力.stdout).contains("仮字形"));
    let pdf = std::fs::read(ルート.join("page.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with("%PDF-1.7") && pdf.contains("/Subtype /Type3"));

    let 不足 = 実行(&[
        "--dvitar",
        "missing.dvitar",
        "--font-dir",
        字体.to_str().unwrap(),
        "input.tex",
    ]);
    assert!(!不足.status.success());
    assert!(String::from_utf8_lossy(&不足.stderr).contains("MF資産"));

    let 作業用 = 実行(&[
        "--dvitar",
        "working.dvitar",
        "--font-dir",
        字体.to_str().unwrap(),
        "--allow-missing-mf",
        "input.tex",
    ]);
    assert!(
        作業用.status.success(),
        "{}",
        String::from_utf8_lossy(&作業用.stderr)
    );
    assert!(String::from_utf8_lossy(&作業用.stderr).contains("fonts/mf/cmr10.mf"));
    let 検証 = 実行(&["--verify-dvitar", "working.dvitar"]);
    assert!(検証.status.success());
    let 表示 = String::from_utf8_lossy(&検証.stdout);
    assert!(
        表示.contains("作業用") && 表示.contains("欠落2件"),
        "{表示}"
    );

    std::fs::remove_dir_all(&ルート).unwrap();
}
