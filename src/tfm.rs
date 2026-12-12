//! tex.web: Font metric data (§539–576), especially store_scaled (§571–572).
//! Independent implementation from the checked-in WEB; no external engine code.
use crate::{エラー, 結果};

#[derive(Debug, Clone, Copy)]
pub struct 字形寸法 {
    pub 幅: i32,
    pub 高さ: i32,
    pub 深さ: i32,
}

/// tex.web の new_font が読む大きさ指定。`s` が負なら倍率、非負なら `at` の寸法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 大きさ指定 {
    /// at/scaled の指定なし（tex.web の s=-1000）。
    設計寸法,
    /// `at` の寸法（scaled）。
    指定(i32),
    /// `scaled` の倍率。1000 が等倍。
    倍率(i32),
}

#[derive(Debug, Clone)]
pub struct フォント {
    pub 名前: String,
    pub 検査値: u32,
    /// TFM の設計寸法。
    pub 設計寸法: i32,
    /// tex.web の font_size。`at`・`scaled` を適用した実際の寸法。
    pub 寸法: i32,
    /// fontdimen 1 以降。添字0は未使用で、番号はそのまま添字になる。
    パラメータ: Vec<i32>,
    /// 読込時のバイト列を束へ保存する。後からディスクを読み直さない。
    pub 元データ: Vec<u8>,
    chars: Vec<Option<字形寸法>>,
    infos: Vec<[u8; 4]>,
    /// header 語。header[0] は検査値、header[1] は設計寸法、以降は利用者の情報。
    ヘッダ: Vec<[u8; 4]>,
    bc: usize,
    lig_kern: Vec<[u8; 4]>,
    kerns: Vec<i32>,
    右境界: Option<u8>,
    左境界手続き: Option<usize>,
    /// 寸法表。斜体補正は char_info の 6 ビット添字でここを引く。
    寸法表: Vec<i32>,
    /// 拡張文字の部品表。tex.web の exten_base が指す4バイト語。
    拡張: Vec<[u8; 4]>,
    /// tex.web の skew_char。数式アクセントの位置を補正する文字。既定は 0。
    スキュー文字: i32,
    /// tex.web の hyphen_char。ハイフネーションに使う文字。既定は 0。
    ハイフン文字: i32,
}

/// tex.web の char_info が持つ文字情報。数式の斜体補正と区切りの組み立てに使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 文字詳細 {
    pub 幅: i32,
    pub 高さ: i32,
    pub 深さ: i32,
    /// 斜体補正（char_italic）。
    pub 斜体: i32,
    /// char_tag。0 は通常、1 は合字/カーン、2 は次の大きさ、3 は拡張。
    pub タグ: u8,
    /// char_remainder。合字・カーン・次の文字・拡張の添字。
    pub 残り: u8,
    /// height_depth バイト。
    pub 高さ深さ: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TFM命令 {
    カーン(i32),
    合字 { operation: u8, replacement: u8 },
}

fn 字体データ不正(説明: &str) -> エラー {
    エラー::新規(format!("不正なTFM: {説明}"))
}

/// tex.web の xn_over_d。x*n/d を切り捨てで求める（remainder は使わない）。
/// 原典は 2^17 進の桁演算で書くが、同じ商を i128 で正確に求める。
fn xn_over_d(x: i32, n: i32, d: i32) -> i32 {
    let 商 = i128::from(x) * i128::from(n) / i128::from(d);
    i32::try_from(商).unwrap_or(if 商 < 0 { i32::MIN } else { i32::MAX })
}

/// Exact bytewise scaling from store_scaled, including reduction of large z.
fn 寸法を換算(word: [u8; 4], size: i32) -> 結果<i32> {
    if word[0] != 0 && word[0] != 255 {
        return Err(字体データ不正("invalid fix_word"));
    }
    let mut z = i64::from(size);
    let mut alpha = 16;
    while z >= 1 << 23 {
        z /= 2;
        alpha *= 2;
    }
    let beta = 256 / alpha;
    alpha *= z;
    let [a, b, c, d] = word;
    let sw = (((i64::from(d) * z / 256 + i64::from(c) * z) / 256 + i64::from(b) * z) / beta)
        - if a == 255 { alpha } else { 0 };
    i32::try_from(sw).map_err(|_| 字体データ不正("dimension overflow"))
}

impl フォント {
    /// tex.web の null font（font_base）。文字を持たず、七つのパラメータはすべて0。
    /// 添字0は使わないので、パラメータは8語になる。
    pub fn 空字体() -> Self {
        Self {
            名前: "nullfont".to_owned(),
            検査値: 0,
            設計寸法: 0,
            寸法: 0,
            パラメータ: vec![0; 8],
            元データ: Vec::new(),
            chars: vec![None; 256],
            infos: Vec::new(),
            ヘッダ: Vec::new(),
            bc: 1,
            lig_kern: Vec::new(),
            kerns: Vec::new(),
            右境界: None,
            左境界手続き: None,
            寸法表: Vec::new(),
            拡張: Vec::new(),
            スキュー文字: -1,
            ハイフン文字: i32::from(b'-'),
        }
    }

    pub fn 読み込む(名前: String, bytes: &[u8]) -> 結果<Self> {
        Self::読み込む大きさ(名前, bytes, 大きさ指定::設計寸法)
    }

    /// `\font` の `at`・`scaled` を適用して TFM を読む。
    /// tex.web の read_font_info と同じく、すべての fix_word を font_size で換算する。
    pub fn 読み込む大きさ(
        名前: String, bytes: &[u8], 大きさ: 大きさ指定
    ) -> 結果<Self> {
        if bytes.len() < 24 || !bytes.len().is_multiple_of(4) {
            return Err(字体データ不正("truncated header"));
        }
        let mut lengths = [0_usize; 12];
        for (i, n) in lengths.iter_mut().enumerate() {
            *n = usize::from(u16::from_be_bytes([bytes[i * 2], bytes[i * 2 + 1]]));
            if *n >= 1 << 15 {
                return Err(字体データ不正("length exceeds 15 bits"));
            }
        }
        let [lf, lh, bc, ec, nw, nh, nd, ni, nl, nk, ne, np] = lengths;
        if ec > 255 || bc > ec + 1 || lh < 2 || [nw, nh, nd, ni].contains(&0) {
            return Err(字体データ不正("invalid table bounds"));
        }
        let nc = ec + 1 - bc;
        if lf != 6 + lh + nc + nw + nh + nd + ni + nl + nk + ne + np || lf * 4 != bytes.len() {
            return Err(字体データ不正("inconsistent file length"));
        }
        // Bounds checked above: all access below is within these table lengths.
        let word = |i: usize| -> [u8; 4] { bytes[i * 4..i * 4 + 4].try_into().unwrap() };
        let 検査値 = u32::from_be_bytes(word(6));
        let raw_size = i32::from_be_bytes(word(7));
        let 設計寸法 = raw_size / 16;
        if !(65536..1 << 27).contains(&設計寸法) {
            return Err(字体データ不正("invalid design size"));
        }
        let 寸法 = match 大きさ {
            大きさ指定::設計寸法 => 設計寸法,
            大きさ指定::指定(値) => 値,
            大きさ指定::倍率(倍率) => xn_over_d(設計寸法, 倍率, 1000),
        };
        if !(1..1 << 27).contains(&寸法) {
            return Err(字体データ不正("invalid font size"));
        }
        let ci = 6 + lh;
        let wi = ci + nc;
        let hi = wi + nw;
        let di = hi + nh;
        let ii = di + nd;
        let li = ii + ni;
        let ki = li + nl;
        let ei = ki + nk;
        let pi = ei + ne;
        let dimensions = (wi..li)
            .map(|i| 寸法を換算(word(i), 寸法))
            .collect::<結果<Vec<_>>>()?;
        for i in [0, nw, nw + nh, nw + nh + nd] {
            if dimensions[i] != 0 {
                return Err(字体データ不正("nonzero first dimension"));
            }
        }
        let infos: Vec<_> = (ci..wi).map(word).collect();
        let lig_kern: Vec<_> = (li..ki).map(word).collect();
        let 右境界 = lig_kern.first().filter(|s| s[0] == 255).map(|s| s[1]);
        let 左境界手続き = lig_kern
            .last()
            .filter(|s| s[0] == 255)
            .map(|s| usize::from(s[2]) * 256 + usize::from(s[3]));
        let exists = |c: u8| {
            usize::from(c)
                .checked_sub(bc)
                .and_then(|i| infos.get(i))
                .is_some_and(|info| info[0] != 0)
        };
        for (i, step) in lig_kern.iter().enumerate() {
            if step[0] > 128 && usize::from(step[2]) * 256 + usize::from(step[3]) >= nl {
                return Err(字体データ不正("ligature restart out of bounds"));
            }
            if step[0] <= 128 {
                if Some(step[1]) != 右境界 && !exists(step[1]) {
                    return Err(字体データ不正("lig/kern next character is absent"));
                }
                if step[0] < 128 && i + usize::from(step[0]) + 1 >= nl {
                    return Err(字体データ不正("ligature skip out of bounds"));
                }
                if step[2] >= 128 {
                    if usize::from(step[2] - 128) * 256 + usize::from(step[3]) >= nk {
                        return Err(字体データ不正("kern index out of bounds"));
                    }
                } else if !exists(step[3]) {
                    return Err(字体データ不正(
                        "ligature replacement character is absent",
                    ));
                }
            }
        }
        let mut chars = vec![None; 256];
        for (i, &[w, hd, it, remainder]) in infos.iter().enumerate() {
            let h = usize::from(hd >> 4);
            let d = usize::from(hd & 15);
            if usize::from(w) >= nw || h >= nh || d >= nd || usize::from(it >> 2) >= ni {
                return Err(字体データ不正(
                    "character metric index out of bounds",
                ));
            }
            match it & 3 {
                1 if usize::from(remainder) >= nl => {
                    return Err(字体データ不正("ligature index out of bounds"));
                }
                2 if usize::from(remainder) < bc || usize::from(remainder) > ec => {
                    return Err(字体データ不正("character list out of bounds"));
                }
                3 if usize::from(remainder) >= ne => {
                    return Err(字体データ不正("extensible index out of bounds"));
                }
                _ => (),
            }
            if w != 0 {
                chars[bc + i] = Some(字形寸法 {
                    幅: dimensions[usize::from(w)],
                    高さ: dimensions[nw + h],
                    深さ: dimensions[nw + nh + d],
                });
            }
        }
        // Validate remaining fixed-point tables, including negative kerns.
        let kerns = (ki..ei)
            .map(|i| 寸法を換算(word(i), 寸法))
            .collect::<結果<Vec<_>>>()?;
        let mut パラメータ = vec![0_i32];
        for i in pi..pi + np {
            if i == pi {
                // tex.web: the slant parameter is a pure number. It reads the
                // signed four bytes as sw*16 + (last byte div 16) = fix_word div 16.
                パラメータ.push(i32::from_be_bytes(word(i)) >> 4);
            } else {
                パラメータ.push(寸法を換算(word(i), 寸法)?);
            }
        }
        Ok(Self {
            名前,
            検査値,
            設計寸法,
            寸法,
            パラメータ,
            元データ: bytes.to_vec(),
            chars,
            infos,
            ヘッダ: (6..6 + lh).map(word).collect(),
            bc,
            lig_kern,
            kerns,
            右境界,
            左境界手続き,
            寸法表: dimensions,
            拡張: (ei..pi).map(word).collect(),
            スキュー文字: 0,
            ハイフン文字: 0,
        })
    }

    /// TFM の header 語。header[0] は検査値、header[1] は設計寸法。
    pub fn ヘッダ(&self) -> &[[u8; 4]] {
        &self.ヘッダ
    }

    /// 文字がこの字体に実在するか（char_exists）。
    pub fn 存在する(&self, c: char) -> bool {
        self.chars
            .get(c as usize)
            .is_some_and(|寸法| 寸法.is_some())
    }

    /// tex.web の char_info 相当。存在しない文字は None。
    pub fn 文字詳細(&self, c: char) -> Option<文字詳細> {
        let i = (c as usize).checked_sub(self.bc)?;
        let [w, hd, it, rem] = *self.infos.get(i)?;
        if w == 0 {
            return None;
        }
        let 寸法 = self.chars.get(c as usize)?.as_ref()?;
        Some(文字詳細 {
            幅: 寸法.幅,
            高さ: 寸法.高さ,
            深さ: 寸法.深さ,
            斜体: self.寸法表.get(usize::from(it >> 2)).copied().unwrap_or(0),
            タグ: it & 3,
            残り: rem,
            高さ深さ: hd,
        })
    }

    /// 拡張文字の部品（top, middle, bottom, repeat）。tex.web の ext 表。
    pub fn 拡張片(&self, 番号: u8) -> Option<[u8; 4]> {
        self.拡張.get(usize::from(番号)).copied()
    }

    /// tex.web の skew_char。フォントごとのアクセント補正用の文字。
    pub fn スキュー文字(&self) -> i32 {
        self.スキュー文字
    }

    /// tex.web の assign_font_int（skew_char の代入）。
    pub fn スキュー文字を設定(&mut self, 値: i32) {
        self.スキュー文字 = 値;
    }

    /// tex.web の hyphen_char。フォントごとのハイフン文字。
    pub fn ハイフン文字(&self) -> i32 {
        self.ハイフン文字
    }

    /// tex.web の assign_font_int（hyphen_char の代入）。
    pub fn ハイフン文字を設定(&mut self, 値: i32) {
        self.ハイフン文字 = 値;
    }

    /// make_math_accent の @<Compute the amount of skew@>。
    /// 文字の lig/kern プログラムから、skew_char 向けのカーン量を探す。
    pub fn スキュー(&self, c: char) -> Option<i32> {
        let 情報 = self.文字詳細(c)?;
        if 情報.タグ != 1 {
            return None;
        }
        let mut a = usize::from(情報.残り);
        let mut i = *self.lig_kern.get(a)?;
        // 文字プログラムの先頭命令だけが restart になり得る。
        if i[0] > 128 {
            a = usize::from(i[2]) * 256 + usize::from(i[3]);
            i = *self.lig_kern.get(a)?;
        }
        for _ in 0..=self.lig_kern.len() {
            if i32::from(i[1]) == self.スキュー文字 {
                if i[2] >= 128 && i[0] <= 128 {
                    let index = usize::from(i[2] - 128) * 256 + usize::from(i[3]);
                    return self.kerns.get(index).copied();
                }
                return None;
            }
            if i[0] >= 128 {
                return None;
            }
            a += usize::from(i[0]) + 1;
            i = *self.lig_kern.get(a)?;
        }
        None
    }

    pub fn 字形寸法を得る(&self, c: char) -> 結果<字形寸法> {
        self.chars
            .get(c as usize)
            .copied()
            .flatten()
            .ok_or_else(|| {
                エラー::新規(format!(
                    "font {} has no supported character U+{:04X}",
                    self.名前, c as u32
                ))
            })
    }

    /// fontdimen 番号（1始まり）。範囲外は0。
    pub fn パラメータ(&self, 番号: usize) -> i32 {
        self.パラメータ.get(番号).copied().unwrap_or(0)
    }
    /// tex.web の font_params。番号0を除く、使えるパラメータの数。
    pub fn パラメータ数(&self) -> usize {
        self.パラメータ.len().saturating_sub(1)
    }
    /// tex.web の find_font_dimen の増加と assign_font_dimen の書き込み。
    /// 足りない番号は0で埋める。
    pub fn パラメータを設定(&mut self, 番号: usize, 値: i32) {
        if 番号 >= self.パラメータ.len() {
            self.パラメータ.resize(番号 + 1, 0);
        }
        self.パラメータ[番号] = 値;
    }
    /// fontdimen 2。語間の自然幅。
    pub fn 語間(&self) -> i32 {
        self.パラメータ(2)
    }
    /// fontdimen 3。語間の伸び。
    pub fn 語間伸び(&self) -> i32 {
        self.パラメータ(3)
    }
    /// fontdimen 4。語間の縮み。
    pub fn 語間縮み(&self) -> i32 {
        self.パラメータ(4)
    }
    /// fontdimen 5。x-height。
    pub fn x高さ(&self) -> i32 {
        self.パラメータ(5)
    }
    /// fontdimen 6。quad（全角幅）。
    pub fn 全角幅(&self) -> i32 {
        self.パラメータ(6)
    }

    /// None means a virtual boundary, never a character to emit.
    /// tex.web: main_lig_loop, font_bchar / font_false_bchar, bchar_label.
    pub fn 命令を得る(
        &self,
        left: Option<u8>,
        right: Option<u8>,
    ) -> 結果<Option<TFM命令>> {
        let right = match right {
            None => match self.右境界 {
                Some(c) => c,
                None => return Ok(None),
            },
            Some(c) => {
                if Some(c) == self.右境界 && self.chars[usize::from(c)].is_none() {
                    return Ok(None); // font_false_bchar: a literal is not the boundary
                }
                c
            }
        };
        let mut i = match left {
            None => match self.左境界手続き {
                Some(i) => i,
                None => return Ok(None),
            },
            Some(c) => {
                let Some(info) = usize::from(c)
                    .checked_sub(self.bc)
                    .and_then(|i| self.infos.get(i))
                else {
                    return Ok(None);
                };
                if info[0] == 0 || info[2] & 3 != 1 {
                    return Ok(None);
                }
                let mut i = usize::from(info[3]);
                // Only the first instruction of a CHARACTER program is a restart.
                if self.lig_kern[i][0] > 128 {
                    let s = self.lig_kern[i];
                    i = usize::from(s[2]) * 256 + usize::from(s[3]);
                }
                i
            }
        };
        for _ in 0..=self.lig_kern.len() {
            let s = self
                .lig_kern
                .get(i)
                .ok_or_else(|| 字体データ不正("ligature skip out of bounds"))?;
            if s[0] > 128 {
                return Ok(None);
            }
            if s[1] == right {
                if s[2] >= 128 {
                    let index = usize::from(s[2] - 128) * 256 + usize::from(s[3]);
                    return Ok(Some(TFM命令::カーン(self.kerns[index])));
                }
                return Ok(Some(TFM命令::合字 {
                    operation: s[2],
                    replacement: s[3],
                }));
            }
            if s[0] == 128 {
                return Ok(None);
            }
            i += usize::from(s[0]) + 1;
        }
        Err(字体データ不正("nonterminating ligature program"))
    }
}

/// TFMへ書き出す1文字分の寸法。単位はsp。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 出力字形 {
    pub 文字: u8,
    pub 幅: i32,
    pub 高さ: i32,
    pub 深さ: i32,
}

/// TFM全体の設定。設計寸法はsp。
#[derive(Debug, Clone)]
pub struct 出力設定 {
    pub 設計寸法: i32,
    /// 省略時はmf.webのfix_check_sumに従って字幅から求める。
    pub 検査値: Option<u32>,
    /// fontdimen 1以降の値。先頭のslantだけは純数で、残りは設計寸法で換算する。
    pub パラメータ: Vec<i32>,
    /// 合字・カーニング・headerbyteの資料。
    pub メトリック: メトリック設定,
}

/// mf.webがTFMへ書き出す字形以外の資料。既定値はすべて空。
#[derive(Debug, Clone, Default)]
pub struct メトリック設定 {
    /// headerbyteで指定したバイト。番号は1始まり（mf.webのheader_byteと同じ）。
    pub ヘッダ: std::collections::BTreeMap<usize, u8>,
    /// char_infoのtagとremainder（文字番号→(tag, remainder)）。
    pub 文字情報: std::collections::BTreeMap<u8, (u8, usize)>,
    /// lig/kernの開始位置を持つ文字の一覧（mf.webのlabel_loc/label_charの順）。
    pub ラベル群: Vec<(usize, u8)>,
    /// lig_kern表の語（skip_byte, next_char, op_byte, remainder）。
    pub 合字命令: Vec<[u8; 4]>,
    /// kern表（sp）。
    pub カーン群: Vec<i32>,
    /// 右境界文字（boundarychar）。
    pub 右境界: Option<u8>,
    /// 左境界の開始位置（bch_label）。
    pub 左境界: Option<usize>,
    /// 拡張文字の部品表（添字→[bottom, repeat, middle, top] の TFM 語）。
    pub 拡張片: std::collections::BTreeMap<u8, [u8; 4]>,
}

/// mf.webのmake_scaledと同じ「四捨五入（半端は切り上げ）」でp/qを求める。
pub(crate) fn 丸め有理数(分子: i128, 分母: i128) -> 結果<i128> {
    if 分母 == 0 {
        return Err(字体データ不正("0で割る寸法換算です"));
    }
    let 負 = (分子 < 0) != (分母 < 0);
    let 分子 = 分子.unsigned_abs();
    let 分母 = 分母.unsigned_abs();
    let 商 = 分子 / 分母 + u128::from(分子 % 分母 >= 分母 - 分子 % 分母);
    let 商 = i128::try_from(商).map_err(|_| 字体データ不正("寸法換算が128ビットを超えました"))?;
    Ok(if 負 { -商 } else { 商 })
}

/// mf.webのdimen_out: spの寸法を設計寸法に対するfix_wordへ換算する。
fn 寸法をfixへ(値: i32, 設計寸法: i32) -> 結果<i32> {
    let 上限 = (16_i64 * i64::from(設計寸法) - 1 - i64::from(設計寸法) / (1 << 27))
        .min((1_i64 << 27) - 1);
    if i64::from(値).abs() > 上限 {
        return Err(字体データ不正(
            "字形寸法がTFMの上限（設計寸法の16倍）を超えています",
        ));
    }
    let 商 = 丸め有理数(i128::from(値) << 20, i128::from(設計寸法))?;
    i32::try_from(商).map_err(|_| 字体データ不正("字形寸法が32ビットを超えています"))
}

/// 重複しない寸法値の表と索引を作る。
/// 字幅は0も実在する値として1番以降へ置き、それ以外の表では0を添字0に固定する
/// （mf.webは幅の0をzero_valへまとめず、高さ・深さ・斜体はzero_valへまとめる）。
fn 寸法表を作る(
    値群: impl IntoIterator<Item = i32>,
    上限: usize,
    種類: &str,
    零も並べる: bool,
) -> 結果<(Vec<i32>, std::collections::BTreeMap<i32, usize>)> {
    let mut 表 = vec![0_i32];
    let mut 索引 = std::collections::BTreeMap::new();
    if !零も並べる {
        索引.insert(0, 0);
    }
    for 値 in 値群 {
        if 索引.contains_key(&値) {
            continue;
        }
        if 表.len() == 上限 {
            return Err(字体データ不正(&format!("{種類}が多すぎます")));
        }
        索引.insert(値, 表.len());
        表.push(値);
    }
    Ok((表, 索引))
}

/// METAFONTが集めた字形寸法と付加資料をTFMへ直列化する。
/// mf.webの「Finish the TFM file」に沿って、header・char_info・
/// 寸法表・lig/kern表・kern表・fontdimenを書く。
pub fn 書き出す(字形群: &[出力字形], 設定: &出力設定) -> 結果<Vec<u8>> {
    if !(65536..1 << 27).contains(&設定.設計寸法) {
        return Err(字体データ不正("設計寸法が範囲外です"));
    }
    let 資料 = &設定.メトリック;
    let mut 字形群 = 字形群.to_vec();
    字形群.sort_by_key(|字形| 字形.文字);
    if 字形群.windows(2).any(|対| 対[0].文字 == 対[1].文字) {
        return Err(字体データ不正("同じ文字番号の字形が重複しています"));
    }
    let (bc, ec) = match (字形群.first(), 字形群.last()) {
        (Some(先), Some(後)) => (先.文字, 後.文字),
        _ => (1, 0),
    };
    let 幅 = 字形群
        .iter()
        .map(|字形| 寸法をfixへ(字形.幅, 設定.設計寸法))
        .collect::<結果<Vec<_>>>()?;
    let (幅表, 幅索引) = 寸法表を作る(幅.iter().copied(), 256, "字幅", true)?;
    let (高さ表, 高さ索引) = 寸法表を作る(
        字形群
            .iter()
            .map(|字形| 寸法をfixへ(字形.高さ, 設定.設計寸法))
            .collect::<結果<Vec<_>>>()?
            .into_iter()
            .filter(|値| *値 != 0),
        16,
        "字高",
        false,
    )?;
    let (深さ表, 深さ索引) = 寸法表を作る(
        字形群
            .iter()
            .map(|字形| 寸法をfixへ(字形.深さ, 設定.設計寸法))
            .collect::<結果<Vec<_>>>()?
            .into_iter()
            .filter(|値| *値 != 0),
        16,
        "字深",
        false,
    )?;
    let 斜体表 = vec![0_i32];
    let パラメータ = 設定
        .パラメータ
        .iter()
        .enumerate()
        .map(|(番号, 値)| {
            if 番号 == 0 {
                Ok(値.saturating_mul(16))
            } else {
                寸法をfixへ(*値, 設定.設計寸法)
            }
        })
        .collect::<結果<Vec<_>>>()?;
    let カーン群 = 資料
        .カーン群
        .iter()
        .map(|値| 寸法をfixへ(*値, 設定.設計寸法))
        .collect::<結果<Vec<_>>>()?;

    // header: 指定されたバイトを置き、未指定の設計寸法と検査値を埋める。
    const ヘッダ語数: usize = 100;
    let mut ヘッダ = vec![-1_i64; ヘッダ語数];
    for (&番号, &値) in &資料.ヘッダ {
        if 番号 == 0 || 番号 > ヘッダ.len() {
            return Err(字体データ不正("headerbyteの位置が範囲外です"));
        }
        ヘッダ[番号 - 1] = i64::from(値);
    }
    let d = i64::from(設定.設計寸法);
    if ヘッダ[4] < 0 && ヘッダ[5] < 0 && ヘッダ[6] < 0 && ヘッダ[7] < 0 {
        ヘッダ[4] = d / (1 << 26);
        ヘッダ[5] = (d / 4096) % 256;
        ヘッダ[6] = (d / 16) % 256;
        ヘッダ[7] = (d % 16) * 16;
    }
    if ヘッダ[0] < 0 && ヘッダ[1] < 0 && ヘッダ[2] < 0 && ヘッダ[3] < 0 {
        let 検査値 = match 設定.検査値 {
            Some(値) => 値,
            None => {
                let mut 検査 = [u32::from(bc), u32::from(ec), u32::from(bc), u32::from(ec)];
                let 法 = [255_u32, 253, 251, 247];
                for (字形, 幅) in 字形群.iter().zip(&幅) {
                    let x = i64::from(*幅) + (i64::from(字形.文字) + 4) * 0x2000_0000;
                    for (桁, 法) in 検査.iter_mut().zip(法) {
                        *桁 = ((i64::from(*桁) * 2 + x).rem_euclid(i64::from(法))) as u32;
                    }
                }
                u32::from_be_bytes(検査.map(|値| 値 as u8))
            }
        };
        ヘッダ[..4].copy_from_slice(&検査値.to_be_bytes().map(i64::from));
    } else {
        for 桁 in &mut ヘッダ[..4] {
            if *桁 < 0 {
                *桁 = 0;
            }
        }
    }
    let 最終バイト = (1..=ヘッダ.len())
        .rev()
        .find(|&番号| ヘッダ[番号 - 1] >= 0)
        .unwrap_or(1);
    let lh = 最終バイト.div_ceil(4);

    // lig/kern: mf.webの「Compute the ligature/kern program offset」。
    let mut 文字情報 = 資料.文字情報.clone();
    let mut 命令群 = 資料.合字命令.clone();
    let 右境界 = 資料.右境界;
    let mut lk_offset = usize::from(右境界.is_some());
    let mut lk_started = 右境界.is_some();
    let ラベル = &資料.ラベル群;
    let lk_label位置 = ラベル.len();
    let mut lk_走査 = lk_label位置;
    if lk_走査 > 0 && ラベル[lk_走査 - 1].0 as i64 + lk_offset as i64 > 255 {
        lk_offset = 0;
        lk_started = false;
        let mut k = lk_走査;
        loop {
            let 文字 = ラベル[k - 1].1;
            if let Some(情報) = 文字情報.get_mut(&文字) {
                情報.1 = lk_offset;
            }
            while k >= 2 && ラベル[k - 2].0 == ラベル[k - 1].0 {
                k -= 1;
                let 文字 = ラベル[k - 1].1;
                if let Some(情報) = 文字情報.get_mut(&文字) {
                    情報.1 = lk_offset;
                }
            }
            lk_offset += 1;
            k -= 1;
            let 現在 = if k == 0 { -1 } else { ラベル[k - 1].0 as i64 };
            if lk_offset as i64 + 現在 < 256 {
                break;
            }
        }
        lk_走査 = k;
    }
    // 残りのラベルはまとめて lk_offset だけ後ろへずらす（mf.web の最後の while）。
    if lk_offset > 0 {
        while lk_走査 > 0 {
            let 文字 = ラベル[lk_走査 - 1].1;
            if let Some(情報) = 文字情報.get_mut(&文字) {
                情報.1 += lk_offset;
            }
            lk_走査 -= 1;
        }
    }
    if let Some(左) = 資料.左境界 {
        let 位置 = 左 + lk_offset;
        命令群.push([255, 0, (位置 / 256) as u8, (位置 % 256) as u8]);
    }
    let 転送群 = if lk_started {
        vec![[255, 右境界.unwrap_or(0), 0, 0]]
    } else {
        let mut 転送 = Vec::new();
        let mut ポインタ = ラベル.len();
        for _ in 0..lk_offset {
            let 位置 = if ポインタ == 0 {
                -1
            } else {
                ラベル[ポインタ - 1].0 as i64
            };
            let (先, 次) = match 右境界 {
                Some(文字) => (255_u8, 文字),
                None => (254, 0),
            };
            let 目標 = 位置 + lk_offset as i64;
            転送.push([先, 次, ((目標 >> 8) & 255) as u8, (目標 & 255) as u8]);
            loop {
                if ポインタ == 0 {
                    break;
                }
                ポインタ -= 1;
                let 次位置 = if ポインタ == 0 {
                    -1
                } else {
                    ラベル[ポインタ - 1].0 as i64
                };
                if 次位置 < 位置 {
                    break;
                }
            }
        }
        転送
    };

    let nc = usize::from(ec) + 1 - usize::from(bc);
    let (nw, nh, nd, ni) = (幅表.len(), 高さ表.len(), 深さ表.len(), 斜体表.len());
    let nl = 命令群.len();
    let nk = カーン群.len();
    let ne = 資料
        .拡張片
        .keys()
        .map(|k| usize::from(*k) + 1)
        .max()
        .unwrap_or(0);
    let np = パラメータ.len();
    let lf = 6 + lh + nc + nw + nh + nd + ni + nl + 転送群.len() + nk + ne + np;
    if lf >= 1 << 15 {
        return Err(字体データ不正("TFMの語数が15ビットを超えました"));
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
        nw,
        nh,
        nd,
        ni,
        nl + 転送群.len(),
        nk,
        ne,
        np,
    ] {
        二バイト(&mut 出, 値);
    }
    for 桁 in ヘッダ.iter().take(4 * lh) {
        let 値 = if *桁 < 0 { 0 } else { *桁 };
        出.push(
            u8::try_from(値)
                .map_err(|_| 字体データ不正("headerbyteが8ビットを超えています"))?,
        );
    }
    let 字形ごとの寸法: std::collections::BTreeMap<u8, (i32, i32, i32)> = 字形群
        .iter()
        .map(|字形| {
            Ok((
                字形.文字,
                (
                    寸法をfixへ(字形.幅, 設定.設計寸法)?,
                    寸法をfixへ(字形.高さ, 設定.設計寸法)?,
                    寸法をfixへ(字形.深さ, 設定.設計寸法)?,
                ),
            ))
        })
        .collect::<結果<_>>()?;
    for コード in bc..=ec {
        let Some((幅, 高さ, 深さ)) = 字形ごとの寸法.get(&コード) else {
            出.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        };
        let 高 = 高さ索引[高さ];
        let 深 = 深さ索引[深さ];
        let (タグ, 残り) = 文字情報.get(&コード).copied().unwrap_or((0, 0));
        let 残り = u8::try_from(残り)
            .map_err(|_| 字体データ不正("合字の残り位置が8ビットを超えています"))?;
        出.push(幅索引[幅] as u8);
        出.push(((高 as u8) << 4) | 深 as u8);
        出.push(タグ);
        出.push(残り);
    }
    for 表 in [&幅表, &高さ表, &深さ表, &斜体表] {
        for 値 in 表 {
            出.extend_from_slice(&値.to_be_bytes());
        }
    }
    for 命令 in &転送群 {
        出.extend_from_slice(命令);
    }
    for 命令 in &命令群 {
        出.extend_from_slice(命令);
    }
    for 値 in カーン群 {
        出.extend_from_slice(&値.to_be_bytes());
    }
    for 番号 in 0..ne {
        出.extend_from_slice(&資料.拡張片.get(&(番号 as u8)).copied().unwrap_or([0; 4]));
    }
    for 値 in パラメータ {
        出.extend_from_slice(&値.to_be_bytes());
    }
    Ok(出)
}

#[cfg(test)]
mod tests {
    use super::*;
    const CM: &[u8] = include_bytes!("../upstream/cm/cmr10.tfm");
    #[test]
    fn 既知の字体寸法を読む() {
        let f = フォント::読み込む("cmr10".into(), CM).unwrap();
        assert_eq!(f.検査値, 0x4bf16079);
        assert_eq!(f.設計寸法, 655360);
        assert_eq!(f.語間(), 218453);
        assert_eq!(f.字形寸法を得る('H').unwrap().幅, 491521);
        // Raw cmr10 kern fix_word fffe38e3 at 10pt, with store_scaled's floor.
        assert_eq!(
            f.命令を得る(Some(b'A'), Some(b'V')).unwrap(),
            Some(TFM命令::カーン(-72819))
        );
        assert_eq!(
            f.命令を得る(Some(b'f'), Some(b'i')).unwrap(),
            Some(TFM命令::合字 {
                operation: 0,
                replacement: 12
            })
        );
        assert_eq!(f.命令を得る(Some(b'H'), Some(b'e')).unwrap(), None);
    }
    #[test]
    fn 切詰めと不正添字を診断する() {
        for n in 0..CM.len() {
            assert!(フォント::読み込む("cmr10".into(), &CM[..n]).is_err());
        }
        let mut corrupt = CM.to_vec();
        corrupt[(6 + 18) * 4] = 255;
        assert!(フォント::読み込む("cmr10".into(), &corrupt).is_err());
    }
    #[test]
    fn 書き出したtfmを読み戻す() {
        let 字形群 = [
            出力字形 {
                文字: b'A',
                幅: 6 * 65536,
                高さ: 7 * 65536,
                深さ: 0,
            },
            出力字形 {
                文字: b'B',
                幅: 6 * 65536,
                高さ: 5 * 65536,
                深さ: 65536,
            },
            出力字形 {
                文字: b'Z',
                幅: 0,
                高さ: 0,
                深さ: 0,
            },
        ];
        let 設定 = 出力設定 {
            設計寸法: 10 * 65536,
            検査値: None,
            パラメータ: vec![0, 3 * 65536],
            メトリック: メトリック設定::default(),
        };
        let 出 = 書き出す(&字形群, &設定).unwrap();
        let f = フォント::読み込む("試験".into(), &出).unwrap();
        assert_eq!(f.設計寸法, 10 * 65536);
        assert_eq!(f.語間(), 3 * 65536);
        assert_ne!(f.検査値, 0);
        for 字形 in 字形群 {
            let 読 = f.字形寸法を得る(char::from(字形.文字)).unwrap();
            assert!((読.幅 - 字形.幅).abs() <= 1, "{:?}", 字形);
            assert!((読.高さ - 字形.高さ).abs() <= 1, "{:?}", 字形);
            assert!((読.深さ - 字形.深さ).abs() <= 1, "{:?}", 字形);
        }
    }

    #[test]
    fn 書き出しの不正な寸法と重複を診断する() {
        let 字形 = 出力字形 {
            文字: b'A',
            幅: 65536,
            高さ: 65536,
            深さ: 0,
        };
        let 設定 = 出力設定 {
            設計寸法: 10 * 65536,
            検査値: None,
            パラメータ: Vec::new(),
            メトリック: メトリック設定::default(),
        };
        assert!(書き出す(&[字形, 字形], &設定).is_err());
        assert!(
            書き出す(
                &[出力字形 {
                    幅: 200 * 65536,
                    ..字形
                }],
                &設定
            )
            .is_err()
        );
        assert!(
            書き出す(
                &[字形],
                &出力設定 { 設計寸法: 0, ..設定.clone() }
            )
            .is_err()
        );
    }

    #[test]
    fn 負の寸法と大サイズの換算() {
        assert_eq!(
            寸法を換算((-524288_i32).to_be_bytes(), 655360).unwrap(),
            -327680
        );
        assert_eq!(
            寸法を換算(1048576_i32.to_be_bytes(), (1 << 23) + 1).unwrap(),
            1 << 23
        );
    }

    /// header・lig/kern・kern・fontdimen を付けた TFM を読み戻す。
    #[test]
    fn 合字とカーンとヘッダを書き出す() {
        let 字形群 = [
            出力字形 {
                文字: b'A',
                幅: 6 * 65536,
                高さ: 7 * 65536,
                深さ: 0,
            },
            出力字形 {
                文字: b'B',
                幅: 5 * 65536,
                高さ: 7 * 65536,
                深さ: 0,
            },
            出力字形 {
                文字: b'C',
                幅: 4 * 65536,
                高さ: 7 * 65536,
                深さ: 0,
            },
        ];
        let 設定 = 出力設定 {
            設計寸法: 10 * 65536,
            検査値: None,
            パラメータ: vec![0, 3 * 65536, 2 * 65536],
            メトリック: メトリック設定 {
                ヘッダ: std::collections::BTreeMap::from([(9, b'H'), (10, b'i')]),
                文字情報: std::collections::BTreeMap::from([(b'A', (1, 1)), (b'B', (1, 4))]),
                ラベル群: vec![(1, b'A'), (4, b'B')],
                合字命令: vec![
                    [128, b'C', 128, 0],
                    [0, b'B', 0, b'C'],
                    [128, b'C', 128, 0],
                    [128, b'B', 128, 0],
                    [128, b'C', 128, 1],
                    [128, b'C', 128, 0],
                ],
                カーン群: vec![-65536, 3 * 65536],
                右境界: Some(b'C'),
                左境界: Some(3),
                拡張片: Default::default(),
            },
        };
        let 出 = 書き出す(&字形群, &設定).unwrap();
        let f = フォント::読み込む("試験".into(), &出).unwrap();
        assert_eq!(f.ヘッダ()[0], <[u8; 4]>::try_from(&出[24..28]).unwrap());
        assert_eq!(&f.ヘッダ()[2][..2], b"Hi");
        // 左境界の植え込みと右境界の前置きが入る。
        assert_eq!(
            f.命令を得る(Some(b'A'), Some(b'B')).unwrap(),
            Some(TFM命令::合字 {
                operation: 0,
                replacement: b'C'
            })
        );
        let カーン = |a: u8, b: u8| match f.命令を得る(Some(a), Some(b)).unwrap() {
            Some(TFM命令::カーン(v)) => v,
            other => panic!("{other:?}"),
        };
        assert!((カーン(b'A', b'C') + 65536).abs() <= 1);
        assert!((カーン(b'B', b'C') - 3 * 65536).abs() <= 1);
        assert_eq!(f.パラメータ(1), 0);
        assert!((f.パラメータ(2) - 3 * 65536).abs() <= 1);
        assert!((f.パラメータ(3) - 2 * 65536).abs() <= 1);
    }
}
