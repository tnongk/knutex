//! PL（フォントのプロパティリスト）を読み、TFMへ書き出す。
//!
//! 原典は pltotf/tftopl だが、そのWEB原典は upstream に無い。ここでは
//! tex.web の「Font metric data」の TFM 形式と、mf.web の
//! 「Finish the TFM file」（合字・カーン表の並びと境界ラベルの植え込み）に
//! 沿って独立に実装する。数値は PL の十進表記を有理数で正確に読み、
//! fix_word へ原典と同じ半端丸めで換算する。

use crate::{エラー, 字幅::丸め有理数, 結果};
use std::collections::BTreeMap;

/// PL の括弧つき項目。文字列はそのままの語。
#[derive(Debug, Clone, PartialEq, Eq)]
enum 項目 {
    記号(String),
    列(Vec<項目>),
}

impl 項目 {
    fn は列(&self) -> Option<&[項目]> {
        match self {
            項目::列(列) => Some(列),
            項目::記号(_) => None,
        }
    }

    fn は語(&self) -> Option<&str> {
        match self {
            項目::記号(語) => Some(語),
            項目::列(_) => None,
        }
    }
}

fn 語が必要(列: &[項目], 位置: usize) -> 結果<&str> {
    列.get(位置)
        .and_then(項目::は語)
        .ok_or_else(|| エラー::新規(format!("PLの{位置}番目に語がありません")))
}

/// 括弧の入れ子を項目の木にする。最上位は括弧で囲まない並び。
fn 項目化(入力: &str) -> 結果<Vec<項目>> {
    let mut 文字 = 入力.chars().peekable();
    項目を読む(&mut 文字, false)
}

fn 項目を読む(
    文字: &mut std::iter::Peekable<std::str::Chars<'_>>,
    括弧の中: bool,
) -> 結果<Vec<項目>> {
    let mut 列 = Vec::new();
    loop {
        match 文字.peek().copied() {
            None if 括弧の中 => {
                return Err(エラー::新規("PLの括弧が閉じていません"));
            }
            None => return Ok(列),
            Some(')') => {
                文字.next();
                if 括弧の中 {
                    return Ok(列);
                }
                return Err(エラー::新規("PLの閉じ括弧が余分です"));
            }
            Some('(') => {
                文字.next();
                列.push(項目::列(項目を読む(文字, true)?));
            }
            Some(c) if c.is_whitespace() => {
                文字.next();
            }
            Some(_) => {
                let mut 語 = String::new();
                while let Some(&c) = 文字.peek() {
                    if c.is_whitespace() || c == '(' || c == ')' {
                        break;
                    }
                    語.push(c);
                    文字.next();
                }
                列.push(項目::記号(語));
            }
        }
    }
}

/// 十進表記の実数を有理数にする。0.1 は 1/10 として正確に扱う。
fn 十進を有理数(語: &str) -> 結果<(i128, i128)> {
    let (負, 残り) = match 語.strip_prefix('-') {
        Some(残り) => (true, 残り),
        None => (false, 語.strip_prefix('+').unwrap_or(語)),
    };
    let (整数部, 小数部) = 残り.split_once('.').unwrap_or((残り, ""));
    if 整数部.is_empty() && 小数部.is_empty() {
        return Err(エラー::新規(format!("PLの数値が必要です: {語}")));
    }
    let 数字 = format!("{整数部}{小数部}");
    let 分子: i128 = 数字
        .parse()
        .map_err(|_| エラー::新規(format!("PLの数値を読めません: {語}")))?;
    let 桁 =
        u32::try_from(小数部.len()).map_err(|_| エラー::新規("PLの小数の桁が多すぎます"))?;
    let 分母 = 10_i128
        .checked_pow(桁)
        .ok_or_else(|| エラー::新規("PLの小数の桁が多すぎます"))?;
    let (分子, 分母) = if 負 {
        (-分子, 分母)
    } else {
        (分子, 分母)
    };
    let 最大公約 = |mut a: i128, mut b: i128| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let 約数 = 最大公約(分子.abs(), 分母);
    Ok((分子 / 約数, 分母 / 約数))
}

/// PL の実数を fix_word（2^-20 単位）へ換算する。
fn fixへ(語: &str) -> 結果<i32> {
    let (分子, 分母) = 十進を有理数(語)?;
    let 値 = 分子
        .checked_mul(1 << 20)
        .ok_or_else(|| エラー::新規(format!("PLの値が大きすぎます: {語}")))?;
    i32::try_from(丸め有理数(値, 分母)?)
        .map_err(|_| エラー::新規(format!("fix_wordの範囲を超えました: {語}")))
}

/// PL の文字指定（`C x`・`O nn`・`D n`）を文字番号にする。
fn 文字コード(列: &[項目]) -> 結果<usize> {
    let 種類 = 語が必要(列, 0)?;
    let 値 = 語が必要(列, 1)?;
    match 種類 {
        "C" => {
            let c = 値
                .chars()
                .next()
                .ok_or_else(|| エラー::新規("PLの文字指定が空です"))?;
            Ok(c as usize)
        }
        "O" => usize::from_str_radix(値, 8)
            .map_err(|_| エラー::新規(format!("PLの八進数を読めません: {値}"))),
        "D" => 値
            .parse()
            .map_err(|_| エラー::新規(format!("PLの整数を読めません: {値}"))),
        _ => Err(エラー::新規(format!("PLの文字指定が不明です: {種類}"))),
    }
}

/// 字形ごとの寸法と char_info の資料。
#[derive(Debug, Clone, Copy, Default)]
struct 字形資料 {
    幅: i32,
    高さ: i32,
    深さ: i32,
    斜体: i32,
    /// char_info の tag。0 は通常、1 は合字、2 は次の大きさ、3 は拡張。
    タグ: u8,
    /// char_info の remainder。合字はラベル位置（後で補正する）。
    残り: usize,
    /// CHARACTER で一度でも宣言されたか。
    存在: bool,
}

/// PL を TFM のバイト列へ変換する。
pub fn tfmへ(入力: &str) -> 結果<Vec<u8>> {
    let 項目群 = 項目化(入力)?;
    let mut 設計寸法: Option<i32> = None;
    let mut 検査値: Option<u32> = None;
    let mut パラメータ: Vec<i32> = vec![0];
    let mut 字形: BTreeMap<u8, 字形資料> = BTreeMap::new();
    let mut 右境界: Option<u8> = None;
    let mut 命令群: Vec<[u8; 4]> = Vec::new();
    let mut カーン群: Vec<i32> = Vec::new();
    // 添字0は mf.web の label_loc[0]=-1・label_char[0] と同じく未使用。
    let mut ラベル位置: Vec<i64> = vec![-1];
    let mut ラベル文字: Vec<u8> = vec![0];
    let mut 境界位置: Option<usize> = None;
    let mut 拡張: Vec<[u8; 4]> = Vec::new();

    for 項目 in &項目群 {
        let Some(列) = 項目.は列() else {
            return Err(エラー::新規(
                "PLの最上位は括弧つきの項目にしてください",
            ));
        };
        match 語が必要(列, 0)? {
            "DESIGNSIZE" => 設計寸法 = Some(fixへ(語が必要(列, 2)?)?),
            "CHECKSUM" => {
                検査値 = Some(match 語が必要(列, 1)? {
                    "O" => u32::from_str_radix(語が必要(列, 2)?, 8)
                        .map_err(|_| エラー::新規("PLの検査値を読めません"))?,
                    "D" => 語が必要(列, 2)?
                        .parse()
                        .map_err(|_| エラー::新規("PLの検査値を読めません"))?,
                    _ => return Err(エラー::新規("PLの検査値の種類が不明です")),
                });
            }
            "FONTDIMEN" => フォント寸法を読む(列, &mut パラメータ)?,
            "BOUNDARYCHAR" => {
                右境界 = Some(
                    u8::try_from(文字コード(&列[1..])?)
                        .map_err(|_| エラー::新規("PLの境界文字が8ビットを超えています"))?,
                );
            }
            "LIGTABLE" => 合字表を読む(
                列,
                &mut 字形,
                &mut 命令群,
                &mut カーン群,
                &mut ラベル位置,
                &mut ラベル文字,
                &mut 境界位置,
            )?,
            "CHARACTER" => 字形を読む(列, &mut 字形, &mut 拡張)?,
            "HEADER" => {
                return Err(エラー::新規(
                    "PLのHEADERはまだ対応していません（参照原典が無いため）",
                ));
            }
            "FAMILY" | "FACE" | "CODINGSCHEME" | "COMMENT" => {}
            _ => {}
        }
    }

    let 設計寸法 = 設計寸法.ok_or_else(|| エラー::新規("PLにDESIGNSIZEがありません"))?;

    let mut bc = 255_u16;
    let mut ec = 0_u16;
    for (&コード, 資料) in &字形 {
        if 資料.存在 {
            bc = bc.min(u16::from(コード));
            ec = ec.max(u16::from(コード));
        }
    }
    if bc > ec {
        bc = 1;
        ec = 0;
    }

    let 幅表 = 寸法表(
        字形.values().filter(|資料| 資料.存在).map(|資料| 資料.幅),
        true,
    );
    let 高さ表 = 寸法表(
        字形.values().filter(|資料| 資料.存在).map(|資料| 資料.高さ),
        false,
    );
    let 深さ表 = 寸法表(
        字形.values().filter(|資料| 資料.存在).map(|資料| 資料.深さ),
        false,
    );
    let 斜体表 = 寸法表(
        字形.values().filter(|資料| 資料.存在).map(|資料| 資料.斜体),
        false,
    );

    // mf.web の「Compute the ligature/kern program offset」。
    let 転送群 = 合字表を整える(
        &mut 字形,
        &mut 命令群,
        右境界,
        境界位置,
        &ラベル位置,
        &ラベル文字,
    )?;

    let 幅索引 = 幅の索引(&幅表);
    let 高さ索引 = 寸法の索引(&高さ表);
    let 深さ索引 = 寸法の索引(&深さ表);
    let 斜体索引 = 寸法の索引(&斜体表);

    let mut 文字情報: Vec<[u8; 4]> = Vec::new();
    for コード in u32::from(bc)..=u32::from(ec) {
        let 資料 = u8::try_from(コード).ok().and_then(|c| 字形.get(&c));
        match 資料 {
            Some(資料) if 資料.存在 => {
                let 残り = u8::try_from(資料.残り)
                    .map_err(|_| エラー::新規("char_infoの残りが8ビットを超えました"))?;
                文字情報.push([
                    幅索引[&資料.幅] as u8,
                    (高さ索引[&資料.高さ] as u8) << 4 | 深さ索引[&資料.深さ] as u8,
                    (斜体索引[&資料.斜体] as u8) << 2 | 資料.タグ,
                    残り,
                ]);
            }
            _ => 文字情報.push([0; 4]),
        }
    }

    let nl = 転送群.len() + 命令群.len();
    let np = パラメータ.len() - 1;
    let lh = 2_usize;
    let lf = 6
        + lh
        + 文字情報.len()
        + 幅表.len()
        + 高さ表.len()
        + 深さ表.len()
        + 斜体表.len()
        + nl
        + カーン群.len()
        + 拡張.len()
        + np;
    if lf >= 1 << 15 {
        return Err(エラー::新規("TFMの語数が15ビットを超えました"));
    }

    let mut 出 = Vec::with_capacity(lf * 4);
    let 二バイト = |出: &mut Vec<u8>, 値: usize| {
        出.extend_from_slice(&(値 as u16).to_be_bytes());
    };
    for 値 in [
        lf,
        lh,
        usize::from(bc),
        usize::from(ec),
        幅表.len(),
        高さ表.len(),
        深さ表.len(),
        斜体表.len(),
        nl,
        カーン群.len(),
        拡張.len(),
        np,
    ] {
        二バイト(&mut 出, 値);
    }
    出.extend_from_slice(&検査値.unwrap_or(0).to_be_bytes());
    出.extend_from_slice(&設計寸法.to_be_bytes());
    for 語 in &文字情報 {
        出.extend_from_slice(語);
    }
    for 表 in [&幅表, &高さ表, &深さ表, &斜体表] {
        for 値 in 表 {
            出.extend_from_slice(&値.to_be_bytes());
        }
    }
    for 語 in 転送群.iter().chain(命令群.iter()) {
        出.extend_from_slice(語);
    }
    for 値 in &カーン群 {
        出.extend_from_slice(&値.to_be_bytes());
    }
    for 語 in &拡張 {
        出.extend_from_slice(語);
    }
    for 値 in &パラメータ[1..] {
        出.extend_from_slice(&値.to_be_bytes());
    }
    Ok(出)
}

/// 重複しない寸法の表。添字0は予備で、幅だけは0も実在の値として並べる。
fn 寸法表(値群: impl Iterator<Item = i32>, 零も値: bool) -> Vec<i32> {
    let mut 集合: Vec<i32> = 値群.collect();
    集合.sort_unstable();
    集合.dedup();
    let mut 表 = vec![0];
    if 零も値 {
        表.extend(集合);
    } else {
        表.extend(集合.into_iter().filter(|値| *値 != 0));
    }
    表
}

/// 幅の索引。0は添字0でなく、表に実在する側の0へ結び付ける
/// （char_info の幅0は「文字が無い」を意味するため）。
fn 幅の索引(表: &[i32]) -> BTreeMap<i32, usize> {
    let mut 索引 = BTreeMap::new();
    for (位置, 値) in 表.iter().enumerate().skip(1) {
        索引.insert(*値, 位置);
    }
    索引
}

/// 高さ・深さ・斜体の索引。0は予備の添字0へ結び付ける。
fn 寸法の索引(表: &[i32]) -> BTreeMap<i32, usize> {
    let mut 索引 = BTreeMap::new();
    索引.insert(0, 0);
    for (位置, 値) in 表.iter().enumerate().skip(1) {
        索引.insert(*値, 位置);
    }
    索引
}

fn フォント寸法を読む(列: &[項目], パラメータ: &mut Vec<i32>) -> 結果<()> {
    for 項目 in &列[1..] {
        let Some(寸法) = 項目.は列() else {
            continue;
        };
        let 名前 = 語が必要(寸法, 0)?;
        let (番号, 値) = match 名前 {
            "SLANT" => (1, 語が必要(寸法, 2)?),
            "SPACE" => (2, 語が必要(寸法, 2)?),
            "STRETCH" => (3, 語が必要(寸法, 2)?),
            "SHRINK" => (4, 語が必要(寸法, 2)?),
            "XHEIGHT" => (5, 語が必要(寸法, 2)?),
            "QUAD" => (6, 語が必要(寸法, 2)?),
            "EXTRASPACE" => (7, 語が必要(寸法, 2)?),
            "PARAMETER" => {
                let 番号 = 文字コード(&寸法[1..3])?;
                (番号, 語が必要(寸法, 4)?)
            }
            _ => continue,
        };
        let 値 = fixへ(値)?;
        if パラメータ.len() <= 番号 {
            パラメータ.resize(番号 + 1, 0);
        }
        パラメータ[番号] = 値;
    }
    Ok(())
}

fn 字形を読む(
    列: &[項目],
    字形: &mut BTreeMap<u8, 字形資料>,
    拡張: &mut Vec<[u8; 4]>,
) -> 結果<()> {
    let コード = u8::try_from(文字コード(&列[1..3])?)
        .map_err(|_| エラー::新規("PLの文字番号が8ビットを超えています"))?;
    let 資料 = 字形.entry(コード).or_default();
    資料.存在 = true;
    for 項目 in &列[3..] {
        let Some(寸法) = 項目.は列() else {
            continue;
        };
        let 名前 = 語が必要(寸法, 0)?;
        match 名前 {
            "CHARWD" => 資料.幅 = fixへ(語が必要(寸法, 2)?)?,
            "CHARHT" => 資料.高さ = fixへ(語が必要(寸法, 2)?)?,
            "CHARDP" => 資料.深さ = fixへ(語が必要(寸法, 2)?)?,
            "CHARIC" => 資料.斜体 = fixへ(語が必要(寸法, 2)?)?,
            "NEXTLARGER" => {
                資料.タグ = 2;
                資料.残り = 文字コード(&寸法[1..])?;
            }
            "VARCHAR" => {
                let mut 語 = [0_u8; 4];
                for 部 in &寸法[1..] {
                    let Some(部) = 部.は列() else { continue };
                    let 位置 = match 語が必要(部, 0)? {
                        "TOP" => 0,
                        "MID" => 1,
                        "BOT" => 2,
                        "REP" => 3,
                        _ => continue,
                    };
                    語[位置] = u8::try_from(文字コード(&部[1..])?)
                        .map_err(|_| エラー::新規("PLの拡張部品が8ビットを超えています"))?;
                }
                資料.タグ = 3;
                資料.残り = 拡張.len();
                拡張.push(語);
            }
            // COMMENT や未対応のメトリック指示は読み捨てる。
            _ => {}
        }
    }
    Ok(())
}

fn 合字表を読む(
    列: &[項目],
    字形: &mut BTreeMap<u8, 字形資料>,
    命令群: &mut Vec<[u8; 4]>,
    カーン群: &mut Vec<i32>,
    ラベル位置: &mut Vec<i64>,
    ラベル文字: &mut Vec<u8>,
    境界位置: &mut Option<usize>,
) -> 結果<()> {
    for 項目 in &列[1..] {
        let Some(命令) = 項目.は列() else {
            continue;
        };
        let 名前 = 語が必要(命令, 0)?;
        match 名前 {
            "LABEL" => {
                let コード = if 命令.get(1).and_then(項目::は語) == Some("BOUNDARYCHAR") {
                    256
                } else {
                    文字コード(&命令[1..])?
                };
                if コード == 256 {
                    *境界位置 = Some(命令群.len());
                } else {
                    let コード = u8::try_from(コード)
                        .map_err(|_| エラー::新規("PLのラベルが8ビットを超えています"))?;
                    let 資料 = 字形.entry(コード).or_default();
                    if 資料.タグ != 0 {
                        return Err(エラー::新規(format!(
                            "文字{コード}に二つのラベルがあります"
                        )));
                    }
                    資料.タグ = 1;
                    資料.残り = 命令群.len();
                    ラベル位置.push(命令群.len() as i64);
                    ラベル文字.push(コード);
                }
            }
            "SKIP" => {
                let n = u8::try_from(文字コード(&命令[1..])?)
                    .map_err(|_| エラー::新規("PLのSKIPが8ビットを超えています"))?;
                let 直前 = 命令群
                    .last_mut()
                    .ok_or_else(|| エラー::新規("PLのSKIPの前に命令がありません"))?;
                直前[0] = n;
            }
            "STOP" => {
                if let Some(直前) = 命令群.last_mut() {
                    直前[0] = 128;
                }
            }
            "COMMENT" => {}
            "KRN" => {
                let 次 = u8::try_from(文字コード(&命令[1..3])?)
                    .map_err(|_| エラー::新規("PLのカーン相手が8ビットを超えています"))?;
                let 値 = fixへ(語が必要(命令, 4)?)?;
                let 番号 = match カーン群.iter().position(|既存| *既存 == 値) {
                    Some(番号) => 番号,
                    None => {
                        カーン群.push(値);
                        カーン群.len() - 1
                    }
                };
                if 番号 > 32767 {
                    return Err(エラー::新規("カーンが多すぎます"));
                }
                命令群.push([0, 次, 128 + (番号 / 256) as u8, (番号 % 256) as u8]);
            }
            _ => {
                let 次 = u8::try_from(文字コード(&命令[1..3])?)
                    .map_err(|_| エラー::新規("PLの合字相手が8ビットを超えています"))?;
                let 結果 = u8::try_from(文字コード(&命令[3..5])?)
                    .map_err(|_| エラー::新規("PLの合字結果が8ビットを超えています"))?;
                命令群.push([0, 次, 合字操作(名前)?, 結果]);
            }
        }
    }
    Ok(())
}

/// PL の合字名を TFM の op_byte にする。
/// `/LIG/>>` のような形は、先頭の `/` が 2、`LIG` 直後の `/` が 1、
/// 末尾の `>` が 4、`>>` が 8 を加える。
fn 合字操作(名前: &str) -> 結果<u8> {
    let 先頭 = 名前.strip_prefix('/');
    let 残り = 先頭.unwrap_or(名前);
    let 中 = 残り
        .strip_prefix("LIG")
        .ok_or_else(|| エラー::新規(format!("PLの合字命令が不明です: {名前}")))?;
    let mut 値 = if 先頭.is_some() { 2 } else { 0 };
    if 中.starts_with('/') {
        値 += 1;
    }
    if 中.ends_with(">>") {
        値 += 8;
    } else if 中.ends_with('>') {
        値 += 4;
    }
    Ok(値)
}

/// mf.web の「Compute the ligature/kern program offset」と
/// 「Output the ligature/kern program」。ラベルの remainder を補正し、
/// 先頭に置く転送語の列を返す。境界ラベルは命令群の末尾へ植え込む。
fn 合字表を整える(
    字形: &mut BTreeMap<u8, 字形資料>,
    命令群: &mut Vec<[u8; 4]>,
    右境界: Option<u8>,
    境界位置: Option<usize>,
    ラベル位置: &[i64],
    ラベル文字: &[u8],
) -> 結果<Vec<[u8; 4]>> {
    let mut lk_offset = 0_usize;
    let mut lk_started = false;
    if 右境界.is_some() {
        lk_started = true;
        lk_offset = 1;
    }
    let mut k = ラベル位置.len() - 1;
    if ラベル位置.len() > 1 && ラベル位置[k] + lk_offset as i64 > 255 {
        lk_offset = 0;
        lk_started = false;
        loop {
            字形.get_mut(&ラベル文字[k]).expect("ラベル文字").残り = lk_offset;
            while ラベル位置[k - 1] == ラベル位置[k] {
                k -= 1;
                字形.get_mut(&ラベル文字[k]).expect("ラベル文字").残り = lk_offset;
            }
            lk_offset += 1;
            k -= 1;
            if k == 0 || lk_offset as i64 + ラベル位置[k] < 256 {
                break;
            }
        }
    }
    if lk_offset > 0 {
        while k > 0 {
            let 資料 = 字形.get_mut(&ラベル文字[k]).expect("ラベル文字");
            資料.残り += lk_offset;
            k -= 1;
        }
    }
    let mut 転送群 = Vec::new();
    if lk_started {
        転送群.push([255, 右境界.unwrap_or(0), 0, 0]);
    } else {
        let mut ptr = ラベル位置.len() - 1;
        for _ in 0..lk_offset {
            let ll = ラベル位置[ptr];
            let 行き先 = u16::try_from(ll + lk_offset as i64)
                .map_err(|_| エラー::新規("合字の行き先が16ビットを超えました"))?;
            let 先 = match 右境界 {
                Some(文字) => [255, 文字],
                None => [254, 0],
            };
            転送群.push([先[0], 先[1], (行き先 / 256) as u8, (行き先 % 256) as u8]);
            loop {
                ptr -= 1;
                if ラベル位置[ptr] < ll {
                    break;
                }
            }
        }
    }
    if let Some(位置) = 境界位置 {
        let 行き先 = u16::try_from(位置 + lk_offset)
            .map_err(|_| エラー::新規("左境界の行き先が16ビットを超えました"))?;
        命令群.push([255, 0, (行き先 / 256) as u8, (行き先 % 256) as u8]);
    }
    Ok(転送群)
}

#[cfg(test)]
mod 試験 {
    use super::*;

    const 小さなPL: &str = r#"
(FAMILY TEST)
(DESIGNSIZE R 10.0)
(CHECKSUM O 1)
(FONTDIMEN
   (SLANT R -2.0)
   (SPACE R 0.4)
   (PARAMETER D 8 R 0.05)
   )
(BOUNDARYCHAR C Z)
(LIGTABLE
   (LABEL C A)
   (LIG C B C C)
   (KRN C C R 0.1)
   (STOP)
   )
(CHARACTER C A
   (CHARWD R 0.2)
   (CHARHT R 0.7)
   )
(CHARACTER C B
   (CHARWD R -0.5)
   )
(CHARACTER C C
   (CHARWD R 0.0)
   (NEXTLARGER C B)
   )
"#;

    #[test]
    fn 十進の実数は有理数として正確に読む() {
        assert_eq!(十進を有理数("0.1").unwrap(), (1, 10));
        assert_eq!(十進を有理数("-2.25").unwrap(), (-9, 4));
        assert_eq!(十進を有理数("7").unwrap(), (7, 1));
        assert!(十進を有理数(".").is_err());
    }

    #[test]
    fn fix_wordは半端を丸める() {
        assert_eq!(fixへ("-2.0").unwrap(), -2097152);
        assert_eq!(fixへ("0.400001").unwrap(), 419431);
        assert_eq!(fixへ("0.05").unwrap(), 52429);
        assert_eq!(fixへ("-0.1").unwrap(), -104858);
    }

    #[test]
    fn 小さなプロパティリストをtfmへ変換して読み戻せる() {
        let tfm = tfmへ(小さなPL).unwrap();
        let 字体 = crate::字幅::フォント::読み込む("test".into(), &tfm).unwrap();
        assert_eq!(字体.設計寸法, 10 * 65536);
        // fontdimen 1 は純数（fix_word の 16 分の 1）、他は font_size で換算する。
        assert_eq!(字体.パラメータ(1), -2 * 65536);
        assert_eq!(字体.パラメータ(2), 262143);
        assert_eq!(字体.パラメータ(8), 32768);
        assert_eq!(字体.字形寸法を得る('A').unwrap().高さ, 458751);
        assert_eq!(字体.字形寸法を得る('B').unwrap().幅, -327680);
        assert_eq!(
            字体.命令を得る(Some(b'A'), Some(b'B')).unwrap(),
            Some(crate::字幅::TFM命令::合字 {
                operation: 0,
                replacement: b'C'
            })
        );
        match 字体.命令を得る(Some(b'A'), Some(b'C')).unwrap() {
            Some(crate::字幅::TFM命令::カーン(値)) => assert_eq!(値, 65536),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn 合字名をop_byteへ写す() {
        assert_eq!(合字操作("LIG").unwrap(), 0);
        assert_eq!(合字操作("LIG/").unwrap(), 1);
        assert_eq!(合字操作("/LIG").unwrap(), 2);
        assert_eq!(合字操作("/LIG/").unwrap(), 3);
        assert_eq!(合字操作("LIG/>").unwrap(), 5);
        assert_eq!(合字操作("/LIG>").unwrap(), 6);
        assert_eq!(合字操作("/LIG/>").unwrap(), 7);
        assert_eq!(合字操作("/LIG/>>").unwrap(), 11);
    }
}
