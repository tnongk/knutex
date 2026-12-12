//! dvitar v1: DVI・読込済みTFM・MF資産群・生成条件を一つのtarで管理する。
use crate::{
    mf, エラー,
    処理::文書,
    出力,
    字幅::{フォント, 大きさ指定},
    格納, 版面, 結果,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};

pub fn ハッシュ(入力: &[u8]) -> String {
    Sha256::digest(入力)
        .iter()
        .map(|値| format!("{値:02x}"))
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct 設定 {
    pub 解像度: u32,
    /// 字形ソースが欠けていても、欠落を目録へ明記した作業用の束を作る。
    pub 欠落を許す: bool,
}

impl Default for 設定 {
    fn default() -> Self {
        Self {
            解像度: 600,
            欠落を許す: false,
        }
    }
}

fn 登録する(
    資産: &mut BTreeMap<String, Vec<u8>>,
    目録: &mut serde_json::Map<String, Value>,
    名前: String,
    本文: Vec<u8>,
    種類: &str,
) {
    目録.insert(
        名前.clone(),
        json!({"sha256":ハッシュ(&本文),"bytes":本文.len(),"kind":種類}),
    );
    資産.insert(名前, 本文);
}

/// MFの動的inputを静的解析したとはみなさず、指定された資産群を丸ごと保存する。
/// 使用字体ごとの入口とplain.mfが無い場合は、既定では失敗する。
pub fn 作る(
    文書: &文書,
    入力: &str,
    字形ソース: &BTreeMap<String, Vec<u8>>,
    指定: 設定,
) -> 結果<Vec<u8>> {
    if !(1..=9600).contains(&指定.解像度) {
        return Err(エラー::新規("解像度は1から9600dpiまで指定できます"));
    }
    let 出力 = 出力::依存付きで書き出す(文書)?;
    let mut 資産 = BTreeMap::new();
    let mut 目録 = serde_json::Map::new();
    登録する(
        &mut 資産,
        &mut 目録,
        "document.dvi".into(),
        出力.バイト列,
        "dvi",
    );
    登録する(
        &mut 資産,
        &mut 目録,
        "source.tex".into(),
        入力.as_bytes().to_vec(),
        "tex-source",
    );
    for (名前, 本文) in 字形ソース {
        if !名前.ends_with(".mf") || 名前.contains(['/', '\\']) || 名前 == "." || 名前 == ".."
        {
            return Err(エラー::新規(
                "MF資産名にはファイルのbasenameを指定してください",
            ));
        }
        登録する(
            &mut 資産,
            &mut 目録,
            format!("fonts/mf/{名前}"),
            本文.clone(),
            "metafont-source",
        );
    }
    let mut 字体目録 = Vec::new();
    let mut 欠落 = BTreeSet::new();
    for 番号 in 出力.使用字体 {
        let 字体 = &文書.字体群[番号];
        let 入口 = format!("fonts/mf/{}.mf", 字体.名前);
        let 基礎 = "fonts/mf/plain.mf";
        let mut 不足 = Vec::new();
        for 必須 in [入口.as_str(), 基礎] {
            if !資産.contains_key(必須) {
                欠落.insert(必須.to_owned());
                不足.push(必須.to_owned());
            }
        }
        let 字幅名 = format!("fonts/tfm/{}.tfm", ハッシュ(&字体.元データ));
        登録する(
            &mut 資産,
            &mut 目録,
            字幅名.clone(),
            字体.元データ.clone(),
            "tfm",
        );
        let 作業名 = format!("fonts/jobs/{番号}.mf");
        let 作業 = format!(
            "% Load the bundled plain.mf before this job.\nmode_def knutex_preview =\n proofing:=0; fontmaking:=1; tracingtitles:=0;\n pixels_per_inch:={}; blacker:=0; fillin:=0; o_correction:=1;\nenddef;\nmode:=knutex_preview; mag:=1;\ninput {}\n",
            指定.解像度, 字体.名前
        );
        登録する(
            &mut 資産,
            &mut 目録,
            作業名.clone(),
            作業.into_bytes(),
            "metafont-job",
        );
        字体目録.push(
            json!({"dvi_id":番号,"name":字体.名前,"checksum":字体.検査値,
            "design_size_sp":字体.設計寸法,"size_sp":字体.寸法,"tfm":字幅名,
            "mf_entry":入口,"base":基礎,"job":作業名,"available":不足.is_empty(),
            "missing":不足}),
        );
    }
    if !欠落.is_empty() && !指定.欠落を許す {
        return Err(エラー::新規(format!(
            "dvitarに必要なMF資産がありません: {}（--mf-dirで指定するか、作業用に--allow-missing-mfを指定してください）",
            欠落.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
    let 欠落: Vec<_> = 欠落.into_iter().collect();
    let 明細 = json!({"format":"knutex-dvitar","version":1,"entrypoint":"document.dvi",
        "generator":concat!("knutex ",env!("CARGO_PKG_VERSION")),"assets":目録,"fonts":字体目録,
        "completeness":{"complete":欠落.is_empty(),"missing":欠落},
        "render":{"glyph_source":"metafont","dpi":指定.解像度,"magnification":1000,"page_size":"A4",
            "origin":"one-inch","lookup":"archive-only"},
        "implementation":{"mf_interpreter":false,"pdf_writer":false}});
    資産.insert(
        "manifest.json".into(),
        serde_json::to_vec_pretty(&明細).map_err(|失敗| エラー::新規(失敗.to_string()))?,
    );
    格納::束ねる(&資産)
}

#[derive(Debug)]
pub struct 読込結果 {
    pub ファイル: BTreeMap<String, Vec<u8>>,
    pub 目録: Value,
    /// 目録が明記した不足資産。空なら描画に必要な資産が揃っている。
    pub 欠落: Vec<String>,
}
fn 文字列<'a>(値: &'a Value, 項目: &str) -> 結果<&'a str> {
    値.get(項目)
        .and_then(Value::as_str)
        .ok_or_else(|| エラー::新規(format!("目録の文字列項目が不正です: {項目}")))
}

/// tarをgzipで包む。目録と内側のtar形式はそのまま使う。
pub fn gzipで圧縮する(入力: &[u8]) -> 結果<Vec<u8>> {
    let mut 圧縮器 = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    圧縮器
        .write_all(入力)
        .and_then(|()| 圧縮器.finish())
        .map_err(|失敗| エラー::新規(format!("gzip圧縮に失敗しました: {失敗}")))
}

pub fn 検証して読む(入力: &[u8]) -> 結果<読込結果> {
    let mut 展開 = Vec::new();
    let 入力 = if 入力.starts_with(&[0x1f, 0x8b]) {
        const 展開上限: u64 = 256 * 1024 * 1024;
        flate2::read::MultiGzDecoder::new(入力)
            .take(展開上限 + 1)
            .read_to_end(&mut 展開)
            .map_err(|失敗| エラー::新規(format!("gzipの展開に失敗しました: {失敗}")))?;
        if 展開.len() as u64 > 展開上限 {
            return Err(エラー::新規(
                "gzip展開後のtarが上限256 MiBを超えました",
            ));
        }
        展開.as_slice()
    } else {
        入力
    };
    let ファイル = 格納::読む(入力)?;
    let 明細 = ファイル
        .get("manifest.json")
        .ok_or_else(|| エラー::新規("manifest.jsonがありません"))?;
    let 目録: Value = serde_json::from_slice(明細)
        .map_err(|失敗| エラー::新規(format!("目録のJSONが不正です: {失敗}")))?;
    if 目録["format"] != "knutex-dvitar"
        || 目録["version"] != 1
        || 目録["entrypoint"] != "document.dvi"
    {
        return Err(エラー::新規("未対応のdvitar形式です"));
    }
    let 資産 = 目録["assets"]
        .as_object()
        .ok_or_else(|| エラー::新規("資産目録がありません"))?;
    if 資産.len() + 1 != ファイル.len() {
        return Err(エラー::新規("資産目録とtar内容の件数が一致しません"));
    }
    for (名前, 記録) in 資産 {
        if 名前 == "manifest.json" {
            return Err(エラー::新規("目録自身は資産欄に登録できません"));
        }
        let 本文 = ファイル
            .get(名前)
            .ok_or_else(|| エラー::新規(format!("資産が欠けています: {名前}")))?;
        if 記録["bytes"].as_u64() != Some(本文.len() as u64)
            || 記録["sha256"].as_str() != Some(ハッシュ(本文).as_str())
        {
            return Err(エラー::新規(format!(
                "資産のハッシュまたは長さが一致しません: {名前}"
            )));
        }
    }
    let 版面 = ファイル
        .get("document.dvi")
        .ok_or_else(|| エラー::新規("document.dviがありません"))?;
    if !版面.starts_with(&[247, 2]) {
        return Err(エラー::新規("DVIの識別子が不正です"));
    }
    let 字体群 = 目録["fonts"]
        .as_array()
        .ok_or_else(|| エラー::新規("字体目録がありません"))?;
    let mut 番号群 = BTreeSet::new();
    let mut 計算欠落 = BTreeSet::new();
    for 記録 in 字体群 {
        let 番号 = 記録["dvi_id"]
            .as_u64()
            .ok_or_else(|| エラー::新規("DVI字体番号が不正です"))?;
        if !番号群.insert(番号) {
            return Err(エラー::新規("DVI字体番号が重複しています"));
        }
        for 鍵 in ["tfm", "job"] {
            let 名前 = 文字列(記録, 鍵)?;
            if !資産.contains_key(名前) || !ファイル.contains_key(名前) {
                return Err(エラー::新規(format!("字体依存が欠けています: {名前}")));
            }
        }
        for 鍵 in ["mf_entry", "base"] {
            let 名前 = 文字列(記録, 鍵)?;
            if ファイル.contains_key(名前) {
                if !資産.contains_key(名前) {
                    return Err(エラー::新規(
                        format!("字体依存が目録にありません: {名前}"),
                    ));
                }
            } else {
                計算欠落.insert(名前.to_owned());
            }
        }
        let 設計記録 = 記録["design_size_sp"]
            .as_i64()
            .ok_or_else(|| エラー::新規("字体目録に設計寸法がありません"))?;
        let 寸法記録 = 記録["size_sp"]
            .as_i64()
            .ok_or_else(|| エラー::新規("字体目録に使用寸法がありません"))?;
        // `\font ... at 5pt` のように設計寸法と使う寸法が違う字体は、目録の寸法で読み直す。
        let 大きさ = if 寸法記録 == 設計記録 {
            大きさ指定::設計寸法
        } else {
            大きさ指定::指定(
                i32::try_from(寸法記録)
                    .map_err(|_| エラー::新規("目録の使用寸法が32ビットを超えています"))?,
            )
        };
        let 字幅 = フォント::読み込む大きさ(
            文字列(記録, "name")?.to_owned(),
            &ファイル[文字列(記録, "tfm")?],
            大きさ,
        )?;
        if 記録["checksum"].as_u64() != Some(u64::from(字幅.検査値))
            || 記録["design_size_sp"].as_i64() != Some(i64::from(字幅.設計寸法))
            || 記録["size_sp"].as_i64() != Some(i64::from(字幅.寸法))
        {
            return Err(エラー::新規(
                "字体目録とTFMの寸法・検査値が一致しません",
            ));
        }
    }
    let 完全 = 目録["completeness"]["complete"]
        .as_bool()
        .ok_or_else(|| エラー::新規("完成状態の記載がありません"))?;
    let 宣言欠落 = 目録["completeness"]["missing"]
        .as_array()
        .ok_or_else(|| エラー::新規("欠落一覧がありません"))?
        .iter()
        .map(|値| {
            値.as_str()
                .map(str::to_owned)
                .ok_or_else(|| エラー::新規("欠落一覧に文字列以外の項目があります"))
        })
        .collect::<結果<BTreeSet<_>>>()?;
    if 宣言欠落 != 計算欠落 {
        return Err(エラー::新規(
            "目録の欠落一覧と実際の収録内容が一致しません",
        ));
    }
    if 完全 != 計算欠落.is_empty() {
        return Err(エラー::新規("完成状態と欠落一覧が矛盾しています"));
    }
    Ok(読込結果 {
        ファイル,
        目録,
        欠落: 計算欠落.into_iter().collect(),
    })
}

/// 目録のTFMを使ってDVIを読み、文字と位置を取り出す。
/// DVIの字体番号と目録の字体番号が一致しない束は拒否する。
pub fn 版面を読む(読込: &読込結果) -> 結果<版面::文書> {
    let 字体目録 = 読込.目録["fonts"]
        .as_array()
        .ok_or_else(|| エラー::新規("字体目録がありません"))?;
    let mut 字幅群 = BTreeMap::new();
    for 記録 in 字体目録 {
        let 番号 = u32::try_from(
            記録["dvi_id"]
                .as_u64()
                .ok_or_else(|| エラー::新規("DVI字体番号が不正です"))?,
        )
        .map_err(|_| エラー::新規("DVI字体番号が32ビットを超えています"))?;
        let 名前 = 文字列(記録, "name")?;
        let tfm名 = 文字列(記録, "tfm")?;
        let 本文 = 読込
            .ファイル
            .get(tfm名)
            .ok_or_else(|| エラー::新規(format!("TFMがありません: {tfm名}")))?;
        字幅群.insert(番号, フォント::読み込む(名前.to_owned(), 本文)?);
    }
    let dvi = 読込
        .ファイル
        .get("document.dvi")
        .ok_or_else(|| エラー::新規("document.dviがありません"))?;
    let 文書 = 版面::読み込む(dvi, |定義| {
        let 字体 = 字幅群.get(&定義.番号).cloned().ok_or_else(|| {
            エラー::新規(format!("DVIの字体が目録にありません: {}", 定義.番号))
        })?;
        if 字体.名前 != 定義.名前 {
            return Err(エラー::新規(format!(
                "DVIと目録の字体名が一致しません: {} と {}",
                定義.名前, 字体.名前
            )));
        }
        Ok(字体)
    })?;
    let 目録番号: BTreeSet<u32> = 字幅群.keys().copied().collect();
    let dvi番号: BTreeSet<u32> = 文書.字体群.keys().copied().collect();
    if 目録番号 != dvi番号 {
        return Err(エラー::新規("DVIと目録の字体番号が一致しません"));
    }
    Ok(文書)
}

/// 目録のMF入口を最小サブセットで評価し、DVIで使う文字の点描を作る。
/// 束内のbaseを読み、続けて目録のjobを実行する。inputは同じ束からだけ解決する。
/// 受理する構文はmfモジュールの対応範囲に限る。
pub fn 字形を点描する(読込: &読込結果) -> 結果<BTreeMap<(u32, u8), mf::点描>> {
    let 解像度 = 解像度を取る(読込)?;
    let 字形群 = 字形を評価する(読込)?;
    let mut 点描群 = BTreeMap::new();
    for (文字, 字形) in 字形群 {
        点描群.insert(文字, mf::点描する(&字形, 解像度)?);
    }
    Ok(点描群)
}

fn 解像度を取る(読込: &読込結果) -> 結果<u32> {
    読込.目録["render"]["dpi"]
        .as_u64()
        .and_then(|値| u32::try_from(値).ok())
        .ok_or_else(|| エラー::新規("目録の解像度が不正です"))
}

/// 目録のMF入口を評価し、DVIで使う文字の字形を返す。点描はしない。
pub fn 字形を評価する(読込: &読込結果) -> 結果<BTreeMap<(u32, u8), mf::字形>> {
    let 版面 = 版面を読む(読込)?;
    let 字体目録 = 読込.目録["fonts"]
        .as_array()
        .ok_or_else(|| エラー::新規("字体目録がありません"))?;
    let mut 字形群 = BTreeMap::new();
    for 記録 in 字体目録 {
        let 番号 = u32::try_from(
            記録["dvi_id"]
                .as_u64()
                .ok_or_else(|| エラー::新規("DVI字体番号が不正です"))?,
        )
        .map_err(|_| エラー::新規("DVI字体番号が32ビットを超えています"))?;
        let 使う文字: BTreeSet<u8> = 版面
            .ページ群
            .iter()
            .flat_map(|ページ| ページ.文字群.iter())
            .filter(|文字| 文字.字体 == 番号)
            .map(|文字| 文字.文字)
            .collect();
        if 使う文字.is_empty() {
            continue;
        }
        let 名前 = 文字列(記録, "name")?;
        let 入口 = 文字列(記録, "mf_entry")?;
        let 基礎名 = 文字列(記録, "base")?;
        let 作業名 = 文字列(記録, "job")?;
        let 本文を得る = |パス: &str| -> 結果<&str> {
            let 本文 = 読込
                .ファイル
                .get(パス)
                .ok_or_else(|| エラー::新規(format!("MFソースがありません: {パス}")))?;
            std::str::from_utf8(本文)
                .map_err(|_| エラー::新規(format!("MFソースがUTF-8ではありません: {パス}")))
        };
        let ソース = format!("{}\n{}", 本文を得る(基礎名)?, 本文を得る(作業名)?);
        let mut 読み込み = |名前: &str| -> 結果<String> {
            let 基底 = 名前.strip_suffix(".mf").unwrap_or(名前);
            if 基底.is_empty() || 基底.contains(['/', '\\']) || 基底 == "." || 基底 == ".."
            {
                return Err(エラー::新規(format!("MFのinput名が不正です: {名前}")));
            }
            let パス = format!("fonts/mf/{基底}.mf");
            let 本文 = 読込
                .ファイル
                .get(&パス)
                .ok_or_else(|| エラー::新規(format!("input先がありません: {パス}")))?;
            std::str::from_utf8(本文)
                .map(str::to_owned)
                .map_err(|_| エラー::新規(format!("MFソースがUTF-8ではありません: {パス}")))
        };
        let 評価結果 = mf::必要な字形を読み込む(
            &ソース,
            &mut 読み込み,
            使う文字.iter().copied().map(char::from).collect(),
        )
        .map_err(|失敗| {
            エラー::新規(format!("{入口}: {失敗}")).位置付き(失敗.位置.unwrap_or(0))
        })?;
        for 文字 in 使う文字 {
            let 字形 = 評価結果.get(&char::from(文字)).ok_or_else(|| {
                エラー::新規(format!("{入口}（{名前}）に字形がありません: U+{文字:04X}"))
            })?;
            字形群.insert((番号, 文字), 字形.clone());
        }
    }
    Ok(字形群)
}
