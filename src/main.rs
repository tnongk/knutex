use knutex::{pdf, エラー, 処理, 出力, 束, 結果, gf};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Default)]
struct 引数 {
    入力: Option<PathBuf>,
    dvi出力: Option<PathBuf>,
    dvitar出力: Option<PathBuf>,
    検証対象: Option<PathBuf>,
    調べる対象: Option<PathBuf>,
    pdf対象: Option<PathBuf>,
    mfpdf対象: Option<PathBuf>,
    gf対象: Option<PathBuf>,
    字体ディレクトリ: Option<PathBuf>,
    mfディレクトリ群: Vec<PathBuf>,
    解像度: u32,
    欠落を許す: bool,
}

fn 使い方を表示する() {
    println!(
        "使い方:\n  knutex [--font-dir DIR] [-o OUTPUT.dvi] INPUT.tex\n  knutex --dvitar OUTPUT.dvitar.gz [--font-dir DIR] [--mf-dir DIR]... [--dpi N] [--allow-missing-mf] INPUT.tex\n  knutex --verify-dvitar BUNDLE.dvitar.gz\n  knutex --inspect-dvitar BUNDLE.dvitar.gz\n  knutex --pdf-dvitar BUNDLE.dvitar.gz [-o OUTPUT.pdf]\n  knutex --pdf-mf-dvitar BUNDLE.dvitar.gz [-o OUTPUT.pdf]\n  knutex --gf-dvitar BUNDLE.dvitar.gz [-o OUTPUT.gf]\n\n明示的な\\shipout\\hboxとTeXマクロの部分集合。字体の既定ディレクトリは入力ファイルの所在。\ndvitarはDVI・TFM・MF字形ソース・生成条件を一つのtarにまとめる。出力名の末尾が.gzならgzipで圧縮する。--mf-dirは複数指定でき、\n各ディレクトリ直下の.mfファイルをすべて同梱する。字形ソースが不足する場合、通常は失敗し、\n--allow-missing-mfを付けたときだけ欠落を明記した作業用の束を作る。\n詳細はdocs/minimal-tex.mdとdocs/dvitar.mdを参照。"
    );
}

fn 引数を読む() -> 結果<Option<引数>> {
    let mut 結果 = 引数 {
        解像度: 600,
        ..引数::default()
    };
    let mut 引数列 = env::args_os().skip(1);
    while let Some(引数) = 引数列.next() {
        let 名前 = 引数.to_string_lossy();
        match 名前.as_ref() {
            "--help" | "-h" => {
                使い方を表示する();
                return Ok(None);
            }
            "--allow-missing-mf" => 結果.欠落を許す = true,
            "-o" | "--font-dir" | "--dvitar" | "--verify-dvitar" | "--inspect-dvitar"
            | "--pdf-dvitar" | "--pdf-mf-dvitar" | "--gf-dvitar" | "--mf-dir" | "--dpi" => {
                let 値 = 引数列
                    .next()
                    .ok_or_else(|| エラー::新規("オプションの値がありません"))?;
                match 名前.as_ref() {
                    "-o" => 結果.dvi出力 = Some(PathBuf::from(値)),
                    "--font-dir" => 結果.字体ディレクトリ = Some(PathBuf::from(値)),
                    "--dvitar" => {
                        if 結果.dvitar出力.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規("--dvitarは一度だけ指定できます"));
                        }
                    }
                    "--verify-dvitar" => {
                        if 結果.検証対象.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規("--verify-dvitarは一度だけ指定できます"));
                        }
                    }
                    "--inspect-dvitar" => {
                        if 結果.調べる対象.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規(
                                "--inspect-dvitarは一度だけ指定できます",
                            ));
                        }
                    }
                    "--pdf-dvitar" => {
                        if 結果.pdf対象.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規("--pdf-dvitarは一度だけ指定できます"));
                        }
                    }
                    "--pdf-mf-dvitar" => {
                        if 結果.mfpdf対象.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規("--pdf-mf-dvitarは一度だけ指定できます"));
                        }
                    }
                    "--gf-dvitar" => {
                        if 結果.gf対象.replace(PathBuf::from(値)).is_some() {
                            return Err(エラー::新規("--gf-dvitarは一度だけ指定できます"));
                        }
                    }
                    "--mf-dir" => 結果.mfディレクトリ群.push(PathBuf::from(値)),
                    "--dpi" => {
                        let 文字列 = 値
                            .to_str()
                            .ok_or_else(|| エラー::新規("--dpiの値がUTF-8ではありません"))?;
                        結果.解像度 = 文字列.parse().map_err(|_| {
                            エラー::新規("--dpiには正の整数を指定してください")
                        })?;
                    }
                    _ => unreachable!(),
                }
            }
            _ if 名前.starts_with('-') || 結果.入力.is_some() => {
                return Err(エラー::新規(
                    "不明な引数です。--helpを参照してください",
                ));
            }
            _ => 結果.入力 = Some(PathBuf::from(引数)),
        }
    }
    Ok(Some(結果))
}

fn 入力と出力が同じ(入力先: &Path, 出力先: &Path) -> bool {
    出力先.canonicalize().ok() == 入力先.canonicalize().ok() && 入力先.exists()
}

fn 入力を読む(入力先: &Path) -> 結果<String> {
    fs::read_to_string(入力先)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 入力先.display())))
}

/// \show・\showthe・\message などの診断を標準エラーへ出す。
/// 原典の端末（とログ）への表示に相当し、組版の結果には影響しない。
fn 診断を表示する(文書: &処理::文書) {
    for 診断 in &文書.診断 {
        eprint!("{}", 診断.内容);
        if 診断.改行 {
            eprintln!();
        }
    }
}

fn 組版する(
    入力先: &Path, 入力: &str, 字体ディレクトリ: &Path
) -> 結果<処理::文書> {
    処理::組版する(入力, |名前| {
        let ファイル = 字体ディレクトリ.join(format!("{名前}.tfm"));
        fs::read(&ファイル)
            .map_err(|失敗| エラー::新規(format!("{}: {失敗}", ファイル.display())))
    })
    .map_err(|失敗| {
        if let Some(位置) = 失敗.位置 {
            let 直前 = &入力[..位置];
            let 行 = 直前.bytes().filter(|&値| 値 == b'\n').count() + 1;
            let 列 = 直前.rsplit('\n').next().unwrap().chars().count() + 1;
            エラー::新規(format!("{}:{行}:{列}: {}", 入力先.display(), 失敗.説明))
        } else {
            失敗
        }
    })
}

/// 各ディレクトリ直下の.mfをbasenameで集める。同名で内容が異なる場合は曖昧さを残さず失敗する。
fn mf資産を集める(ディレクトリ群: &[PathBuf]) -> 結果<BTreeMap<String, Vec<u8>>> {
    let mut 資産 = BTreeMap::new();
    for ディレクトリ in ディレクトリ群 {
        let 一覧 = fs::read_dir(ディレクトリ)
            .map_err(|失敗| エラー::新規(format!("{}: {失敗}", ディレクトリ.display())))?;
        for 項目 in 一覧 {
            let 項目 = 項目
                .map_err(|失敗| エラー::新規(format!("{}: {失敗}", ディレクトリ.display())))?;
            let 経路 = 項目.path();
            if 経路.extension().and_then(|値| 値.to_str()) != Some("mf") {
                continue;
            }
            let 名前 = 経路
                .file_name()
                .and_then(|値| 値.to_str())
                .ok_or_else(|| {
                    エラー::新規(format!("MF資産名がUTF-8ではありません: {}", 経路.display()))
                })?
                .to_owned();
            let 本文 = fs::read(&経路)
                .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 経路.display())))?;
            match 資産.get(&名前) {
                Some(以前) if 以前 != &本文 => {
                    return Err(エラー::新規(format!(
                        "同名で内容の異なるMF資産があります: {名前}"
                    )));
                }
                Some(_) => {}
                None => {
                    資産.insert(名前, 本文);
                }
            }
        }
    }
    Ok(資産)
}

fn dviを書き出す(引数: 引数) -> 結果<()> {
    let 入力先 = 引数
        .入力
        .ok_or_else(|| エラー::新規("入力ファイルがありません。--helpを参照してください"))?;
    let 出力先 = 引数.dvi出力.unwrap_or_else(|| 入力先.with_extension("dvi"));
    if 入力と出力が同じ(&入力先, &出力先) {
        return Err(エラー::新規(
            "入力と出力には異なるファイルを指定してください",
        ));
    }
    let 字体ディレクトリ = 引数
        .字体ディレクトリ
        .unwrap_or_else(|| 入力先.parent().unwrap().to_path_buf());
    let 入力 = 入力を読む(&入力先)?;
    let 文書 = 組版する(&入力先, &入力, &字体ディレクトリ)?;
    診断を表示する(&文書);
    let バイト列 = 出力::版面を書き出す(&文書)?;
    // 組版の成功後に初めて出力先を開く。
    fs::write(&出力先, &バイト列)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 出力先.display())))?;
    println!(
        "{}（{}ページ、{}バイト）",
        出力先.display(),
        文書.ページ群.len(),
        バイト列.len()
    );
    Ok(())
}

fn dvitarを書き出す(引数: 引数) -> 結果<()> {
    let 入力先 = 引数
        .入力
        .ok_or_else(|| エラー::新規("入力ファイルがありません。--helpを参照してください"))?;
    let 出力先 = 引数
        .dvitar出力
        .ok_or_else(|| エラー::新規("内部エラー: dvitarの出力先がありません"))?;
    if 引数.dvi出力.is_some() {
        return Err(エラー::新規("-oと--dvitarは同時に指定できません"));
    }
    if 入力と出力が同じ(&入力先, &出力先) {
        return Err(エラー::新規(
            "入力と出力には異なるファイルを指定してください",
        ));
    }
    let 字体ディレクトリ = 引数
        .字体ディレクトリ
        .unwrap_or_else(|| 入力先.parent().unwrap().to_path_buf());
    let 入力 = 入力を読む(&入力先)?;
    let 文書 = 組版する(&入力先, &入力, &字体ディレクトリ)?;
    診断を表示する(&文書);
    let 字形ソース = mf資産を集める(&引数.mfディレクトリ群)?;
    let バイト列 = 束::作る(
        &文書,
        &入力,
        &字形ソース,
        束::設定 {
            解像度: 引数.解像度,
            欠落を許す: 引数.欠落を許す,
        },
    )?;
    let バイト列 = if 出力先.extension().is_some_and(|拡張子| 拡張子 == "gz") {
        束::gzipで圧縮する(&バイト列)?
    } else {
        バイト列
    };
    let 読込 = 束::検証して読む(&バイト列)?;
    let 版面 = 束::版面を読む(&読込)?;
    fs::write(&出力先, &バイト列)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 出力先.display())))?;
    println!(
        "{}（{}ページ、{}バイト、{}）",
        出力先.display(),
        文書.ページ群.len(),
        バイト列.len(),
        if 読込.欠落.is_empty() {
            "完全".to_owned()
        } else {
            format!("作業用・欠落{}件", 読込.欠落.len())
        }
    );
    if !読込.欠落.is_empty() {
        eprintln!("警告: 字形ソースが不足しています: {}", 読込.欠落.join(", "));
    }
    eprintln!(
        "版面: {}ページ、{}文字",
        版面.ページ群.len(),
        版面
            .ページ群
            .iter()
            .map(|ページ| ページ.文字群.len())
            .sum::<usize>()
    );
    Ok(())
}

fn dvitarを検証する(引数: 引数) -> 結果<()> {
    if 引数.入力.is_some()
        || 引数.dvi出力.is_some()
        || 引数.dvitar出力.is_some()
        || 引数.調べる対象.is_some()
        || 引数.pdf対象.is_some()
        || 引数.mfpdf対象.is_some()
    {
        return Err(エラー::新規("--verify-dvitarは単独で指定してください"));
    }
    let 対象 = 引数
        .検証対象
        .ok_or_else(|| エラー::新規("内部エラー: 検証対象がありません"))?;
    let バイト列 =
        fs::read(&対象).map_err(|失敗| エラー::新規(format!("{}: {失敗}", 対象.display())))?;
    let 読込 = 束::検証して読む(&バイト列)?;
    let 版面 = 束::版面を読む(&読込)?;
    let 文字数: usize = 版面.ページ群.iter().map(|ページ| ページ.文字群.len()).sum();
    let 資産数 = 読込.目録["assets"].as_object().map_or(0, |値| 値.len());
    let 字体数 = 読込.目録["fonts"].as_array().map_or(0, |値| 値.len());
    if 読込.欠落.is_empty() {
        println!(
            "{}: 完全（資産{}件、字体{}件、{}ページ、{}文字、{}バイト）",
            対象.display(),
            資産数,
            字体数,
            版面.ページ群.len(),
            文字数,
            バイト列.len()
        );
    } else {
        println!(
            "{}: 作業用（資産{}件、字体{}件、{}ページ、{}文字、欠落{}件、{}バイト）",
            対象.display(),
            資産数,
            字体数,
            版面.ページ群.len(),
            文字数,
            読込.欠落.len(),
            バイト列.len()
        );
        for 名前 in &読込.欠落 {
            println!("  欠落: {名前}");
        }
    }
    Ok(())
}

fn dvitarを調べる(引数: 引数) -> 結果<()> {
    if 引数.入力.is_some()
        || 引数.dvi出力.is_some()
        || 引数.dvitar出力.is_some()
        || 引数.検証対象.is_some()
    {
        return Err(エラー::新規(
            "--inspect-dvitarは単独で指定してください",
        ));
    }
    let 対象 = 引数
        .調べる対象
        .ok_or_else(|| エラー::新規("内部エラー: 調べる対象がありません"))?;
    let バイト列 =
        fs::read(&対象).map_err(|失敗| エラー::新規(format!("{}: {失敗}", 対象.display())))?;
    let 読込 = 束::検証して読む(&バイト列)?;
    let 版面 = 束::版面を読む(&読込)?;
    println!(
        "{}: {}ページ、{}字体、換算比 {}/{}、倍率 {}",
        対象.display(),
        版面.ページ群.len(),
        版面.字体群.len(),
        版面.分子,
        版面.分母,
        版面.倍率
    );
    for ページ in &版面.ページ群 {
        println!(
            "ページ {}: 文字 {}、前ページ {}",
            ページ.通し番号,
            ページ.文字群.len(),
            ページ.前ページ
        );
        for (番号, 文字) in ページ.文字群.iter().enumerate() {
            let 字体 = 版面
                .字体群
                .get(&文字.字体)
                .ok_or_else(|| エラー::新規("DVIの字体がありません"))?;
            let 表示 = if 文字.文字.is_ascii_graphic() {
                format!("'{}'", char::from(文字.文字))
            } else {
                format!("U+{:04X}", 文字.文字)
            };
            println!(
                "  {}: {} {} x={} y={} 幅={} 高さ={} 深さ={}",
                番号, 字体.名前, 表示, 文字.位置.x, 文字.位置.y, 文字.幅, 文字.高さ, 文字.深さ
            );
        }
    }
    Ok(())
}

fn pdfを書き出す(引数: 引数) -> 結果<()> {
    if 引数.入力.is_some()
        || 引数.dvitar出力.is_some()
        || 引数.検証対象.is_some()
        || 引数.調べる対象.is_some()
        || 引数.mfpdf対象.is_some()
    {
        return Err(エラー::新規("--pdf-dvitarは単独で指定してください"));
    }
    let 対象 = 引数
        .pdf対象
        .ok_or_else(|| エラー::新規("内部エラー: PDFの入力がありません"))?;
    let 出力先 = 引数.dvi出力.unwrap_or_else(|| 対象.with_extension("pdf"));
    if 入力と出力が同じ(&対象, &出力先) {
        return Err(エラー::新規(
            "入力と出力には異なるファイルを指定してください",
        ));
    }
    let バイト列 =
        fs::read(&対象).map_err(|失敗| エラー::新規(format!("{}: {失敗}", 対象.display())))?;
    let 読込 = 束::検証して読む(&バイト列)?;
    let 版面 = 束::版面を読む(&読込)?;
    let pdf = pdf::書き出す(&版面)?;
    fs::write(&出力先, &pdf)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 出力先.display())))?;
    println!(
        "{}（{}ページ、{}文字、{}バイト、仮字形）",
        出力先.display(),
        版面.ページ群.len(),
        版面
            .ページ群
            .iter()
            .map(|ページ| ページ.文字群.len())
            .sum::<usize>(),
        pdf.len()
    );
    Ok(())
}

fn mfpdfを書き出す(引数: 引数) -> 結果<()> {
    if 引数.入力.is_some()
        || 引数.dvitar出力.is_some()
        || 引数.検証対象.is_some()
        || 引数.調べる対象.is_some()
        || 引数.pdf対象.is_some()
    {
        return Err(エラー::新規("--pdf-mf-dvitarは単独で指定してください"));
    }
    let 対象 = 引数
        .mfpdf対象
        .ok_or_else(|| エラー::新規("内部エラー: MF PDFの入力がありません"))?;
    let 出力先 = 引数.dvi出力.unwrap_or_else(|| 対象.with_extension("pdf"));
    if 入力と出力が同じ(&対象, &出力先) {
        return Err(エラー::新規(
            "入力と出力には異なるファイルを指定してください",
        ));
    }
    let バイト列 =
        fs::read(&対象).map_err(|失敗| エラー::新規(format!("{}: {失敗}", 対象.display())))?;
    let 読込 = 束::検証して読む(&バイト列)?;
    let 版面 = 束::版面を読む(&読込)?;
    let 点描群 = 束::字形を点描する(&読込)?;
    let pdf = pdf::実字形で書き出す(&版面, &点描群)?;
    fs::write(&出力先, &pdf)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 出力先.display())))?;
    println!(
        "{}（{}ページ、{}文字、{}バイト、実字形）",
        出力先.display(),
        版面.ページ群.len(),
        版面
            .ページ群
            .iter()
            .map(|ページ| ページ.文字群.len())
            .sum::<usize>(),
        pdf.len()
    );
    Ok(())
}

/// dvitarからGF（METAFONTのビットマップ出力）を書く。
/// 目録の字体は1つを想定し、複数ある場合は最初の字体の設計寸法・検査値を使う。
fn gfを書き出す(引数: 引数) -> 結果<()> {
    if 引数.入力.is_some()
        || 引数.dvitar出力.is_some()
        || 引数.検証対象.is_some()
        || 引数.調べる対象.is_some()
        || 引数.pdf対象.is_some()
        || 引数.mfpdf対象.is_some()
    {
        return Err(エラー::新規("--gf-dvitarは単独で指定してください"));
    }
    let 対象 = 引数
        .gf対象
        .ok_or_else(|| エラー::新規("内部エラー: GFの入力がありません"))?;
    let 出力先 = 引数.dvi出力.unwrap_or_else(|| 対象.with_extension("gf"));
    if 入力と出力が同じ(&対象, &出力先) {
        return Err(エラー::新規(
            "入力と出力には異なるファイルを指定してください",
        ));
    }
    let バイト列 =
        fs::read(&対象).map_err(|失敗| エラー::新規(format!("{}: {失敗}", 対象.display())))?;
    let 読込 = 束::検証して読む(&バイト列)?;
    let 字形群 = 束::字形を評価する(&読込)?;
    let 字体 = 読込
        .目録
        .get("fonts")
        .and_then(|値| 値.as_array())
        .and_then(|値| 値.first())
        .cloned()
        .ok_or_else(|| エラー::新規("目録に字体がありません"))?;
    let 設計寸法 = 字体
        .get("design_size_sp")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| エラー::新規("目録の設計寸法が不正です"))?;
    let 検査値 = 字体
        .get("checksum")
        .and_then(serde_json::Value::as_u64)
        .and_then(|値| u32::try_from(値).ok())
        .ok_or_else(|| エラー::新規("目録の検査値が不正です"))?;
    let 解像度 = 読込.目録["render"]["dpi"]
        .as_u64()
        .and_then(|値| u32::try_from(値).ok())
        .ok_or_else(|| エラー::新規("目録の解像度が不正です"))?;
    // 文字コードごとに1つの字形へまとめる。複数字体で同じ文字がある場合は後の字体を残す。
    let mut 文字字形群 = BTreeMap::new();
    for ((_, コード), 字形) in 字形群 {
        if let Some(文字) = char::from_u32(u32::from(コード)) {
            文字字形群.insert(文字, 字形);
        }
    }
    let 設定 = gf::設定 {
        解像度,
        設計寸法,
        検査値,
    };
    let gf = gf::書き出す(&文字字形群, &設定)?;
    fs::write(&出力先, &gf)
        .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 出力先.display())))?;
    println!(
        "{}（{}文字、{}バイト、GF）",
        出力先.display(),
        文字字形群.len(),
        gf.len()
    );
    Ok(())
}

fn 実行する() -> 結果<()> {
    let Some(引数) = 引数を読む()? else {
        return Ok(());
    };
    if 引数.gf対象.is_some() {
        return gfを書き出す(引数);
    }
    if 引数.mfpdf対象.is_some() {
        return mfpdfを書き出す(引数);
    }
    if 引数.pdf対象.is_some() {
        return pdfを書き出す(引数);
    }
    if 引数.調べる対象.is_some() {
        return dvitarを調べる(引数);
    }
    if 引数.検証対象.is_some() {
        return dvitarを検証する(引数);
    }
    if 引数.dvitar出力.is_some() {
        return dvitarを書き出す(引数);
    }
    dviを書き出す(引数)
}

fn main() -> ExitCode {
    match 実行する() {
        Ok(()) => ExitCode::SUCCESS,
        Err(失敗) => {
            eprintln!("knutex: {失敗}");
            ExitCode::FAILURE
        }
    }
}
