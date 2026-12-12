//! mf.web: Generic font file format（GF）の書き出しと読み込み。
//!
//! GFはMETAFONTのビットマップ出力の中間形式で、文字ごとのビットマップと
//! ポストアンブルを持つ。点描（`mf::点描`）を画素単位でGFへ書き、
//! 同じデータを読み戻して比較できるようにする。
use crate::{mf, エラー, 結果};
use std::collections::BTreeMap;

const PRE: u8 = 247;
const POST: u8 = 248;
const POST_POST: u8 = 249;
const ID: u8 = 131;
const BOC: u8 = 67;
const BOC1: u8 = 68;
const EOC: u8 = 69;
const SKIP0: u8 = 70;
const SKIP1: u8 = 71;
const SKIP2: u8 = 72;
const NEW_ROW_0: u8 = 74;
const MAX_NEW_ROW: u8 = 164;
const PAINT1: u8 = 64;
const PAINT2: u8 = 65;
const PAINT3: u8 = 66;
const CHAR_LOC: u8 = 245;
const YYY: u8 = 243;
const PADDING: u8 = 223;

/// GFの設定。設計寸法はscaled pt、検査値はTFMの値と揃える。
#[derive(Debug, Clone, Copy)]
pub struct 設定 {
    pub 解像度: u32,
    pub 設計寸法: i64,
    pub 検査値: u32,
}

/// 読み込んだ1文字分のビットマップ。行0は上端。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 文字画像 {
    pub コード: u8,
    pub 幅: usize,
    pub 高さ: usize,
    /// 上下左右の境界（GF座標、画素単位）。
    pub 最小m: i64,
    pub 最大m: i64,
    pub 最小n: i64,
    pub 最大n: i64,
    pub 画素: Vec<bool>,
}

impl 文字画像 {
    pub fn 画素を得る(&self, 列: usize, 行: usize) -> bool {
        self.画素[行 * self.幅 + 列]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 読込結果 {
    pub 設計寸法: i64,
    pub 検査値: u32,
    pub hppp: i64,
    pub vppp: i64,
    pub 文字群: BTreeMap<u8, 文字画像>,
}

fn 四バイト(出: &mut Vec<u8>, 値: i64) {
    出.extend_from_slice(&(値 as u32).to_be_bytes());
}

fn 二バイト(出: &mut Vec<u8>, 値: i64) {
    出.extend_from_slice(&(値 as u16).to_be_bytes());
}

fn 塗る(出: &mut Vec<u8>, d: i64) {
    if d == 0 {
        出.push(0);
    } else if d < 64 {
        出.push(d as u8);
    } else if d < 256 {
        出.push(PAINT1);
        出.push(d as u8);
    } else if d < 65536 {
        出.push(PAINT2);
        二バイト(出, d);
    } else {
        出.push(PAINT3);
        出.extend_from_slice(&(d as u32).to_be_bytes()[1..]);
    }
}

fn 行を飛ばす(出: &mut Vec<u8>, d: i64) {
    if d == 0 {
        出.push(SKIP0);
    } else if d < 256 {
        出.push(SKIP1);
        出.push(d as u8);
    } else {
        出.push(SKIP2);
        二バイト(出, d);
    }
}

fn 黒い区間(行: &[bool]) -> Vec<(usize, usize)> {
    let mut 区間 = Vec::new();
    let mut i = 0;
    while i < 行.len() {
        if !行[i] {
            i += 1;
            continue;
        }
        let 始 = i;
        while i < 行.len() && 行[i] {
            i += 1;
        }
        区間.push((始, i));
    }
    区間
}

fn 画素寸法(解像度: u32) -> f64 {
    // TeX の pt は 1/72.27 インチ。mf.web の hppp と同じ基準。
    72.27 / f64::from(解像度)
}

fn 画素位置(値: f64, 寸法: f64) -> i64 {
    (値 / 寸法).round() as i64
}

/// 字形群をGFへ書き出す。各字形を指定の解像度で点描する。
pub fn 書き出す(字形群: &BTreeMap<char, mf::字形>, 設定: &設定) -> 結果<Vec<u8>> {
    if !(1..=9600).contains(&設定.解像度) {
        return Err(エラー::新規("GFの解像度は1から9600dpiまでです"));
    }
    if 設定.設計寸法 <= 0 {
        return Err(エラー::新規("GFの設計寸法は正の値にしてください"));
    }
    let 寸法 = 画素寸法(設定.解像度);
    let hppp = (f64::from(設定.解像度) / 72.27 * 65536.0).round() as i64;

    let mut 出 = Vec::new();
    出.push(PRE);
    出.push(ID);
    let 注記 = format!(" knutex GF output {}", env!("CARGO_PKG_VERSION"));
    出.push(注記.len() as u8);
    出.extend_from_slice(注記.as_bytes());

    let mut 文字位置: BTreeMap<u8, i64> = BTreeMap::new();
    let mut 送り幅: BTreeMap<u8, i64> = BTreeMap::new();
    let mut tfm幅: BTreeMap<u8, i64> = BTreeMap::new();
    let mut 全体最小m = i64::MAX;
    let mut 全体最大m = i64::MIN;
    let mut 全体最小n = i64::MAX;
    let mut 全体最大n = i64::MIN;
    let mut 直前の位置 = 0_i64;

    for (&文字, 字形) in 字形群 {
        if !文字.is_ascii() {
            continue;
        }
        let コード = 文字 as u8;
        let 点 = mf::点描する(字形, 設定.解像度)?;
        if 点.幅 == 0 || 点.高さ == 0 {
            continue;
        }
        let mut 最小列 = usize::MAX;
        let mut 最大列 = 0;
        let mut 最小行 = usize::MAX;
        let mut 最大行 = 0;
        for 行 in 0..点.高さ {
            for 列 in 0..点.幅 {
                if 点.画素を得る(列, 行) {
                    最小列 = 最小列.min(列);
                    最大列 = 最大列.max(列);
                    最小行 = 最小行.min(行);
                    最大行 = 最大行.max(行);
                }
            }
        }
        if 最小列 == usize::MAX {
            continue;
        }
        let 原点m = 画素位置(点.最小x, 寸法);
        let 原点n = 画素位置(点.最小y, 寸法);
        let 最小m = 原点m + 最小列 as i64;
        let 最大m = 原点m + 最大列 as i64;
        let 最小n = 原点n + 最小行 as i64;
        let 最大n = 原点n + 最大行 as i64;
        全体最小m = 全体最小m.min(最小m);
        全体最大m = 全体最大m.max(最大m);
        全体最小n = 全体最小n.min(最小n);
        全体最大n = 全体最大n.max(最大n);

        文字位置.insert(コード, 出.len() as i64);
        送り幅.insert(コード, (字形.幅 as f64 / 65536.0 / 寸法).round() as i64);
        tfm幅.insert(
            コード,
            ((字形.幅 as f64) * f64::from(1 << 20) / 設定.設計寸法 as f64).round() as i64,
        );

        出.push(BOC);
        四バイト(&mut 出, i64::from(コード));
        四バイト(&mut 出, -1);
        四バイト(&mut 出, 最小m);
        四バイト(&mut 出, 最大m);
        四バイト(&mut 出, 最小n);
        四バイト(&mut 出, 最大n);

        let mut 直前の行: Option<i64> = None;
        let mut 飛ばす行数 = 0_i64;
        for 行 in (最小行..=最大行).rev() {
            let n = 原点n + 行 as i64;
            let 区間 = 黒い区間(&(0..点.幅).map(|列| 点.画素を得る(列, 行)).collect::<Vec<_>>());
            if 区間.is_empty() {
                飛ばす行数 += 1;
                continue;
            }
            let 先頭 = 原点m + 区間[0].0 as i64 - 最小m;
            match 直前の行 {
                None => {
                    // boc直後は m=最小m・白。最初の黒まで白で塗る。
                    塗る(&mut 出, 先頭);
                }
                Some(前) => {
                    if 飛ばす行数 > 0 {
                        行を飛ばす(&mut 出, 飛ばす行数);
                        塗る(&mut 出, 先頭);
                    } else if 前 == n + 1 && 先頭 <= i64::from(MAX_NEW_ROW) {
                        出.push(NEW_ROW_0 + 先頭 as u8);
                    } else {
                        出.push(SKIP0);
                        塗る(&mut 出, 先頭);
                    }
                    飛ばす行数 = 0;
                }
            }
            for (i, (始, 終)) in 区間.iter().enumerate() {
                塗る(&mut 出, (終 - 始) as i64);
                if i + 1 < 区間.len() {
                    塗る(&mut 出, (区間[i + 1].0 - 終) as i64);
                }
            }
            直前の行 = Some(n);
        }
        出.push(EOC);
        直前の位置 = 出.len() as i64;
    }

    出.push(POST);
    四バイト(&mut 出, 直前の位置);
    let ポスト位置 = (出.len() - 1) as i64;
    四バイト(&mut 出, 設定.設計寸法 * 16);
    四バイト(&mut 出, i64::from(設定.検査値));
    四バイト(&mut 出, hppp);
    四バイト(&mut 出, hppp);
    四バイト(&mut 出, 全体最小m);
    四バイト(&mut 出, 全体最大m);
    四バイト(&mut 出, 全体最小n);
    四バイト(&mut 出, 全体最大n);
    for (&コード, &位置) in &文字位置 {
        出.push(CHAR_LOC);
        出.push(コード);
        四バイト(&mut 出, *送り幅.get(&コード).unwrap_or(&0));
        四バイト(&mut 出, 0);
        四バイト(&mut 出, *tfm幅.get(&コード).unwrap_or(&0));
        四バイト(&mut 出, 位置);
    }
    出.push(POST_POST);
    四バイト(&mut 出, ポスト位置);
    出.push(ID);
    while 出.len() % 4 != 0 {
        出.push(PADDING);
    }
    Ok(出)
}

/// GFを読み込み、文字ごとのビットマップを復元する。
pub fn 読み込む(データ: &[u8]) -> 結果<読込結果> {
    let mut 位置 = 0_usize;
    fn 一(データ: &[u8], 位置: &mut usize) -> 結果<u8> {
        let 値 = *データ
            .get(*位置)
            .ok_or_else(|| エラー::新規("GFが途中で終わりました"))?;
        *位置 += 1;
        Ok(値)
    }
    fn 多(データ: &[u8], 位置: &mut usize, n: usize) -> 結果<i64> {
        let mut 値 = 0_i64;
        for _ in 0..n {
            値 = (値 << 8) | i64::from(一(データ, 位置)?);
        }
        Ok(値)
    }
    fn 符号付き(値: i64, n: usize) -> i64 {
        let 上限 = 1_i64 << (8 * n - 1);
        if 値 >= 上限 { 値 - (1 << (8 * n)) } else { 値 }
    }

    if 一(データ, &mut 位置)? != PRE {
        return Err(エラー::新規("GFのpreambleがありません"));
    }
    let _id = 一(データ, &mut 位置)?;
    let 注記長 = 一(データ, &mut 位置)? as usize;
    位置 += 注記長;

    let mut 文字群: BTreeMap<u8, 文字画像> = BTreeMap::new();
    loop {
        let 命令 = 一(データ, &mut 位置)?;
        match 命令 {
            POST => break,
            EOC => {}
            239..=242 => {
                let n = match 命令 {
                    239 => 多(データ, &mut 位置, 1)?,
                    240 => 多(データ, &mut 位置, 2)?,
                    241 => 多(データ, &mut 位置, 3)?,
                    _ => 多(データ, &mut 位置, 4)?,
                };
                位置 += n as usize;
            }
            YYY => {
                let _ = 多(データ, &mut 位置, 4)?;
            }
            BOC | BOC1 => {
                let (コード, 最小m, 最大m, 最小n, 最大n) = if 命令 == BOC {
                    let コード = 多(データ, &mut 位置, 4)? as u8;
                    let _前 = 符号付き(多(データ, &mut 位置, 4)?, 4);
                    let 最小m = 符号付き(多(データ, &mut 位置, 4)?, 4);
                    let 最大m = 符号付き(多(データ, &mut 位置, 4)?, 4);
                    let 最小n = 符号付き(多(データ, &mut 位置, 4)?, 4);
                    let 最大n = 符号付き(多(データ, &mut 位置, 4)?, 4);
                    (コード, 最小m, 最大m, 最小n, 最大n)
                } else {
                    let コード = 多(データ, &mut 位置, 1)? as u8;
                    let del_m = 多(データ, &mut 位置, 1)?;
                    let 最大m = 多(データ, &mut 位置, 1)?;
                    let del_n = 多(データ, &mut 位置, 1)?;
                    let 最大n = 多(データ, &mut 位置, 1)?;
                    (コード, 最大m - del_m, 最大m, 最大n - del_n, 最大n)
                };
                let 幅 = (最大m - 最小m + 1) as usize;
                let 高さ = (最大n - 最小n + 1) as usize;
                let mut 画素 = vec![false; 幅 * 高さ];
                let mut m = 最小m;
                let mut n = 最大n;
                let mut 黒 = false;
                loop {
                    let 命令 = 一(データ, &mut 位置)?;
                    match 命令 {
                        EOC => break,
                        0..=63 => {
                            if 黒 {
                                for x in m..m + i64::from(命令) {
                                    if x >= 最小m && x <= 最大m && n >= 最小n && n <= 最大n {
                                        画素[((最大n - n) as usize) * 幅 + (x - 最小m) as usize] = true;
                                    }
                                }
                            }
                            m += i64::from(命令);
                            黒 = !黒;
                        }
                        PAINT1 | PAINT2 | PAINT3 => {
                            let d = match 命令 {
                                PAINT1 => 多(データ, &mut 位置, 1)?,
                                PAINT2 => 多(データ, &mut 位置, 2)?,
                                _ => 多(データ, &mut 位置, 3)?,
                            };
                            if 黒 {
                                for x in m..m + d {
                                    if x >= 最小m && x <= 最大m && n >= 最小n && n <= 最大n {
                                        画素[((最大n - n) as usize) * 幅 + (x - 最小m) as usize] = true;
                                    }
                                }
                            }
                            m += d;
                            黒 = !黒;
                        }
                        SKIP0 => {
                            n -= 1;
                            m = 最小m;
                            黒 = false;
                        }
                        SKIP1 | SKIP2 => {
                            let d = if 命令 == SKIP1 {
                                多(データ, &mut 位置, 1)?
                            } else {
                                多(データ, &mut 位置, 2)?
                            };
                            n -= d + 1;
                            m = 最小m;
                            黒 = false;
                        }
                        74..=238 => {
                            n -= 1;
                            m = 最小m + i64::from(命令 - NEW_ROW_0);
                            黒 = true;
                        }
                        _ => return Err(エラー::新規(format!("GFの未対応命令です: {命令}"))),
                    }
                }
                文字群.insert(
                    コード,
                    文字画像 {
                        コード,
                        幅,
                        高さ,
                        最小m,
                        最大m,
                        最小n,
                        最大n,
                        画素,
                    },
                );
            }
            _ => return Err(エラー::新規(format!("GFの未対応命令です: {命令}"))),
        }
    }
    // ポストアンブルの先頭から設計寸法・検査値・解像度を読む。
    let mut p位置 = 位置; // POSTはループで読んでいる
    let _直前 = 多(データ, &mut p位置, 4)?;
    let 設計寸法 = 多(データ, &mut p位置, 4)? / 16;
    let 検査値 = 多(データ, &mut p位置, 4)? as u32;
    let hppp = 多(データ, &mut p位置, 4)?;
    let vppp = 多(データ, &mut p位置, 4)?;
    Ok(読込結果 {
        設計寸法,
        検査値,
        hppp,
        vppp,
        文字群,
    })
}
