//! tex.web: main_control、begin_box、package、hpack/vpackage、scan_dimen/scan_glue。
//! 展開と実行を分け、未対応の段落組版を近似しない。
use crate::{
    エラー,
    合字::{self, 元文字, 字形, 組版要素},
    字句::{トークン, 文字分類, 種別},
    字幅::{TFM命令, フォント, 大きさ指定},
    展開::{
        マクロ定義, 入力片, 区切り要素, 実行片, 展開器, 展開記録, 置換要素
    },
    形式::形式,
    書き出し::{ログ, 書き出し先, 端末, 記録, 診断, 診断種},
    状態::{
        グルーパラメタ, ゼログルー, トークン列表パラメタ, モード, モード種, レジスタ値,
        レジスタ演算種, レジスタ種, 分数種, 原始命令, 可変族コード, 寸法パラメタ, 意味, 数式原子種,
        数式限界種, 整数パラメタ, 最終項目種, 状態,
    },
    結果,
};
use std::{collections::VecDeque, rc::Rc};

pub const MAX_DIMEN: i32 = (1 << 30) - 1;
/// tex.webのnull_flag。未指定の走行寸法を表す。
const NULL_FLAG: i32 = -(1 << 30);
/// tex.webのunity。1ptのscaled値。
pub(crate) const UNITY: i32 = 65536;
/// tex.webのdefault_rule。0.4pt。
const 既定罫: i32 = 26214;

/// グルーの無限次数。tex.webのnormal/fil/fill/filll。
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum 次数 {
    通常,
    fil,
    fill,
    filll,
}

impl 次数 {
    fn 番号(self) -> usize {
        self as usize
    }
    fn 最高(合計: &[i64; 4]) -> 次数 {
        for 次数 in [次数::filll, 次数::fill, 次数::fil] {
            if 合計[次数.番号()] != 0 {
                return 次数;
            }
        }
        次数::通常
    }
}

/// tex.webのglue specification。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct グルー仕様 {
    pub 幅: i32,
    pub 伸び: i32,
    pub 縮み: i32,
    pub 伸び次数: 次数,
    pub 縮み次数: 次数,
}

impl グルー仕様 {
    fn 新規(幅: i32) -> Self {
        Self {
            幅,
            伸び: 0,
            縮み: 0,
            伸び次数: 次数::通常,
            縮み次数: 次数::通常,
        }
    }
    fn 無限(次数: 次数, 縮みも: bool) -> Self {
        Self {
            幅: 0,
            伸び: UNITY,
            縮み: if 縮みも { UNITY } else { 0 },
            伸び次数: 次数,
            縮み次数: if 縮みも { 次数 } else { 次数::通常 },
        }
    }
}

/// tex.webのglue_sign。箱の中のグルーをどう調整したか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum グルー符号 {
    通常,
    伸び,
    縮み,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 箱種 {
    横,
    縦,
}

/// tex.webのrule node。Noneは走行寸法（null_flag）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 罫 {
    pub 幅: Option<i32>,
    pub 高さ: Option<i32>,
    pub 深さ: Option<i32>,
}

// ---- 数式（tex.web §34〜36 の部分集合）----

/// tex.webのmath style。偶数が通常、奇数がcramped。
const 表示様式: i32 = 0;
const 本文様式: i32 = 2;
const スクリプト様式: i32 = 4;
const 詰め様式: i32 = 1;

fn 詰めた様式(s: i32) -> i32 {
    2 * (s / 2) + 詰め様式
}
fn 下付様式(s: i32) -> i32 {
    2 * (s / 4) + スクリプト様式 + 詰め様式
}
fn 上付様式(s: i32) -> i32 {
    2 * (s / 4) + スクリプト様式 + (s % 2)
}
fn 分子様式(s: i32) -> i32 {
    s + 2 - 2 * (s / 6)
}
fn 分母様式(s: i32) -> i32 {
    2 * (s / 2) + 詰め様式 + 2 - 2 * (s / 6)
}
/// 様式に対応する大きさ（0=本文、1=スクリプト、2=スクリプトスクリプト）。
fn 様式の大きさ(s: i32) -> usize {
    if s < スクリプト様式 {
        0
    } else {
        ((s - 本文様式) / 2) as usize
    }
}

fn half(x: i32) -> i32 {
    tex_half(i64::from(x)) as i32
}

/// tex.webのhalf。奇数のときは正の無限大向きに丸める。
fn tex_half(x: i64) -> i64 {
    if x % 2 != 0 { (x + 1) / 2 } else { x / 2 }
}

/// 直前の原子が二項演算子なら通常原子へ直す。tex.web の
/// @<Convert \(a)a final |bin_noad| to an |ord_noad|@>。ノードと様式は飛ばす。
fn 直前の二項を通常に(一巡: &mut [一巡節]) {
    for 節 in 一巡.iter_mut().rev() {
        match 節 {
            一巡節::原子 { 種, .. } => {
                if *種 == 数式原子種::二項 {
                    *種 = 数式原子種::通常;
                }
                return;
            }
            一巡節::境界 { .. } => return,
            一巡節::様式(_) | 一巡節::ノード(_) => {}
        }
    }
}

/// 一つの noad の hlist を詰め、全体の最大高さ・最大深さを更新する。
/// tex.web の hpack と同じく last_badness も更新する。
fn 最大寸法を更新(
    最大高: &mut i32,
    最大深: &mut i32,
    最終不満度: &mut i32,
    中身: &[ノード],
    字体群: &[フォント],
) -> 結果<()> {
    let z = hpack(中身.to_vec(), 0, 仕様種::追加, 字体群)?;
    *最終不満度 = z.不満度;
    if z.高さ > *最大高 {
        *最大高 = z.高さ;
    }
    if z.深さ > *最大深 {
        *最大深 = z.深さ;
    }
    Ok(())
}

/// tex.webのx_over_n。0方向へ切り捨てる。
fn x_over_n(x: i32, n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    // 原典どおり、符号は x だけを見る（n を負にしても商は変わらない）。
    let (x, n) = if n < 0 { (-x, -n) } else { (x, n) };
    if x >= 0 { x / n } else { -((-x) / n) }
}

/// レジスタの和。32ビットを超えたら診断する。
fn 足す(前: i32, 値: i32) -> 結果<i32> {
    i32::try_from(i64::from(前) + i64::from(値))
        .map_err(|_| エラー::新規("算術が範囲を超えました"))
}

/// tex.webのmult_and_add。積が最大値を超えたら診断する。
fn 掛ける(前: i32, 値: i32, 最大: i64) -> 結果<i32> {
    let 積 = i64::from(前) * i64::from(値);
    if !(-最大..=最大).contains(&積) {
        return Err(エラー::新規("算術が範囲を超えました"));
    }
    Ok(積 as i32)
}

/// tex.webのx_over_n。0除算は診断する。
fn 割る(x: i32, n: i32) -> 結果<i32> {
    if n == 0 {
        return Err(エラー::新規("0 では割れません"));
    }
    if x == i32::MIN && n < 0 {
        return Err(エラー::新規("算術が範囲を超えました"));
    }
    Ok(x_over_n(x, n))
}

/// tex.webの「Compute the sum of two glue specs」。
fn グルーを足す(左: グルー仕様, 右: グルー仕様) -> 結果<グルー仕様> {
    let mut 和 = 左;
    和.幅 = 足す(左.幅, 右.幅)?;
    if 和.伸び == 0 {
        和.伸び次数 = 次数::通常;
    }
    if 和.伸び次数 == 右.伸び次数 {
        和.伸び = 足す(和.伸び, 右.伸び)?;
    } else if 和.伸び次数 < 右.伸び次数 && 右.伸び != 0 {
        和.伸び = 右.伸び;
        和.伸び次数 = 右.伸び次数;
    }
    if 和.縮み == 0 {
        和.縮み次数 = 次数::通常;
    }
    if 和.縮み次数 == 右.縮み次数 {
        和.縮み = 足す(和.縮み, 右.縮み)?;
    } else if 和.縮み次数 < 右.縮み次数 && 右.縮み != 0 {
        和.縮み = 右.縮み;
        和.縮み次数 = 右.縮み次数;
    }
    Ok(和)
}

fn グルーを掛ける(g: グルー仕様, n: i32) -> 結果<グルー仕様> {
    Ok(グルー仕様 {
        幅: 掛ける(g.幅, n, i64::from(MAX_DIMEN))?,
        伸び: 掛ける(g.伸び, n, i64::from(MAX_DIMEN))?,
        縮み: 掛ける(g.縮み, n, i64::from(MAX_DIMEN))?,
        伸び次数: g.伸び次数,
        縮み次数: g.縮み次数,
    })
}

fn グルーを割る(g: グルー仕様, n: i32) -> 結果<グルー仕様> {
    Ok(グルー仕様 {
        幅: 割る(g.幅, n)?,
        伸び: 割る(g.伸び, n)?,
        縮み: 割る(g.縮み, n)?,
        伸び次数: g.伸び次数,
        縮み次数: g.縮み次数,
    })
}

/// tex.webのxn_over_d。1.5精度の乗除算。
fn xn_over_d(x: i32, n: i32, d: i32) -> i32 {
    const 基底: i64 = 1 << 20;
    if d == 0 {
        return 0;
    }
    let 正 = x >= 0;
    let x = i64::from(x).abs();
    let n = i64::from(n);
    let d = i64::from(d);
    let t = (x % 基底) * n;
    let u = (x / 基底) * n + (t / 基底);
    let v = (u % d) * 基底 + (t % 基底);
    let u = 基底 * (u / d) + (v / d);
    let u = i32::try_from(u).unwrap_or(if 正 { i32::MAX } else { i32::MIN });
    if 正 { u } else { -u }
}

/// tex.webのdelimiter field。小さい方と大きい方の族・文字を持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 区切 {
    pub 小族: u8,
    pub 小文字: u8,
    pub 大族: u8,
    pub 大文字: u8,
}

impl 区切 {
    /// 24ビットの区切りコードを4欄へ分ける。tex.webのscan_delimiter。
    fn コードから(値: i32) -> Self {
        Self {
            小族: ((値 >> 20) & 0xF) as u8,
            小文字: ((値 >> 12) & 0xFF) as u8,
            大族: ((値 >> 8) & 0xF) as u8,
            大文字: (値 & 0xFF) as u8,
        }
    }
}

/// tex.webのmath_type。noadの一つの欄。
#[derive(Debug, Clone)]
pub enum 数式場 {
    空,
    文字 {
        族: u8,
        文字: u8,
        本文文字: bool,
    },
    箱(箱),
    リスト(Vec<数式節>),
    /// accent_noadの核。族・文字のアクセントを核の上に置く。
    アクセント {
        族: u8,
        文字: u8,
        核: Box<数式場>,
    },
    /// radical_noadの核。区切りの根号で核を囲む。
    根号 {
        区切り: 区切,
        核: Box<数式場>,
    },
    /// vcenter_noadの核。軸に合わせて縦に中央揃えする箱。
    中央箱(箱),
}

impl 数式場 {
    fn 空か(&self) -> bool {
        matches!(self, 数式場::空)
    }
}

/// 数式グルーの種類。tex.webのsubtype。
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 数式グルー種 {
    通常,
    mu,
    条件,
}

/// tex.webのmlistの要素。noadとノードを共通の列にしたもの。
#[derive(Debug, Clone)]
pub enum 数式節 {
    原子 {
        種: 数式原子種,
        核: 数式場,
        下: 数式場,
        上: 数式場,
        限界: 数式限界種,
    },
    分数 {
        分子: Vec<数式節>,
        分母: Vec<数式節>,
        /// Noneはdefault_rule_thickness。
        線幅: Option<i32>,
        /// \overwithdelims などの左の区切り。None は区切りなし。
        左区切り: Option<区切>,
        /// \overwithdelims などの右の区切り。None は区切りなし。
        右区切り: Option<区切>,
    },
    /// \mathchoice。現在の様式に応じて四つの mlist の一つを使う。
    選択 {
        表示: Vec<数式節>,
        本文: Vec<数式節>,
        スクリプト: Vec<数式節>,
        スクリプトスクリプト: Vec<数式節>,
    },
    上線 {
        核: 数式場,
    },
    下線 {
        核: 数式場,
    },
    /// left_noad と right_noad。\left と \right の区切り。
    境界 {
        左: bool,
        区切り: 区切,
    },
    様式(i32),
    グルー {
        仕様: グルー仕様,
        種類: 数式グルー種,
    },
    カーン {
        量: i32,
        mu: bool,
    },
    罰金(i32),
    /// whatsit（\special）。DVIのxxx命令として出す内容。
    特別(Vec<u8>),
}

/// 数式を読む終端。
#[derive(Clone, Copy, PartialEq, Eq)]
enum 数式終端 {
    数式(bool),
    群,
    /// \right。\left の内側を読む。
    右,
}

/// 数式リストを読んだ結果。表示数式の式番号（\eqno・\leqno）を含む。
struct 読んだ数式 {
    列: Vec<数式節>,
    /// (左に置くか, 式番号の mlist)。
    式番号: Option<(bool, Vec<数式節>)>,
}

/// 読み途中の分数。分子と、罫の太さ・左右の区切りを持つ。
struct 分数指定 {
    分子: Vec<数式節>,
    線幅: Option<i32>,
    左区切り: Option<区切>,
    右区切り: Option<区切>,
}

#[derive(Debug, Clone)]
pub enum ノード {
    文字 {
        字体: usize,
        文字: char,
    },
    合字 {
        字体: usize,
        字形: 字形,
    },
    グルー(グルー仕様),
    /// tex.webのkern node。明示は`\kern`、暗黙は合字・カーニング由来。
    カーン {
        量: i32,
        明示: bool,
    },
    罫(罫),
    箱(箱),
    /// tex.webのpenalty node。
    ペナルティ(i32),
    /// tex.webのwhatsit node（special_node）。DVIのxxx命令として出す内容。
    /// 原典はトークン列をwhatsitへ持ち、shipout時にshow_token_listで文字列へ
    /// 変える。knutexはDVIを実行後に書くため、走査した時点の状態で文字列にして
    /// 持つ（内容は\specialの走査時に展開済みである）。
    特別 { 内容: Vec<u8> },
}

/// tex.webのbox node。寸法に加え、hpack/vpackageが決めたグルー設定を持つ。
#[derive(Debug, Clone)]
pub struct 箱 {
    pub 種: 箱種,
    pub 節群: Vec<ノード>,
    pub 幅: i32,
    pub 高さ: i32,
    pub 深さ: i32,
    pub グルー符号: グルー符号,
    pub グルー次数: 次数,
    /// tex.webのglue_set。実数版の原典と同じく倍精度で持つ。
    pub グルー比: f64,
    /// tex.webのlast_badness。
    pub 不満度: i32,
    /// tex.webのshift_amount。親リストの中での移動量。
    pub 移動量: i32,
}

impl Default for 箱 {
    fn default() -> Self {
        Self {
            種: 箱種::横,
            節群: Vec::new(),
            幅: 0,
            高さ: 0,
            深さ: 0,
            グルー符号: グルー符号::通常,
            グルー次数: 次数::通常,
            グルー比: 0.0,
            不満度: 0,
            移動量: 0,
        }
    }
}

#[derive(Debug)]
pub struct 文書 {
    pub 字体群: Vec<フォント>,
    pub ページ群: Vec<箱>,
    pub マクロ定義: Vec<Rc<マクロ定義>>,
    pub 展開記録: Vec<展開記録>,
    /// \show・\showthe・\message などの診断。原典の端末・ログへの表示に対応する。
    pub 診断: Vec<診断>,
    /// tex.web の mag。DVI の前文に書く拡大率（1000分の1）。
    pub 倍率: i32,
}

/// shipout まで保留する `\openout`・`\write`・`\closeout`。
#[derive(Debug)]
enum 書き出し節 {
    開く {
        流れ: u8,
        名前: String,
    },
    書く {
        流れ: u8,
        トークン列: Vec<入力片>,
    },
    閉じる {
        流れ: u8,
    },
}

/// tex.webのhpack/vpackageに渡す箱の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum 仕様種 {
    正確,
    追加,
}

fn 収める(値: i64) -> 結果<i32> {
    i32::try_from(値).map_err(|_| エラー::新規("箱の寸法が扱える範囲を超えました"))
}

/// tex.webのbadness。tは必要な量、sは伸縮の合計。
fn 不満度を計算(t: i64, s: i64) -> i32 {
    const 無限不満: i32 = 10000;
    if t == 0 {
        return 0;
    }
    if s <= 0 {
        return 無限不満;
    }
    let r = if t <= 7_230_584 {
        t * 297 / s
    } else if s >= 1_663_497 {
        t / (s / 297)
    } else {
        t
    };
    if r > 1290 {
        無限不満
    } else {
        ((r * r * r + 131_072) / 262_144) as i32
    }
}

/// tex.webの@<Determine the value of |width(r)| and the appropriate glue
/// setting...@>。自然な寸法と目標から、最終寸法とグルー設定を決める。
fn グルーを設定する(
    箱: &mut 箱,
    自然: i64,
    mut 目標: i64,
    仕様: 仕様種,
    伸び合計: &[i64; 4],
    縮み合計: &[i64; 4],
) -> 結果<i32> {
    if 仕様 == 仕様種::追加 {
        目標 += 自然;
    }
    let 寸法 = 収める(目標)?;
    let 過剰 = 目標 - 自然;
    箱.グルー符号 = グルー符号::通常;
    箱.グルー次数 = 次数::通常;
    箱.グルー比 = 0.0;
    箱.不満度 = 0;
    if 過剰 == 0 {
        return Ok(寸法);
    }
    if 過剰 > 0 {
        let o = 次数::最高(伸び合計);
        箱.グルー次数 = o;
        箱.グルー符号 = グルー符号::伸び;
        if 伸び合計[o.番号()] != 0 {
            箱.グルー比 = 過剰 as f64 / 伸び合計[o.番号()] as f64;
        } else {
            箱.グルー符号 = グルー符号::通常;
        }
        if o == 次数::通常 && !箱.節群.is_empty() {
            箱.不満度 = 不満度を計算(過剰, 伸び合計[0]);
        }
    } else {
        let o = 次数::最高(縮み合計);
        箱.グルー次数 = o;
        箱.グルー符号 = グルー符号::縮み;
        if 縮み合計[o.番号()] != 0 {
            箱.グルー比 = (-過剰) as f64 / 縮み合計[o.番号()] as f64;
        } else {
            箱.グルー符号 = グルー符号::通常;
        }
        if 縮み合計[o.番号()] < -過剰 && o == 次数::通常 && !箱.節群.is_empty() {
            箱.不満度 = 1_000_000;
            箱.グルー比 = 1.0;
        } else if o == 次数::通常 && !箱.節群.is_empty() {
            箱.不満度 = 不満度を計算(-過剰, 縮み合計[0]);
        }
    }
    Ok(寸法)
}

/// tex.webのhpack。
fn hpack(
    節群: Vec<ノード>, w: i64, 仕様: 仕様種, 字体群: &[フォント]
) -> 結果<箱> {
    let mut 高さ = 0_i64;
    let mut 深さ = 0_i64;
    let mut 自然幅 = 0_i64;
    let mut 伸び合計 = [0_i64; 4];
    let mut 縮み合計 = [0_i64; 4];
    for 節 in &節群 {
        match 節 {
            ノード::文字 { 字体, 文字 } => {
                let 寸法 = 字体群[*字体].字形寸法を得る(*文字)?;
                自然幅 += i64::from(寸法.幅);
                高さ = 高さ.max(i64::from(寸法.高さ));
                深さ = 深さ.max(i64::from(寸法.深さ));
            }
            ノード::合字 { 字体, 字形 } => {
                let 寸法 = 字体群[*字体].字形寸法を得る(char::from(字形.文字))?;
                自然幅 += i64::from(寸法.幅);
                高さ = 高さ.max(i64::from(寸法.高さ));
                深さ = 深さ.max(i64::from(寸法.深さ));
            }
            ノード::グルー(g) => {
                自然幅 += i64::from(g.幅);
                伸び合計[g.伸び次数.番号()] += i64::from(g.伸び);
                縮み合計[g.縮み次数.番号()] += i64::from(g.縮み);
            }
            ノード::カーン { 量, .. } => 自然幅 += i64::from(*量),
            ノード::ペナルティ(_) => {}
            // tex.web の hpack は whatsit を do_nothing として扱う。
            ノード::特別 { .. } => {}
            ノード::罫(罫) => {
                自然幅 += i64::from(罫.幅.unwrap_or(NULL_FLAG));
                高さ = 高さ.max(i64::from(罫.高さ.unwrap_or(NULL_FLAG)));
                深さ = 深さ.max(i64::from(罫.深さ.unwrap_or(NULL_FLAG)));
            }
            ノード::箱(箱) => {
                自然幅 += i64::from(箱.幅);
                // tex.web の hpack は shift_amount を高さ・深さへ回す。
                let 移動 = i64::from(箱.移動量);
                高さ = 高さ.max(i64::from(箱.高さ) - 移動);
                深さ = 深さ.max(i64::from(箱.深さ) + 移動);
            }
        }
    }
    let mut 箱 = 箱 {
        種: 箱種::横,
        節群,
        高さ: 収める(高さ)?,
        深さ: 収める(深さ)?,
        ..箱::default()
    };
    箱.幅 = グルーを設定する(&mut 箱, 自然幅, w, 仕様, &伸び合計, &縮み合計)?;
    Ok(箱)
}

/// tex.webのvpackage。lは最大深さ（\boxmaxdepth）。
fn vpackage(節群: Vec<ノード>, h: i64, 仕様: 仕様種, l: i64) -> 結果<箱> {
    let mut 幅 = 0_i64;
    let mut 深さ = 0_i64;
    let mut 自然高 = 0_i64;
    let mut 伸び合計 = [0_i64; 4];
    let mut 縮み合計 = [0_i64; 4];
    for 節 in &節群 {
        match 節 {
            ノード::箱(箱) => {
                自然高 += 深さ + i64::from(箱.高さ);
                深さ = i64::from(箱.深さ);
                // tex.web の vpackage は shift_amount を幅へ回す。
                幅 = 幅.max(i64::from(箱.幅) + i64::from(箱.移動量));
            }
            ノード::罫(罫) => {
                自然高 += 深さ + i64::from(罫.高さ.unwrap_or(NULL_FLAG));
                深さ = i64::from(罫.深さ.unwrap_or(NULL_FLAG));
                幅 = 幅.max(i64::from(罫.幅.unwrap_or(NULL_FLAG)));
            }
            ノード::グルー(g) => {
                自然高 += 深さ;
                深さ = 0;
                自然高 += i64::from(g.幅);
                伸び合計[g.伸び次数.番号()] += i64::from(g.伸び);
                縮み合計[g.縮み次数.番号()] += i64::from(g.縮み);
            }
            ノード::カーン { 量, .. } => {
                自然高 += 深さ + i64::from(*量);
                深さ = 0;
            }
            ノード::ペナルティ(_) => {}
            // tex.web の vpackage は whatsit を do_nothing として扱う。
            ノード::特別 { .. } => {}
            ノード::文字 { .. } | ノード::合字 { .. } => {
                return Err(エラー::新規("縦箱の中の文字は段落が必要です"));
            }
        }
    }
    let mut 箱 = 箱 {
        種: 箱種::縦,
        節群,
        幅: 収める(幅)?,
        ..箱::default()
    };
    if 深さ > l {
        自然高 += 深さ - l;
        深さ = l;
    }
    箱.深さ = 収める(深さ)?;
    箱.高さ = グルーを設定する(&mut 箱, 自然高, h, 仕様, &伸び合計, &縮み合計)?;
    Ok(箱)
}

/// tex.web §813〜 の line_break が使う定数。
const INF_BAD: i32 = 10000;
const INF_PENALTY: i32 = 10000;
const EJECT_PENALTY: i32 = -10000;
const AWFUL_BAD: i64 = (1 << 30) - 1;
const VERY_LOOSE_FIT: usize = 0;
const LOOSE_FIT: usize = 1;
const DECENT_FIT: usize = 2;
const TIGHT_FIT: usize = 3;
/// tex.webのdeplorable。inf_badより大きくawful_badより小さい。
const DEPLORABLE: i64 = 100_000;

/// 節の高さ。ページ組立は箱と罫だけを見る。
fn 節の高さ(節: &ノード) -> i64 {
    match 節 {
        ノード::箱(箱) => i64::from(箱.高さ),
        ノード::罫(罫) => i64::from(罫.高さ.unwrap_or(NULL_FLAG)),
        _ => 0,
    }
}

/// 節の深さ。
fn 節の深さ(節: &ノード) -> i64 {
    match 節 {
        ノード::箱(箱) => i64::from(箱.深さ),
        ノード::罫(罫) => i64::from(罫.深さ.unwrap_or(NULL_FLAG)),
        _ => 0,
    }
}

/// tex.web §1000〜 のページ組立（build_page と fire_up の部分集合）。
/// 主垂直リストの寄与を現ページへ移し、最良の区切りでページ箱を出す。
/// 挿入・マーク・利用者の出力ルーチンは未対応で、既定の出力は
/// ページ箱をそのまま [`ページ組版::ページ群`] へ積む。
struct ページ組版 {
    現ページ: Vec<ノード>,
    待ち: VecDeque<ノード>,
    /// tex.webのbest_page_break。現ページ内の区切り位置。
    最良区切り: Option<usize>,
    /// tex.webのleast_page_cost。
    最小費用: i64,
    /// tex.webのbest_size。最良の区切りを選んだ時点のpage_goalの写し。
    最良目標: i64,
    ページ群: Vec<箱>,
}

impl ページ組版 {
    fn 新規() -> Self {
        Self {
            現ページ: Vec::new(),
            待ち: VecDeque::new(),
            最良区切り: None,
            最小費用: AWFUL_BAD,
            最良目標: 0,
            ページ群: Vec::new(),
        }
    }

    fn 空(&self) -> bool {
        self.現ページ.is_empty() && self.待ち.is_empty()
    }

    fn 寄与(&mut self, 節: ノード) {
        self.待ち.push_back(節);
    }

    /// tex.webの@<Start a new current page@>と、次の箱でのfreeze_page_specs。
    fn 開始する(&mut self, 状態: &mut 状態) {
        状態.ページ.寸法[0] = i64::from(状態.寸法(寸法パラメタ::ページ高さ));
        状態.ページ.最大深さ = i64::from(状態.寸法(寸法パラメタ::最大深さ));
        状態.ページ.寸法 = [状態.ページ.寸法[0], 0, 0, 0, 0, 0, 0, 0];
        状態.ページ.内容あり = false;
        self.最良区切り = None;
        self.最小費用 = AWFUL_BAD;
        self.最良目標 = 0;
    }

    /// tex.webの@<Make sure that |page_max_depth| is not exceeded@>。
    fn 深さを制限する(&mut self, 状態: &mut 状態) {
        if 状態.ページ.寸法[7] > 状態.ページ.最大深さ {
            状態.ページ.寸法[1] += 状態.ページ.寸法[7] - 状態.ページ.最大深さ;
            状態.ページ.寸法[7] = 状態.ページ.最大深さ;
        }
    }

    /// tex.webの@<Update the current page measurements...@>。
    fn グルーを計上する(&mut self, グルー: グルー仕様, 状態: &mut 状態) {
        状態.ページ.寸法[2 + グルー.伸び次数.番号()] += i64::from(グルー.伸び);
        状態.ページ.寸法[6] += i64::from(グルー.縮み);
        状態.ページ.寸法[1] += 状態.ページ.寸法[7] + i64::from(グルー.幅);
        状態.ページ.寸法[7] = 0;
    }

    /// tex.webの@<Compute the badness, |b|, of the current page...@>。
    fn 不満度(&self, 状態: &状態) -> i64 {
        let 目標 = 状態.ページ.寸法[0];
        let 合計 = 状態.ページ.寸法[1];
        if 合計 < 目標 {
            if 状態.ページ.寸法[3] != 0
                || 状態.ページ.寸法[4] != 0
                || 状態.ページ.寸法[5] != 0
            {
                0
            } else {
                i64::from(不満度を計算(目標 - 合計, 状態.ページ.寸法[2]))
            }
        } else if 合計 - 目標 > 状態.ページ.寸法[6] {
            AWFUL_BAD
        } else {
            i64::from(不満度を計算(合計 - 目標, 状態.ページ.寸法[6]))
        }
    }

    /// 現ページの末尾が、続くグルーの直前で改行を許すか。
    /// tex.webのprecedes_break(page_tail)。箱と罫だけが対象になる。
    fn 直前が区切れる(&self) -> bool {
        // tex.web の precedes_break は whatsit も区切りの直前とみなす。
        matches!(
            self.現ページ.last(),
            Some(ノード::箱(_)) | Some(ノード::罫(_)) | Some(ノード::特別 { .. })
        )
    }

    /// tex.webのbuild_page。寄与を順に現ページへ移す。
    fn 処理する(&mut self, 状態: &mut 状態) -> 結果<()> {
        while let Some(mut 節) = self.待ち.pop_front() {
            let 罰;
            match &節 {
                ノード::箱(_) | ノード::罫(_) => {
                    if !状態.ページ.内容あり {
                        // freeze_page_specs と \topskip の差し込み。
                        self.開始する(状態);
                        状態.ページ.内容あり = true;
                        let 高さ = 節の高さ(&節);
                        let mut 上 = 状態.グルー(グルーパラメタ::トップスキップ);
                        if i64::from(上.幅) > 高さ {
                            上.幅 -= 高さ as i32;
                        } else {
                            上.幅 = 0;
                        }
                        self.待ち.push_front(節);
                        self.待ち.push_front(ノード::グルー(上));
                        continue;
                    }
                    状態.ページ.寸法[1] += 状態.ページ.寸法[7] + 節の高さ(&節);
                    状態.ページ.寸法[7] = 節の深さ(&節);
                    self.深さを制限する(状態);
                    self.現ページ.push(節);
                    continue;
                }
                ノード::グルー(g) => {
                    if !状態.ページ.内容あり {
                        // 空ページの先頭のグルーは捨てる。
                        continue;
                    }
                    let mut g = *g;
                    if g.縮み次数 != 次数::通常 && g.縮み != 0 {
                        // tex.webは無限の縮みを通常次数へ直して続ける。
                        g.縮み次数 = 次数::通常;
                        節 = ノード::グルー(g);
                    }
                    if self.直前が区切れる() {
                        罰 = 0;
                    } else {
                        self.グルーを計上する(g, 状態);
                        self.深さを制限する(状態);
                        self.現ページ.push(節);
                        continue;
                    }
                }
                ノード::カーン { 量, .. } => {
                    if !状態.ページ.内容あり {
                        continue;
                    }
                    // 後続が分かるまでカーンは寄与しない。
                    if self.待ち.is_empty() {
                        self.待ち.push_front(節);
                        return Ok(());
                    }
                    if matches!(self.待ち[0], ノード::グルー(_)) {
                        罰 = 0;
                    } else {
                        状態.ページ.寸法[1] += 状態.ページ.寸法[7] + i64::from(*量);
                        状態.ページ.寸法[7] = 0;
                        self.深さを制限する(状態);
                        self.現ページ.push(節);
                        continue;
                    }
                }
                ノード::ペナルティ(値) => {
                    if !状態.ページ.内容あり {
                        continue;
                    }
                    罰 = *値;
                }
                // tex.web の whatsit は page_contents に関わらず現ページへ
                // リンクする（寸法を変えない）。空のページでも捨てない。
                ノード::特別 { .. } => {
                    self.深さを制限する(状態);
                    self.現ページ.push(節);
                    continue;
                }
                _ => return Err(エラー::新規("主垂直リストに文字が入りました")),
            }
            if 罰 < INF_PENALTY {
                let b = self.不満度(状態);
                let c = if b < AWFUL_BAD {
                    if 罰 <= EJECT_PENALTY {
                        i64::from(罰)
                    } else if b < i64::from(INF_BAD) {
                        b + i64::from(罰)
                    } else {
                        DEPLORABLE
                    }
                } else {
                    b
                };
                if c <= self.最小費用 {
                    self.最良区切り = Some(self.現ページ.len());
                    self.最良目標 = 状態.ページ.寸法[0];
                    self.最小費用 = c;
                }
                if c == AWFUL_BAD || 罰 <= EJECT_PENALTY {
                    self.火を入れる(状態)?;
                    continue;
                }
            }
            match &節 {
                ノード::グルー(g) => self.グルーを計上する(*g, 状態),
                ノード::カーン { 量, .. } => {
                    状態.ページ.寸法[1] += 状態.ページ.寸法[7] + i64::from(*量);
                    状態.ページ.寸法[7] = 0;
                }
                _ => {}
            }
            self.深さを制限する(状態);
            self.現ページ.push(節);
        }
        Ok(())
    }

    /// tex.webのfire_up。最良の区切りで現ページを縦箱に詰めて出し、
    /// 残りを寄与の先頭へ戻して新しいページを始める。
    fn 火を入れる(&mut self, 状態: &mut 状態) -> 結果<()> {
        let 区切り = self.最良区切り.take().unwrap_or(self.現ページ.len());
        let mut 残り = self.現ページ.split_off(区切り);
        if let Some(ノード::ペナルティ(値)) = 残り.first_mut() {
            *値 = INF_PENALTY;
        }
        let 中身 = std::mem::take(&mut self.現ページ);
        let 箱 = vpackage(中身, self.最良目標, 仕様種::正確, 状態.ページ.最大深さ)?;
        状態.最終不満度を設定(箱.不満度);
        self.ページ群.push(箱);
        for 節 in 残り.into_iter().rev() {
            self.待ち.push_front(節);
        }
        // @<Start a new current page@>。寸法は次の箱でfreeze_page_specsする。
        状態.ページ.内容あり = false;
        Ok(())
    }
}

/// 段落の先頭からの累積寸法。改行計算のα・βを求める。
struct 接頭表 {
    幅: Vec<i64>,
    伸び: Vec<[i64; 4]>,
    縮み: Vec<i64>,
}

/// tex.webのactive node。αはこの区切りの「改行直後」の累積値。
#[derive(Clone, Copy)]
struct 能動節 {
    行番号: i32,
    適合度: usize,
    全不満度: i64,
    受動: Option<usize>,
    直後幅: i64,
    直後伸び: [i64; 4],
    直後縮み: i64,
}

/// tex.webのpassive node。最適な区切りの連鎖をたどる。
#[derive(Clone, Copy)]
struct 受動節 {
    位置: usize,
    前: Option<usize>,
}

/// グルーの直前で改行できるか。tex.webのprecedes_breakとkernの扱い。
fn 改行可能位置(節群: &[ノード], 前: usize) -> bool {
    matches!(
        節群[前],
        ノード::文字 { .. }
            | ノード::合字 { .. }
            | ノード::箱(_)
            | ノード::罫(_)
            | ノード::特別 { .. }
            | ノード::カーン { 明示: false, .. }
    )
}

/// tex.webの@<Find an active node with fewest demerits@>とloosenessの調整。
/// 返り値は（選んだ能動節、最良行番号、実際のlooseness）。
fn 最良を選ぶ(能動群: &[能動節], 緩さ: i32) -> (usize, i32, i32) {
    let mut 最良 = 0;
    let mut 最少 = AWFUL_BAD;
    for (i, 節) in 能動群.iter().enumerate() {
        if 節.全不満度 < 最少 {
            最少 = 節.全不満度;
            最良 = i;
        }
    }
    let 基準行 = 能動群[最良].行番号;
    if 緩さ == 0 {
        return (最良, 基準行, 0);
    }
    let mut 実際 = 0;
    let mut 選 = 最良;
    let mut 最少 = 能動群[最良].全不満度;
    for (i, 節) in 能動群.iter().enumerate() {
        let 差 = 節.行番号 - 基準行;
        if (差 < 実際 && 緩さ <= 差) || (差 > 実際 && 緩さ >= 差) {
            実際 = 差;
            選 = i;
            最少 = 節.全不満度;
        } else if 差 == 実際 && 節.全不満度 < 最少 {
            選 = i;
            最少 = 節.全不満度;
        }
    }
    (選, 能動群[選].行番号, 実際)
}

/// 群を読む終端。箱は閉じる組、主垂直リストは`\end`まで読む。
#[derive(Clone, Copy, PartialEq, Eq)]
enum 終端種 {
    閉じる組,
    終了,
}

/// 群を読む結果。
enum 読み終わり {
    閉じた,
    文書終了,
}

/// mlist_to_hlist の第1巡の結果。
enum 一巡節 {
    原子 {
        種: 数式原子種,
        罰: i32,
        中身: Vec<ノード>,
    },
    /// \left と \right。第2巡で大きさを決めて箱にする。
    境界 {
        左: bool,
        区切り: 区切,
    },
    ノード(ノード),
    様式(i32),
}

/// hss グルー。0pt plus 1fil minus 1fil。
fn ssグルー() -> グルー仕様 {
    グルー仕様 {
        幅: 0,
        伸び: UNITY,
        縮み: UNITY,
        伸び次数: 次数::fil,
        縮み次数: 次数::fil,
    }
}

/// 数式節の文字欄を置き換える。原子でなければ何もしない。
fn 文字を置く(列: &mut [数式節], i: usize, 文字: u8) {
    if let Some(数式節::原子 {
        核: 数式場::文字 { 文字: 現在, .. },
        ..
    }) = 列.get_mut(i)
    {
        *現在 = 文字;
    }
}

struct 処理器<'a, F> {
    展開: 展開器,
    状態: 状態,
    字体群: Vec<フォント>,
    /// tex.web の null font。字体群とは別に持ち、最初に読み込む字体より前の
    /// 「最後の字体」として扱う。
    空字体: フォント,
    字体読込: &'a mut F,
    書き出し: &'a mut dyn 書き出し先,
    保留: Vec<書き出し節>,
    /// 流れ 0〜15 が開いているか。
    開いている: [bool; 16],
    終端: usize,
    ページ: ページ組版,
    /// INITEX。`\dump` を許す。
    初期化: bool,
    /// `\dump` が保存した形式。
    形式: Option<形式>,
    /// 診断出力。原典の端末・ログへの表示に相当する。
    診断: Vec<診断>,
    /// いま読んでいる数式リストのモード。表示数式は mmode、行内は -mmode。
    数式モード: モード,
    /// tex.web の pre_display_size。表示数式の直前の行の自然幅。
    表示前寸法: i32,
}

/// 実行の設定。
#[derive(Debug, Clone, Copy, Default)]
pub struct 実行設定 {
    /// INITEX。形式を読み込まずに初期化し、`\dump` を許す。
    pub 初期化: bool,
}

/// 実行の結果。`\dump` があれば形式も返す。
#[derive(Debug)]
pub struct 実行結果 {
    pub 文書: 文書,
    pub 形式: Option<形式>,
}

/// 読込器はTFMのバイト列だけを渡す。TeX環境やパッケージ検索は使わない。
/// `\openout` などの書き出しは残さない。残す場合は [`組版して書き出す`] を使う。
pub fn 組版する(
    入力: &str, 字体読込: impl FnMut(&str) -> 結果<Vec<u8>>
) -> 結果<文書> {
    let mut 記録 = 記録::default();
    組版して書き出す(入力, 字体読込, &mut 記録)
}

/// `\openout`・`\write`・`\closeout` の行き先を指定して組版する。
pub fn 組版して書き出す(
    入力: &str,
    字体読込: impl FnMut(&str) -> 結果<Vec<u8>>,
    書き出し: &mut dyn 書き出し先,
) -> 結果<文書> {
    Ok(実行する(入力, None, 実行設定::default(), 字体読込, 書き出し)?.文書)
}

/// INITEX として実行し、`\dump` された形式を返す。
pub fn 初期化する(
    入力: &str,
    字体読込: impl FnMut(&str) -> 結果<Vec<u8>>,
) -> 結果<(文書, Option<形式>)> {
    let mut 記録 = 記録::default();
    let 結果 = 実行する(入力, None, 実行設定 { 初期化: true }, 字体読込, &mut 記録)?;
    Ok((結果.文書, 結果.形式))
}

/// 形式を読み込んでから組版する。
pub fn 形式から組版する(
    形式: &形式,
    入力: &str,
    字体読込: impl FnMut(&str) -> 結果<Vec<u8>>,
) -> 結果<文書> {
    let mut 記録 = 記録::default();
    Ok(実行する(入力, Some(形式), 実行設定::default(), 字体読込, &mut 記録)?.文書)
}

/// 形式の有無と INITEX の指定を明示して実行する。
pub fn 実行する(
    入力: &str,
    形式: Option<&形式>,
    設定: 実行設定,
    mut 字体読込: impl FnMut(&str) -> 結果<Vec<u8>>,
    書き出し: &mut dyn 書き出し先,
) -> 結果<実行結果> {
    if 形式.is_some() && 設定.初期化 {
        return Err(エラー::新規("INITEX は形式を読み込めません"));
    }
    let (状態, 字体群, マクロ群) = match 形式 {
        Some(形式) => (
            形式.状態().clone(),
            形式.字体群().to_vec(),
            形式.マクロ群().to_vec(),
        ),
        None => (状態::新規(), Vec::new(), Vec::new()),
    };
    let mut 展開 = 展開器::新規(入力);
    展開.定義を引き継ぐ(&マクロ群);
    展開.字体寸法を引き継ぐ(字体群.iter().map(|字体| (字体.全角幅(), 字体.x高さ())));
    let mut 状態 = 状態;
    // モードは形式に保存しない。実行は原典と同じく主垂直リストの vmode から始める。
    状態.モードを設定(モード::縦());
    let mut 処理 = 処理器 {
        展開,
        状態,
        字体群,
        空字体: フォント::空字体(),
        字体読込: &mut 字体読込,
        書き出し,
        保留: Vec::new(),
        開いている: [false; 16],
        終端: 入力.len(),
        ページ: ページ組版::新規(),
        初期化: 設定.初期化,
        形式: None,
        診断: Vec::new(),
        数式モード: モード::数式(),
        表示前寸法: 0,
    };
    let mut 節群 = Vec::new();
    let mut 段落 = None;
    let mut 前深さ = None;
    処理.群を読む(
        箱種::縦,
        &mut 節群,
        &mut 段落,
        &mut 前深さ,
        終端種::終了,
        true,
    )?;
    処理.保留を書き出す()?;
    処理.開いた出力を閉じる()?;
    // 走査中の誤り回復の診断を、処理器の診断の後ろへまとめる。
    let mut 診断 = 処理.診断;
    診断.append(&mut 処理.展開.診断);
    let 倍率 = 処理.状態.整数(整数パラメタ::倍率);
    Ok(実行結果 {
        文書: 文書 {
            字体群: 処理.字体群,
            ページ群: std::mem::take(&mut 処理.ページ.ページ群),
            マクロ定義: 処理.展開.定義記録,
            展開記録: 処理.展開.展開記録,
            診断,
            倍率,
        },
        形式: 処理.形式,
    })
}

fn 未定義エラー(片: &入力片) -> エラー {
    エラー::新規(format!(
        "未定義または未対応の制御綴です: {:?}",
        片.トークン.種別
    ))
    .位置付き(片.位置())
}
fn 割当命令か(値: &意味) -> bool {
    matches!(
        値,
        意味::字体(_)
            | 意味::原始(
                原始命令::字体定義
                    | 原始命令::空字体選択
                    | 原始命令::字体寸法代入
                    | 原始命令::定義
                    | 原始命令::大域定義
                    | 原始命令::展開定義
                    | 原始命令::大域展開定義
                    | 原始命令::意味複写
                    | 原始命令::大域指定
                    | 原始命令::長引数指定
                    | 原始命令::外側指定
                    | 原始命令::対話設定(_)
                    | 原始命令::文字分類代入
                    | 原始命令::整数代入(_)
                    | 原始命令::寸法代入(_)
                    | 原始命令::グルー代入(_)
                    | 原始命令::トークン列表代入(_)
                    | 原始命令::数式コード代入
                    | 原始命令::小文字コード代入
                    | 原始命令::区切りコード代入
                    | 原始命令::スキュー文字代入
                    | 原始命令::ハイフン文字代入
                    | 原始命令::ハイフン例外追加
                    | 原始命令::パターン追加
                    | 原始命令::数式フォント代入(_)
                    | 原始命令::数式グルー代入(_)
                    | 原始命令::レジスタ(_)
                    | 原始命令::レジスタ代入(_, _)
                    | 原始命令::レジスタ定義(_)
                    | 原始命令::数式文字定義
                    | 原始命令::文字定義
                    | 原始命令::レジスタ演算(_)
                    | 原始命令::箱代入
                    | 原始命令::箱寸法(_)
                    | 原始命令::ページ寸法(_)
            )
    )
}

impl<F: FnMut(&str) -> 結果<Vec<u8>>> 処理器<'_, F> {
    fn 読み(&mut self) -> 結果<Option<実行片>> {
        self.展開.展開して読む(&mut self.状態)
    }
    fn 必ず読む(&mut self) -> 結果<実行片> {
        self.展開.必ず展開して読む(&mut self.状態)
    }
    /// 読み掛けのトークン列を入力へ戻す。
    fn 戻す(&mut self, 列: Vec<実行片>) -> 結果<()> {
        self.展開
            .列を戻す(列.into_iter().map(|片| 片.入力).collect())
    }
    fn 空白を飛ばす(&mut self) -> 結果<実行片> {
        loop {
            let 片 = self.必ず読む()?;
            if !matches!(片.意味, 意味::空白) {
                return Ok(片);
            }
        }
    }
    fn 空白等を飛ばす(&mut self) -> 結果<実行片> {
        loop {
            let 片 = self.必ず読む()?;
            if !matches!(片.意味, 意味::空白 | 意味::原始(原始命令::空操作)) {
                return Ok(片);
            }
        }
    }
    fn キーワード(&mut self, 語: &str) -> 結果<bool> {
        self.展開.キーワード(&mut self.状態, 語)
    }
    fn 定義対象を読む(&mut self) -> 結果<(String, 入力片)> {
        loop {
            let 片 = self.展開.必ず生を読む(&self.状態)?;
            if 片.トークン.種別 == 種別::空白 {
                continue;
            }
            if let 種別::制御綴(名前) = &片.トークン.種別 {
                return Ok((名前.clone(), 片));
            }
            return Err(エラー::新規("定義対象には制御綴が必要です").位置付き(片.位置()));
        }
    }
    fn 割り当てる(&mut self, mut 片: 実行片) -> 結果<()> {
        let mut 大域 = false;
        let mut 長い = false;
        let mut 外側 = false;
        loop {
            match 片.意味 {
                意味::原始(原始命令::大域指定) => 大域 = true,
                意味::原始(原始命令::長引数指定) => 長い = true,
                意味::原始(原始命令::外側指定) => 外側 = true,
                _ => break,
            }
            片 = self.空白等を飛ばす()?;
        }
        if (長い || 外側)
            && !matches!(
                片.意味,
                意味::原始(
                    原始命令::定義
                        | 原始命令::大域定義
                        | 原始命令::展開定義
                        | 原始命令::大域展開定義
                )
            )
        {
            return Err(
                エラー::新規("\\longと\\outerはマクロ定義にのみ指定できます")
                    .位置付き(片.入力.位置()),
            );
        }
        match 片.意味 {
            意味::原始(
                原始命令::定義 | 原始命令::大域定義 | 原始命令::展開定義 | 原始命令::大域展開定義,
            ) => {
                let 大域 = 大域
                    || matches!(
                        片.意味,
                        意味::原始(原始命令::大域定義 | 原始命令::大域展開定義)
                    );
                let xpand = matches!(
                    片.意味,
                    意味::原始(原始命令::展開定義 | 原始命令::大域展開定義)
                );
                let (名前, 位置) = self.定義対象を読む()?;
                let 定義 = self.展開.定義を読む(
                    &mut self.状態,
                    名前.clone(),
                    位置,
                    長い,
                    外側,
                    xpand,
                )?;
                self.状態.定義する(名前, 意味::マクロ(定義), 大域);
                Ok(())
            }
            意味::原始(原始命令::意味複写) => self.意味を複写する(大域),
            意味::原始(原始命令::対話設定(程度)) => {
                // tex.web の new_interaction。大域変数なので \global の有無によらない。
                self.状態.対話程度を設定(程度);
                Ok(())
            }
            意味::原始(原始命令::字体定義) => self.字体を定義する(大域),
            意味::原始(原始命令::空字体選択) => {
                self.状態.空字体を選ぶ(大域);
                Ok(())
            }
            意味::原始(原始命令::字体寸法代入) => {
                self.字体寸法を代入する(片.入力.位置())
            }
            意味::原始(原始命令::文字分類代入) => {
                self.文字分類を代入する(大域, 片.入力.位置())
            }
            意味::原始(原始命令::整数代入(パラメタ)) => {
                self.等号を飛ばす()?;
                let 値 = self.整数を読む(片.入力.位置())?;
                let 値 = i32::try_from(値).map_err(|_| {
                    エラー::新規("整数パラメータが32ビットの範囲を超えました")
                        .位置付き(片.入力.位置())
                })?;
                self.状態.整数を設定(パラメタ, 値, 大域);
                Ok(())
            }
            意味::原始(原始命令::寸法代入(パラメタ)) => {
                self.等号を飛ばす()?;
                let (値, _) = self.寸法を読む(false)?;
                self.状態.寸法を設定(パラメタ, 値, 大域);
                Ok(())
            }
            意味::原始(原始命令::ページ寸法(番号)) => {
                // tex.web の alter_page_so_far。page_so_far は eqtb ではない
                // 大域変数なので、\global の有無によらず復元しない。
                self.等号を飛ばす()?;
                let (値, _) = self.寸法を読む(false)?;
                self.状態.ページ値を設定(番号, 値);
                Ok(())
            }
            意味::原始(原始命令::グルー代入(パラメタ)) => {
                self.等号を飛ばす()?;
                let 値 = self.グルーを読む()?;
                self.状態.グルーを設定(パラメタ, 値, 大域);
                Ok(())
            }
            意味::原始(原始命令::数式グルー代入(パラメタ)) => {
                self.等号を飛ばす()?;
                let 値 = self.muグルーを読む()?;
                self.状態.グルーを設定(パラメタ, 値, 大域);
                Ok(())
            }
            意味::原始(原始命令::トークン列表代入(パラメタ)) => {
                self.トークン列表を代入する(パラメタ, 大域, 片.入力.位置())
            }
            意味::原始(原始命令::数式コード代入) => {
                let 位置 = 片.入力.位置();
                let 文字 = self.整数を読む(位置)?;
                if !(0..=255).contains(&文字) {
                    return Err(
                        エラー::新規("数式コードの文字番号は0から255までです").位置付き(位置)
                    );
                }
                self.等号を飛ばす()?;
                let 値 = self.十五ビット整数を読む(位置)?;
                self.状態.数式コードを設定(文字 as u8, 値, 大域);
                Ok(())
            }
            意味::原始(原始命令::区切りコード代入) => {
                let 位置 = 片.入力.位置();
                let 文字 = self.整数を読む(位置)?;
                if !(0..=255).contains(&文字) {
                    return Err(
                        エラー::新規("区切りコードの文字番号は0から255までです").位置付き(位置)
                    );
                }
                self.等号を飛ばす()?;
                let 値 = self.整数を読む(位置)?;
                if !(0..=0xFF_FFFF).contains(&値) {
                    return Err(エラー::新規("区切りコードは0から2^24-1までです").位置付き(位置));
                }
                self.状態.区切りコードを設定(文字 as u8, 値 as i32, 大域);
                Ok(())
            }
            意味::原始(原始命令::小文字コード代入) => {
                self.小文字コードを代入する(大域, 片.入力.位置())
            }
            意味::原始(原始命令::スキュー文字代入) => {
                let 対象 = self.空白を飛ばす()?;
                let 字体 = match 対象.意味 {
                    意味::字体(字体) => 字体,
                    _ => {
                        return Err(エラー::新規("\\skewcharの後には字体が必要です")
                            .位置付き(対象.入力.位置()));
                    }
                };
                self.等号を飛ばす()?;
                let 値 = self.整数を読む(片.入力.位置())?;
                let 値 = i32::try_from(値).map_err(|_| {
                    エラー::新規("スキュー文字が32ビットの範囲を超えました")
                        .位置付き(片.入力.位置())
                })?;
                self.字体群[字体].スキュー文字を設定(値);
                Ok(())
            }
            意味::原始(原始命令::ハイフン文字代入) => {
                let 対象 = self.空白を飛ばす()?;
                let 字体 = match 対象.意味 {
                    意味::字体(字体) => 字体,
                    _ => {
                        return Err(エラー::新規("\\hyphencharの後には字体が必要です")
                            .位置付き(対象.入力.位置()));
                    }
                };
                self.等号を飛ばす()?;
                let 値 = self.整数を読む(片.入力.位置())?;
                let 値 = i32::try_from(値).map_err(|_| {
                    エラー::新規("ハイフン文字が32ビットの範囲を超えました")
                        .位置付き(片.入力.位置())
                })?;
                self.字体群[字体].ハイフン文字を設定(値);
                Ok(())
            }
            意味::原始(原始命令::ハイフン例外追加) => self.ハイフン例外を追加する(),
            意味::原始(原始命令::パターン追加) => self.パターンを追加する(),
            意味::原始(原始命令::数式フォント代入(大きさ種)) => {
                let 位置 = 片.入力.位置();
                let 族 = self.整数を読む(位置)?;
                if !(0..=15).contains(&族) {
                    return Err(エラー::新規("数式の族は0から15までです").位置付き(位置));
                }
                self.等号を飛ばす()?;
                let 次 = self.空白を飛ばす()?;
                let 字体 = match 次.意味 {
                    意味::字体(字体) => 字体,
                    _ => {
                        return Err(エラー::新規("数式フォントには字体名が必要です")
                            .位置付き(次.入力.位置()));
                    }
                };
                self.状態
                    .数式フォントを設定(族 as u8, 大きさ種.番号(), Some(字体), 大域);
                Ok(())
            }
            意味::原始(原始命令::レジスタ定義(種)) => {
                let (名前, _) = self.定義対象を読む()?;
                // 原典どおり、番号を走査する間は relax を置く。
                self.状態
                    .定義する(名前.clone(), 意味::原始(原始命令::空操作), 大域);
                self.等号を飛ばす()?;
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                self.状態
                    .定義する(名前, 意味::原始(原始命令::レジスタ代入(種, 番号)), 大域);
                Ok(())
            }
            意味::原始(原始命令::数式文字定義) => {
                let (名前, _) = self.定義対象を読む()?;
                // 原典どおり、番号を走査する間は relax を置く。
                self.状態
                    .定義する(名前.clone(), 意味::原始(原始命令::空操作), 大域);
                self.等号を飛ばす()?;
                // tex.web の scan_fifteen_bit_int。範囲外は診断して0に直す。
                let 位置 = 片.入力.位置();
                let 値 = self.整数を読む(位置)?;
                let 値 = if (0..=0x7FFF).contains(&値) {
                    値 as i32
                } else {
                    self.診断を加える(
                        診断種::誤り,
                        format!("数式文字の番号が0から32767の範囲外です: {値}（0に直します）"),
                        true,
                    );
                    0
                };
                self.状態
                    .定義する(名前, 意味::原始(原始命令::数式文字指定(値)), 大域);
                Ok(())
            }
            意味::原始(原始命令::文字定義) => {
                let (名前, _) = self.定義対象を読む()?;
                // 原典どおり、番号を走査する間は relax を置く。
                self.状態
                    .定義する(名前.clone(), 意味::原始(原始命令::空操作), 大域);
                self.等号を飛ばす()?;
                // tex.web の scan_char_num。範囲外は診断して0に直す。
                let 位置 = 片.入力.位置();
                let 値 = self.整数を読む(位置)?;
                let 値 = if (0..=255).contains(&値) {
                    値 as i32
                } else {
                    self.診断を加える(
                        診断種::誤り,
                        format!(
                            "Bad character code（文字番号は0から255までです: {値}。0に直します）"
                        ),
                        true,
                    );
                    0
                };
                self.状態
                    .定義する(名前, 意味::原始(原始命令::文字指定(値)), 大域);
                Ok(())
            }
            意味::原始(原始命令::レジスタ(種)) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                self.レジスタを代入する(種, 番号, None, 大域, 片.入力.位置())
            }
            意味::原始(原始命令::レジスタ代入(種, 番号)) => {
                self.レジスタを代入する(種, 番号, None, 大域, 片.入力.位置())
            }
            意味::原始(原始命令::レジスタ演算(演算)) => {
                let 対象 = self.空白を飛ばす()?;
                let (種, 番号) = match 対象.意味 {
                    意味::原始(原始命令::レジスタ(種)) => {
                        (種, self.八ビット整数を読む(対象.入力.位置())?)
                    }
                    意味::原始(原始命令::レジスタ代入(種, 番号)) => (種, 番号),
                    _ => {
                        return Err(エラー::新規(
                            "\\advance・\\multiply・\\divideの後にはレジスタが必要です",
                        )
                        .位置付き(対象.入力.位置()));
                    }
                };
                if !matches!(
                    種,
                    レジスタ種::整数
                        | レジスタ種::寸法
                        | レジスタ種::グルー
                        | レジスタ種::数式グルー
                ) {
                    return Err(エラー::新規("このレジスタには算術命令を使えません")
                        .位置付き(対象.入力.位置()));
                }
                self.レジスタを代入する(種, 番号, Some(演算), 大域, 片.入力.位置())
            }
            意味::原始(原始命令::箱代入) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                self.等号を飛ばす()?;
                let 値 = self.箱源を読む()?;
                self.状態
                    .レジスタを設定(レジスタ種::箱, 番号, レジスタ値::箱(値), 大域);
                Ok(())
            }
            意味::原始(原始命令::箱寸法(種)) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                self.等号を飛ばす()?;
                let (値, _) = self.寸法を読む(false)?;
                // 原典の alter_box_dimen と同じく、寸法の変更は復元しない。
                self.状態.箱寸法を設定(番号, 種, 値);
                Ok(())
            }
            意味::字体(字体) => {
                self.状態.字体を選ぶ(字体, 大域);
                Ok(())
            }
            意味::未定義 => Err(未定義エラー(&片.入力)),
            _ => Err(エラー::新規("この命令には代入の接頭辞を指定できません")
                .位置付き(片.入力.位置())),
        }
    }
    /// tex.web の find_font_dimen と assign_font_dimen（`\fontdimen`）。
    /// 字体情報は原典どおり常に大域で、グループ復元の対象にしない。
    fn 字体寸法を代入する(&mut self, 位置: usize) -> 結果<()> {
        let 番号 = self.整数を読む(位置)?;
        let 対象 = self.空白を飛ばす()?;
        let 字体 = match 対象.意味 {
            意味::字体(字体) => Some(字体),
            意味::原始(原始命令::空字体選択) => None,
            _ => {
                return Err(エラー::新規("\\fontdimenの後には字体が必要です")
                    .位置付き(対象.入力.位置()));
            }
        };
        if 番号 <= 0 {
            return Err(エラー::新規("fontdimenの番号は正の整数にしてください").位置付き(位置));
        }
        let 番号 = usize::try_from(番号)
            .map_err(|_| エラー::新規("fontdimenの番号が大きすぎます").位置付き(位置))?;
        let (現在の数, 名前) = match 字体 {
            Some(字体) => (
                self.字体群[字体].パラメータ数(),
                self.字体群[字体].名前.clone(),
            ),
            None => (self.空字体.パラメータ数(), self.空字体.名前.clone()),
        };
        // 原典の find_font_dimen は、足りないパラメータを最後に読み込んだ
        // 字体だけ増やせる。それ以外は誤り。
        if 番号 > 現在の数 {
            let 最後 = match 字体 {
                Some(字体) => 字体 + 1 == self.字体群.len(),
                None => self.字体群.is_empty(),
            };
            if !最後 {
                return Err(エラー::新規(format!(
                    "字体{名前}には{現在の数}個のfontdimenパラメータしかありません"
                ))
                .位置付き(位置));
            }
        }
        self.等号を飛ばす()?;
        let (値, _) = self.寸法を読む(false)?;
        match 字体 {
            Some(字体) => self.字体群[字体].パラメータを設定(番号, 値),
            None => self.空字体.パラメータを設定(番号, 値),
        }
        Ok(())
    }

    fn 意味を複写する(&mut self, 大域: bool) -> 結果<()> {
        let (名前, _) = self.定義対象を読む()?;
        let mut 片 = loop {
            let 片 = self.展開.必ず生を読む(&self.状態)?;
            if !matches!(self.状態.解決(&片.トークン.種別), 意味::空白) {
                break 片;
            }
        };
        if 片.トークン.種別 == 種別::文字('=', 文字分類::その他) {
            片 = self.展開.必ず生を読む(&self.状態)?;
            if matches!(self.状態.解決(&片.トークン.種別), 意味::空白) {
                片 = self.展開.必ず生を読む(&self.状態)?;
            }
        }
        self.状態
            .定義する(名前, self.状態.解決(&片.トークン.種別), 大域);
        Ok(())
    }
    fn 字体を定義する(&mut self, 大域: bool) -> 結果<()> {
        let (名前, _) = self.定義対象を読む()?;
        let mut 片 = self.空白を飛ばす()?;
        if 片.入力.トークン.種別 == 種別::文字('=', 文字分類::その他) {
            片 = self.空白を飛ばす()?;
        }
        let 位置 = 片.入力.位置();
        let mut ファイル名 = String::new();
        loop {
            match 片.意味 {
                意味::文字(文字, _)
                    if 文字.is_ascii_alphanumeric() || 文字 == '-' || 文字 == '_' =>
                {
                    ファイル名.push(文字)
                }
                意味::空白 => break, // ファイル名を終える空白は実行へ戻さない。
                _ => {
                    self.展開.戻す(片.入力)?;
                    break;
                }
            }
            let Some(次) = self.展開.展開して読む(&mut self.状態)? else {
                break;
            };
            片 = 次;
        }
        if ファイル名.is_empty() {
            return Err(エラー::新規("拡張子.tfmを除く字体名が必要です").位置付き(位置));
        }
        let 大きさ = self.字体の大きさを読む(位置)?;
        let データ = (self.字体読込)(&ファイル名).map_err(|失敗| 失敗.位置付き(位置))?;
        let mut 字体 = フォント::読み込む大きさ(ファイル名, &データ, 大きさ)
            .map_err(|失敗| 失敗.位置付き(位置))?;
        // tex.web の load_font: hyphen_char[f]:=default_hyphen_char など。
        字体.ハイフン文字を設定(self.状態.整数(整数パラメタ::既定ハイフン文字));
        字体.スキュー文字を設定(self.状態.整数(整数パラメタ::既定スキュー文字));
        let 番号 = self.字体群.len();
        self.展開.字体寸法を加える(字体.全角幅(), 字体.x高さ());
        self.字体群.push(字体);
        // tex.web の common_ending: font_id_text(f):=t。\the\font が返す
        // 凍結識別子の名前は、その字体に付いた最新の識別子になる。
        self.状態.字体識別名を設定(番号, &名前);
        self.状態.定義する(名前, 意味::字体(番号), 大域);
        Ok(())
    }
    /// tex.web の new_font の「Scan the font size specification」。
    /// `at` は正で 2048pt 未満、`scaled` は 1〜32768 の倍率を読む。
    fn 字体の大きさを読む(&mut self, 位置: usize) -> 結果<大きさ指定> {
        if self.キーワード("at")? {
            let (値, _) = self.寸法を読む(false)?;
            if !(1..1 << 27).contains(&値) {
                return Err(
                    エラー::新規("at の寸法は正で 2048pt 未満にしてください").位置付き(位置)
                );
            }
            Ok(大きさ指定::指定(値))
        } else if self.キーワード("scaled")? {
            let 値 = self.整数を読む(位置)?;
            // tex.web の new_font: 範囲外は「Illegal magnification」として
            // 1000 に直して続行する（s:=-1000）。
            match i32::try_from(値) {
                Ok(値) if (1..=32768).contains(&値) => Ok(大きさ指定::倍率(値)),
                _ => {
                    self.診断を加える(
                        診断種::誤り,
                        format!("拡大率が範囲外です: {値}（1000に直します）"),
                        true,
                    );
                    Ok(大きさ指定::倍率(1000))
                }
            }
        } else {
            Ok(大きさ指定::設計寸法)
        }
    }

    /// `\immediate`。次の展開済みトークンが書き出し命令なら直ちに実行し、
    /// そうでなければ入力を戻す（tex.web §53 の即時拡張）。
    fn 即時を実行する(&mut self) -> 結果<()> {
        let 片 = self.必ず読む()?;
        match 片.意味 {
            意味::原始(原始命令::開出力 | 原始命令::書出力 | 原始命令::閉出力) =>
            {
                let 節 = self.拡張を読む(片)?;
                self.節を実行する(節)
            }
            _ => self.展開.戻す(片.入力),
        }
    }

    fn 拡張を保留する(&mut self, 片: 実行片) -> 結果<()> {
        let 節 = self.拡張を読む(片)?;
        self.保留.push(節);
        Ok(())
    }

    fn 拡張を読む(&mut self, 片: 実行片) -> 結果<書き出し節> {
        let 位置 = 片.入力.位置();
        match 片.意味 {
            意味::原始(原始命令::開出力) => {
                let 流れ = self.四ビット整数を読む(位置)?;
                self.等号を飛ばす()?;
                let 名前 = self.出力ファイル名を読む(位置)?;
                Ok(書き出し節::開く { 流れ, 名前 })
            }
            意味::原始(原始命令::書出力) => {
                let 流れ = self.書き出し流れを読む(位置)?;
                let トークン列 = self.書き出し列を読む()?;
                Ok(書き出し節::書く {
                    流れ, トークン列
                })
            }
            意味::原始(原始命令::閉出力) => {
                let 流れ = self.四ビット整数を読む(位置)?;
                Ok(書き出し節::閉じる { 流れ })
            }
            _ => Err(エラー::新規("書き出し命令が必要です").位置付き(位置)),
        }
    }

    fn 整数を読む(&mut self, 位置: usize) -> 結果<i64> {
        self.展開.整数を読む(&mut self.状態, 位置)
    }

    fn 八ビット整数を読む(&mut self, 位置: usize) -> 結果<u8> {
        self.展開.八ビット整数を読む(&mut self.状態, 位置)
    }

    /// tex.web の do_register_command。演算が None なら代入。
    fn レジスタを代入する(
        &mut self,
        種: レジスタ種,
        番号: u8,
        演算: Option<レジスタ演算種>,
        大域: bool,
        位置: usize,
    ) -> 結果<()> {
        if 種 == レジスタ種::トークン {
            if 演算.is_some() {
                return Err(エラー::新規("トークンレジスタには算術命令を使えません").位置付き(位置));
            }
            return self.トークンレジスタを代入する(番号, 大域);
        }
        if 演算.is_some() {
            self.キーワード("by")?;
        } else {
            self.等号を飛ばす()?;
        }
        // 原典の do_register_command: 乗除算の因数は常に scan_int。
        let 因数 = match 演算 {
            Some(レジスタ演算種::乗算 | レジスタ演算種::除算) => {
                let 値 = self.整数を読む(位置)?;
                Some(i32::try_from(値).map_err(|_| {
                    エラー::新規("整数が32ビットの範囲を超えました").位置付き(位置)
                })?)
            }
            _ => None,
        };
        match 種 {
            レジスタ種::整数 => {
                let 前 = match self.状態.レジスタ(種, 番号) {
                    レジスタ値::整数(前) => 前,
                    _ => unreachable!(),
                };
                let 新 = match (演算, 因数) {
                    (None, _) => self.整数を読む(位置)?.try_into().map_err(|_| {
                        エラー::新規("整数が32ビットの範囲を超えました").位置付き(位置)
                    })?,
                    (Some(レジスタ演算種::加算), _) => {
                        let 値 = self.整数を読む(位置)?.try_into().map_err(|_| {
                            エラー::新規("整数が32ビットの範囲を超えました").位置付き(位置)
                        })?;
                        足す(前, 値)?
                    }
                    (Some(レジスタ演算種::乗算), Some(因数)) => {
                        掛ける(前, 因数, i64::from(i32::MAX))?
                    }
                    (Some(レジスタ演算種::除算), Some(因数)) => 割る(前, 因数)?,
                    _ => unreachable!(),
                };
                self.状態
                    .レジスタを設定(種, 番号, レジスタ値::整数(新), 大域);
                Ok(())
            }
            レジスタ種::寸法 => {
                let 前 = match self.状態.レジスタ(種, 番号) {
                    レジスタ値::寸法(前) => 前,
                    _ => unreachable!(),
                };
                let 新 = match (演算, 因数) {
                    (None, _) => self.寸法を読む(false)?.0,
                    (Some(レジスタ演算種::加算), _) => {
                        足す(前, self.寸法を読む(false)?.0)?
                    }
                    (Some(レジスタ演算種::乗算), Some(因数)) => {
                        掛ける(前, 因数, i64::from(MAX_DIMEN))?
                    }
                    (Some(レジスタ演算種::除算), Some(因数)) => 割る(前, 因数)?,
                    _ => unreachable!(),
                };
                self.状態
                    .レジスタを設定(種, 番号, レジスタ値::寸法(新), 大域);
                Ok(())
            }
            レジスタ種::グルー | レジスタ種::数式グルー => {
                let mu = 種 == レジスタ種::数式グルー;
                let 前 = match self.状態.レジスタ(種, 番号) {
                    レジスタ値::グルー(前) => 前,
                    _ => unreachable!(),
                };
                let 新 = match (演算, 因数) {
                    (None, _) => self.展開.グルーを読む(&mut self.状態, mu)?,
                    (Some(レジスタ演算種::加算), _) => {
                        グルーを足す(前, self.展開.グルーを読む(&mut self.状態, mu)?)?
                    }
                    (Some(レジスタ演算種::乗算), Some(因数)) => {
                        グルーを掛ける(前, 因数)?
                    }
                    (Some(レジスタ演算種::除算), Some(因数)) => {
                        グルーを割る(前, 因数)?
                    }
                    _ => unreachable!(),
                };
                self.状態
                    .レジスタを設定(種, 番号, レジスタ値::グルー(新), 大域);
                Ok(())
            }
            レジスタ種::トークン | レジスタ種::箱 => unreachable!(),
        }
    }

    /// `\toks` の代入。原典の toks_register の右辺を読む。
    fn トークンレジスタを代入する(&mut self, 番号: u8, 大域: bool) -> 結果<()> {
        self.等号を飛ばす()?;
        let 片 = self.空白等を飛ばす()?;
        let 値 = match 片.意味 {
            意味::文字(_, 文字分類::群開始) => {
                let 列 = self.釣合い列を読む()?;
                if 列.is_empty() {
                    None
                } else {
                    Some(Rc::new(列))
                }
            }
            意味::原始(原始命令::レジスタ(レジスタ種::トークン)) => {
                let 元 = self.八ビット整数を読む(片.入力.位置())?;
                self.トークンレジスタの値(元)
            }
            意味::原始(原始命令::レジスタ代入(レジスタ種::トークン, 元)) => {
                self.トークンレジスタの値(元)
            }
            _ => {
                return Err(
                    エラー::新規("トークンリストには{か\\toksレジスタが必要です")
                        .位置付き(片.入力.位置()),
                );
            }
        };
        self.状態
            .レジスタを設定(レジスタ種::トークン, 番号, レジスタ値::トークン(値), 大域);
        Ok(())
    }

    fn トークンレジスタの値(&self, 番号: u8) -> Option<Rc<Vec<入力片>>> {
        match self.状態.レジスタ(レジスタ種::トークン, 番号) {
            レジスタ値::トークン(値) => 値,
            _ => unreachable!(),
        }
    }

    /// tex.web の assign_toks。\output・\everypar などのトークン列表パラメータへ代入する。
    fn トークン列表を代入する(
        &mut self,
        パラメタ: トークン列表パラメタ,
        大域: bool,
        位置: usize,
    ) -> 結果<()> {
        self.等号を飛ばす()?;
        let 片 = self.空白等を飛ばす()?;
        let 値 = match 片.意味 {
            意味::文字(_, 文字分類::群開始) => {
                let 列 = self.釣合い列を読む()?;
                if 列.is_empty() {
                    // 原典と同じく、空の列表は既定（未定義）へ戻す。
                    None
                } else if パラメタ == トークン列表パラメタ::出力 {
                    // 原典は \output の列表を一対の { } で包んで保存する。
                    let mut 包み = Vec::with_capacity(列.len() + 2);
                    包み.push(入力片 {
                        トークン: トークン {
                            種別: 種別::文字('{', 文字分類::群開始),
                            位置,
                        },
                        展開元: None,
                    });
                    包み.extend(列);
                    包み.push(入力片 {
                        トークン: トークン {
                            種別: 種別::文字('}', 文字分類::群終了),
                            位置,
                        },
                        展開元: None,
                    });
                    Some(Rc::new(包み))
                } else {
                    Some(Rc::new(列))
                }
            }
            意味::原始(原始命令::レジスタ(レジスタ種::トークン)) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                self.トークンレジスタの値(番号)
            }
            意味::原始(原始命令::レジスタ代入(レジスタ種::トークン, 番号)) => {
                self.トークンレジスタの値(番号)
            }
            // 原典の「右辺がトークン列表パラメータなら参照を複写する」。
            意味::原始(原始命令::トークン列表代入(元)) => {
                self.状態.トークン列表(元)
            }
            _ => {
                return Err(エラー::新規(
                    "トークン列表には{か\\toksレジスタかトークン列表パラメータが必要です",
                )
                .位置付き(片.入力.位置()));
            }
        };
        self.状態.トークン列表を設定(パラメタ, 値, 大域);
        Ok(())
    }

    /// 開始の{を消費済みとして、釣合った列を読む。
    fn 釣合い列を読む(&mut self) -> 結果<Vec<入力片>> {
        let mut 列 = Vec::new();
        let mut 深さ = 1_usize;
        loop {
            let 片 = self.展開.必ず生を読む(&self.状態)?;
            match 片.トークン.種別 {
                種別::文字(_, 文字分類::群開始) => 深さ += 1,
                種別::文字(_, 文字分類::群終了) => {
                    深さ -= 1;
                    if 深さ == 0 {
                        break;
                    }
                }
                _ => {}
            }
            列.push(片);
        }
        Ok(列)
    }

    /// \hbox・\vbox・\box・\copy のいずれかを読み、空なら None。
    fn 箱源を読む(&mut self) -> 結果<Option<箱>> {
        let 片 = self.空白等を飛ばす()?;
        match 片.意味 {
            意味::原始(原始命令::横箱) => Ok(Some(self.箱を読む(箱種::横)?)),
            意味::原始(原始命令::縦箱) => Ok(Some(self.箱を読む(箱種::縦)?)),
            意味::原始(原始命令::箱取り出し) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                Ok(self.状態.箱を取り出す(番号))
            }
            意味::原始(原始命令::箱複写) => {
                let 番号 = self.八ビット整数を読む(片.入力.位置())?;
                Ok(self.状態.箱(番号).cloned())
            }
            _ => Err(
                エラー::新規("箱（\\hbox・\\vbox・\\box・\\copy）が必要です")
                    .位置付き(片.入力.位置()),
            ),
        }
    }

    /// `\catcode` の文字番号と分類値。原典の scan_char_num・def_code に相当する。
    fn 文字分類を代入する(&mut self, 大域: bool, 位置: usize) -> 結果<()> {
        let 文字 = self.整数を読む(位置)?;
        if !(0..=255).contains(&文字) {
            return Err(エラー::新規(format!("文字番号は0から255までです: {文字}")).位置付き(位置));
        }
        self.等号を飛ばす()?;
        let 値 = self.整数を読む(位置)?;
        let Some(分類) = u8::try_from(値).ok().and_then(文字分類::番号から) else {
            return Err(エラー::新規(format!("catcodeは0から15までです: {値}")).位置付き(位置));
        };
        self.状態.文字分類を設定する(文字 as u8, 分類, 大域);
        Ok(())
    }

    /// tex.web の scan_char_num。範囲外は診断して0に直す。
    fn 文字番号を読む(&mut self, 位置: usize) -> 結果<u8> {
        let 値 = self.整数を読む(位置)?;
        if !(0..=255).contains(&値) {
            self.診断を加える(
                診断種::誤り,
                format!("文字番号が0から255の範囲外です: {値}（0に直します）"),
                true,
            );
            return Ok(0);
        }
        Ok(値 as u8)
    }

    /// tex.web の main_control が char_given・char_num を文字として扱うため、
    /// 文字トークンを入力へ戻して読み直させる。
    fn 文字を戻す(&mut self, コード: u8, 位置: usize) -> 結果<()> {
        self.展開.戻す(入力片 {
            トークン: トークン {
                種別: 種別::文字(char::from(コード), 文字分類::その他),
                位置,
            },
            展開元: None,
        })
    }

    /// tex.web の def_code のうち `\lccode`。値も0から255に限り、
    /// 範囲外は原典と同じく0として続行する。
    fn 小文字コードを代入する(&mut self, 大域: bool, 位置: usize) -> 結果<()> {
        let 文字 = self.文字番号を読む(位置)?;
        self.等号を飛ばす()?;
        let 値 = self.整数を読む(位置)?;
        let 値 = if (0..=255).contains(&値) {
            値 as u8
        } else {
            self.診断を加える(
                診断種::誤り,
                format!("lccodeの値が0から255の範囲外です: {値}（0に直します）"),
                true,
            );
            0
        };
        self.状態.小文字コードを設定(文字, 値, 大域);
        Ok(())
    }

    /// tex.web の scan_left_brace。空白と \relax を飛ばして左括弧を読み、
    /// 無ければ「Missing { inserted」として挿入したことにして続行する。
    fn 左括弧を読む(&mut self) -> 結果<()> {
        let 片 = loop {
            let 片 = self.必ず読む()?;
            if matches!(片.意味, 意味::空白 | 意味::原始(原始命令::空操作)) {
                continue;
            }
            break 片;
        };
        if !matches!(片.意味, 意味::文字(_, 文字分類::群開始)) {
            self.診断を加える(
                診断種::誤り,
                "Missing { inserted（左括弧が必要なので挿入します）".to_owned(),
                true,
            );
            self.戻す(vec![片])?;
        }
        Ok(())
    }

    /// tex.web の new_hyph_exceptions。\hyphenation の例外辞書へ、
    /// 空白で区切られた語を入れる。語の文字は lc_code で小文字にして、
    /// 語の末尾に現在の言語コードを足す。
    fn ハイフン例外を追加する(&mut self) -> 結果<()> {
        self.左括弧を読む()?;
        // set_cur_lang: language<=0 または 255 超は言語0として扱う。
        let 言語 = self.状態.整数(整数パラメタ::言語);
        let 現在言語 = if (1..=255).contains(&言語) {
            言語 as u8
        } else {
            0
        };
        let mut 語 = Vec::new();
        let mut 位置列 = Vec::new();
        loop {
            let 片 = self.読み()?.ok_or_else(|| {
                エラー::新規("\\hyphenationの右括弧がありません").位置付き(self.終端)
            })?;
            let 位置 = 片.入力.位置();
            let 文字コード = match 片.意味 {
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    u32::from(文字)
                }
                // tex.web の char_given。
                意味::原始(原始命令::文字指定(コード)) => コード as u32,
                // tex.web の char_num: scan_char_num の後 char_given として読む。
                意味::原始(原始命令::文字番号) => u32::from(self.文字番号を読む(位置)?),
                意味::空白 => {
                    if 語.len() > 1 {
                        self.例外を入れる(&mut 語, &mut 位置列, 現在言語)?;
                    }
                    語.clear();
                    位置列.clear();
                    continue;
                }
                意味::文字(_, 文字分類::群終了) => {
                    if 語.len() > 1 {
                        self.例外を入れる(&mut 語, &mut 位置列, 現在言語)?;
                    }
                    return Ok(());
                }
                _ => {
                    self.診断を加える(
                        診断種::誤り,
                        "Improper \\hyphenation（文字とハイフン以外は捨てます）".to_owned(),
                        true,
                    );
                    continue;
                }
            };
            if 文字コード == u32::from(b'-') {
                // @<Append the value |n| to list |p|@>
                if 語.len() < 63 {
                    位置列.push(語.len() as u8);
                }
            } else if 文字コード > 255 || self.状態.小文字コード(文字コード as u8) == 0
            {
                self.診断を加える(
                    診断種::誤り,
                    "Not a letter（\\hyphenationの語の文字は\\lccode>0が必要です）".to_owned(),
                    true,
                );
            } else if 語.len() < 63 {
                語.push(self.状態.小文字コード(文字コード as u8));
            }
        }
    }

    /// tex.web の @<Enter a hyphenation exception@>。
    fn 例外を入れる(
        &mut self,
        語: &mut Vec<u8>,
        位置列: &mut Vec<u8>,
        現在言語: u8,
    ) -> 結果<()> {
        語.push(現在言語);
        self.状態
            .ハイフン例外を入れる(std::mem::take(語), std::mem::take(位置列))
    }

    /// tex.web の new_patterns。\patterns のパターンを三分木へ入れる。
    /// INITEX 以外では原典と同じく診断して右括弧まで読み飛ばし、
    /// 準備が済んだ後のパターンも「Too late」として読み飛ばす。
    fn パターンを追加する(&mut self) -> 結果<()> {
        if !self.初期化 {
            self.診断を加える(
                診断種::誤り,
                "Patterns can be loaded only by INITEX（\\patternsは初期化実行でだけ使えます）"
                    .to_owned(),
                true,
            );
            return self.右括弧まで読み飛ばす();
        }
        // set_cur_lang: language<=0 または 255 超は言語0として扱う。
        let 言語 = self.状態.整数(整数パラメタ::言語);
        let 現在言語 = if (1..=255).contains(&言語) {
            言語 as u8
        } else {
            0
        };
        if !self.状態.ハイフンパターン.準備中() {
            self.診断を加える(
                診断種::誤り,
                "Too late for \\patterns（パターンは組版を始める前にだけ入れられます）"
                    .to_owned(),
                true,
            );
            return self.右括弧まで読み飛ばす();
        }
        self.左括弧を読む()?;
        let mut hc = [0u8; 64];
        let mut hyf = [0u8; 64];
        let mut k = 0usize;
        let mut 数字を読んだ = false;
        loop {
            let 片 = self.読み()?.ok_or_else(|| {
                エラー::新規("\\patternsの右括弧がありません").位置付き(self.終端)
            })?;
            match 片.意味 {
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    let 文字コード = u32::from(文字);
                    if 数字を読んだ
                        || !(u32::from(b'0')..=u32::from(b'9')).contains(&文字コード)
                    {
                        let c = if 文字コード == u32::from(b'.') {
                            // 語の端の区切りは 0。
                            0
                        } else {
                            let c = if 文字コード <= 255 {
                                self.状態.小文字コード(文字コード as u8)
                            } else {
                                0
                            };
                            if c == 0 {
                                self.診断を加える(
                                    診断種::誤り,
                                    "Nonletter（\\patternsの文字は\\lccode>0が必要です）"
                                        .to_owned(),
                                    true,
                                );
                            }
                            u32::from(c)
                        };
                        if k < 63 {
                            k += 1;
                            hc[k] = c as u8;
                            hyf[k] = 0;
                            数字を読んだ = false;
                        }
                    } else if k < 63 {
                        hyf[k] = (文字コード - u32::from(b'0')) as u8;
                        数字を読んだ = true;
                    }
                }
                意味::空白 | 意味::文字(_, 文字分類::群終了) => {
                    if k > 0 {
                        if hc[1] == 0 {
                            hyf[0] = 0;
                        }
                        if hc[k] == 0 {
                            hyf[k] = 0;
                        }
                        self.パターンを三分木へ(現在言語, &hc, &hyf, k)?;
                    }
                    if matches!(片.意味, 意味::文字(_, 文字分類::群終了)) {
                        return Ok(());
                    }
                    k = 0;
                    hyf[0] = 0;
                    数字を読んだ = false;
                }
                _ => {
                    self.診断を加える(
                        診断種::誤り,
                        "Bad \\patterns（付録Hを見てください）".to_owned(),
                        true,
                    );
                }
            }
        }
    }

    /// tex.web の @<Compute the trie op code, |v|, and set |l:=0|@> と
    /// @<Insert a new pattern into the linked trie@>。
    fn パターンを三分木へ(
        &mut self,
        言語: u8,
        hc: &[u8],
        hyf: &[u8],
        k: usize,
    ) -> 結果<()> {
        let mut v = 0u8;
        let mut l = k;
        loop {
            if hyf[l] != 0 {
                v = self
                    .状態
                    .ハイフンパターン
                    .新演算(言語, (k - l) as u8, hyf[l], v)?;
            }
            if l == 0 {
                break;
            }
            l -= 1;
        }
        if self.状態.ハイフンパターン.入れる(言語, &hc[1..=k], v)? {
            self.診断を加える(
                診断種::誤り,
                "Duplicate pattern（同じパターンが既にあります）".to_owned(),
                true,
            );
        }
        Ok(())
    }

    /// 原典の `repeat get_token; until cur_cmd=right_brace`。
    /// 展開せずに読み、右括弧まで捨てる。
    fn 右括弧まで読み飛ばす(&mut self) -> 結果<()> {
        loop {
            let 片 = self
                .展開
                .生を読む(&self.状態)?
                .ok_or_else(|| エラー::新規("右括弧がありません"))?;
            if matches!(片.トークン.種別, 種別::文字(_, 文字分類::群終了)) {
                return Ok(());
            }
        }
    }

    fn 四ビット整数を読む(&mut self, 位置: usize) -> 結果<u8> {
        let 値 = self.整数を読む(位置)?;
        if !(0..=15).contains(&値) {
            return Err(
                エラー::新規(format!("出力の流れ番号は0から15までです: {値}")).位置付き(位置),
            );
        }
        Ok(値 as u8)
    }

    /// `\write` の流れ番号。原典どおり、負は端末、16以上はログへ回す。
    fn 書き出し流れを読む(&mut self, 位置: usize) -> 結果<u8> {
        let 値 = self.整数を読む(位置)?;
        Ok(if 値 < 0 {
            端末
        } else if 値 > 15 {
            ログ
        } else {
            値 as u8
        })
    }

    fn 等号を飛ばす(&mut self) -> 結果<()> {
        let 片 = self.空白を飛ばす()?;
        if !matches!(片.意味, 意味::文字('=', 文字分類::その他)) {
            self.展開.戻す(片.入力)?;
        }
        Ok(())
    }

    fn 出力ファイル名を読む(&mut self, 位置: usize) -> 結果<String> {
        let mut 名前 = String::new();
        while let Some(片) = self.展開.展開して読む(&mut self.状態)? {
            match 片.意味 {
                意味::空白 => {}
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    名前.push(文字)
                }
                _ => {
                    self.展開.戻す(片.入力)?;
                    break;
                }
            }
        }
        if 名前.is_empty() {
            return Err(エラー::新規("出力ファイル名が必要です").位置付き(位置));
        }
        Ok(名前)
    }

    /// `\write` の本文。外側の組だけを外し、中は展開せずに保存する。
    fn 書き出し列を読む(&mut self) -> 結果<Vec<入力片>> {
        let 開き = self.空白等を飛ばす()?;
        if !matches!(開き.意味, 意味::文字(_, 文字分類::群開始)) {
            return Err(エラー::新規("\\writeの後には開始グループ{が必要です")
                .位置付き(開き.入力.位置()));
        }
        let mut 列 = Vec::new();
        let mut 深さ = 1_usize;
        loop {
            let 片 = self.展開.必ず生を読む(&self.状態)?;
            match 片.トークン.種別 {
                種別::文字(_, 文字分類::群開始) => 深さ += 1,
                種別::文字(_, 文字分類::群終了) => {
                    深さ -= 1;
                    if 深さ == 0 {
                        break;
                    }
                }
                _ => {}
            }
            列.push(片);
        }
        Ok(列)
    }

    /// tex.web の scan_toks(false,true)。開始の{を読み、釣合った列を展開しな
    /// がら読む。原典は \the の結果をこれ以上展開しないが、ここでは通常の
    /// 展開に任せる（\message と同じ近似）。名前は診断に使う命令名。
    fn 展開列を読む(&mut self, 名前: &str) -> 結果<Vec<入力片>> {
        let 開き = self.空白等を飛ばす()?;
        if !matches!(開き.意味, 意味::文字(_, 文字分類::群開始)) {
            return Err(エラー::新規(format!("\\{名前}の後には{{が必要です"))
                .位置付き(開き.入力.位置()));
        }
        let mut 列 = Vec::new();
        let mut 深さ = 1_usize;
        loop {
            let 片 = self.必ず読む()?;
            match 片.入力.トークン.種別 {
                種別::文字(_, 文字分類::群開始) => 深さ += 1,
                種別::文字(_, 文字分類::群終了) => {
                    深さ -= 1;
                    if 深さ == 0 {
                        break;
                    }
                }
                _ => {}
            }
            列.push(片.入力);
        }
        Ok(列)
    }

    /// tex.web の do_extension の special_node。内容は \xdef・\mark と同じく
    /// 走査時に展開し、DVI の文字列は原典の special_out と同じく
    /// show_token_list の表記で作る。
    fn 特別を読む(&mut self) -> 結果<Vec<u8>> {
        let 列 = self.展開列を読む("special")?;
        crate::展開::トークン列をバイト列へ(&self.状態, &列)
    }

    fn 節を実行する(&mut self, 節: 書き出し節) -> 結果<()> {
        match 節 {
            書き出し節::開く { 流れ, 名前 } => {
                let 番号 = usize::from(流れ);
                if self.開いている[番号] {
                    self.書き出し.閉じる(流れ)?;
                    self.開いている[番号] = false;
                }
                let 名前 = if std::path::Path::new(&名前).extension().is_none() {
                    format!("{名前}.tex")
                } else {
                    名前
                };
                self.書き出し.開く(流れ, &名前)?;
                self.開いている[番号] = true;
                Ok(())
            }
            書き出し節::書く {
                流れ, トークン列
            } => {
                // 原典の do_write: 本文を展開する間は mode:=0 にする
                // （\prevdepth・\spacefactor などを無効にする）。
                let 前のモード = self.状態.モード();
                self.状態.モードを設定(モード::なし());
                let 展開済み = self.展開.列を展開して読む(&mut self.状態, トークン列);
                self.状態.モードを設定(前のモード);
                let 展開済み = 展開済み?;
                let mut 内容 = String::new();
                for 片 in 展開済み {
                    match 片.意味 {
                        意味::文字(文字, _) => self.表示文字を加える(&mut 内容, 文字),
                        意味::空白 => self.表示文字を加える(&mut 内容, ' '),
                        _ => {
                            if let 種別::制御綴(名前) = &片.入力.トークン.種別 {
                                self.制御綴を加える(&mut 内容, 名前);
                            }
                        }
                    }
                }
                let 流れ = if 流れ < 16 && !self.開いている[usize::from(流れ)] {
                    端末
                } else {
                    流れ
                };
                self.書き出し.書く(流れ, &内容)
            }
            書き出し節::閉じる { 流れ } => {
                if self.開いている[usize::from(流れ)] {
                    self.書き出し.閉じる(流れ)?;
                    self.開いている[usize::from(流れ)] = false;
                }
                Ok(())
            }
        }
    }

    /// tex.web の print_char の newlinechar の扱い。表示先が pseudo より前
    /// （書き出しの流れを含む）なら、改行文字を改行として出す。
    fn 表示文字を加える(&self, 内容: &mut String, 文字: char) {
        let 改行 = self.状態.整数(整数パラメタ::改行文字);
        if (0..=255).contains(&改行) && 文字 == char::from(改行 as u8) {
            内容.push('\n');
        } else {
            内容.push(文字);
        }
    }

    /// tex.web の print_esc。退避文字が 0〜255 のときだけ前置きする。
    fn 制御綴を加える(&self, 内容: &mut String, 名前: &str) {
        let 退避 = self.状態.整数(整数パラメタ::退避文字);
        if (0..=255).contains(&退避) {
            self.表示文字を加える(内容, char::from(退避 as u8));
        }
        for 文字 in 名前.chars() {
            self.表示文字を加える(内容, 文字);
        }
    }

    /// tex.web の print_cs。制御綴を表示し、英字名の後には空白を置く。
    fn 制御綴を表示用に加える(&self, 内容: &mut String, 名前: &str) {
        self.制御綴を加える(内容, 名前);
        let 英字 = match 名前.chars().collect::<Vec<_>>().as_slice() {
            [文字] => self.状態.文字分類(*文字) == 文字分類::英字,
            [_, _, ..] => true,
            _ => false,
        };
        if 英字 {
            self.表示文字を加える(内容, ' ');
        }
    }

    /// tex.web の report_illegal_case。you_cant と同じく、命令とモードを
    /// 「You can't use ...」の形で示す。原典の error は非停止モードでは
    /// 表示だけで入力を読み直さないので、呼び手はトークンを捨てて続行する。
    fn 不正な場合を報告する(&mut self, 種: 最終項目種) {
        let 命令 = match 種 {
            最終項目種::入力行番号 => "inputlineno",
            最終項目種::不満度 => "badness",
        };
        self.不正な命令を報告する(命令);
    }

    /// tex.web の report_illegal_case を命令名から報告する。
    fn 不正な命令を報告する(&mut self, 命令: &str) {
        let モード = self.状態.モード();
        let モード名 = match (モード.種, モード.内部) {
            (モード種::縦, false) => "vertical",
            (モード種::縦, true) => "internal vertical",
            (モード種::横, false) => "horizontal",
            (モード種::横, true) => "restricted horizontal",
            (モード種::数式, false) => "display math",
            (モード種::数式, true) => "math",
            (モード種::なし, _) => "no",
        };
        let mut 文 = String::from("You can't use `");
        self.制御綴を加える(&mut 文, 命令);
        文.push_str("' in ");
        文.push_str(モード名);
        文.push_str(" mode（無視して続行します）");
        self.診断を加える(診断種::誤り, 文, true);
    }

    /// 診断を結果へ積む。
    fn 診断を加える(&mut self, 種: 診断種, 内容: String, 改行: bool) {
        self.診断.push(診断 {
            種, 内容, 改行
        });
    }

    /// tex.web の show_whatever のうち \show。次のトークンの意味を表示する。
    fn 意味を表示する(&mut self) -> 結果<()> {
        let 片 = self.展開.必ず生を読む(&self.状態)?;
        let 意味 = self.状態.解決(&片.トークン.種別);
        let mut 文 = String::from("> ");
        if let 種別::制御綴(名前) = &片.トークン.種別 {
            self.制御綴を表示用に加える(&mut 文, 名前);
            文.push('=');
        }
        self.意味を表示用に加える(&mut 文, &意味);
        self.診断を加える(診断種::表示, 文, true);
        Ok(())
    }

    /// tex.web の print_meaning の部分集合。意味を記号の形で表す。
    fn 意味を表示用に加える(&self, 文: &mut String, 意味: &意味) {
        match 意味 {
            意味::未定義 => 文.push_str("undefined"),
            意味::マクロ(定義) => {
                // tex.web の print_cmd_chr: long_call・outer_call などの別を出す。
                if 定義.長い {
                    文.push_str("\\long ");
                }
                if 定義.外側 {
                    文.push_str("\\outer ");
                }
                文.push_str("macro");
                文.push_str(":\n->");
                self.マクロ定義を表示用に加える(文, 定義);
            }
            意味::原始(原始命令::数式文字指定(コード)) => {
                // tex.web の print_cmd_chr の math_given: \mathchar と十六進。
                self.制御綴を加える(文, "mathchar");
                文.push('"');
                文.push_str(&format!("{コード:X}"));
            }
            意味::原始(原始命令::文字指定(コード)) => {
                // tex.web の print_cmd_chr の char_given: \char と十六進。
                self.制御綴を加える(文, "char");
                文.push('"');
                文.push_str(&format!("{コード:X}"));
            }
            意味::原始(命令) => match 状態::原始命令の名前(*命令) {
                Some(名前) => self.制御綴を加える(文, &名前),
                None => 文.push_str("[原始命令]"),
            },
            意味::字体(番号) => {
                文.push_str("select font ");
                match self.字体群.get(*番号) {
                    Some(字体) => 文.push_str(&字体.名前),
                    None => 文.push_str(&番号.to_string()),
                }
            }
            意味::文字(文字, 分類) => {
                match 分類 {
                    文字分類::英字 => 文.push_str("the letter "),
                    文字分類::空白 => 文.push_str("blank space "),
                    _ => 文.push_str("the character "),
                }
                self.表示文字を加える(文, *文字);
            }
            意味::空白 => 文.push_str("blank space "),
        }
    }

    /// マクロの parameter text と本文を表示する（show_token_list の部分集合）。
    fn マクロ定義を表示用に加える(&self, 文: &mut String, 定義: &マクロ定義) {
        for 要素 in &定義.引数区切り {
            match 要素 {
                区切り要素::トークン(片) => {
                    self.トークンを表示用に加える(文, 片)
                }
                区切り要素::引数(番号) => Self::引数を表示用に加える(文, *番号),
            }
        }
        for 要素 in &定義.本文 {
            match 要素 {
                置換要素::そのまま(片) => {
                    self.トークンを表示用に加える(文, 片)
                }
                置換要素::引数(番号) => Self::引数を表示用に加える(文, *番号),
            }
        }
    }

    /// 引数参照を `#1` の形で表示する。
    fn 引数を表示用に加える(文: &mut String, 番号: usize) {
        文.push('#');
        文.push(char::from(b'0' + u8::try_from(番号 + 1).unwrap_or(b'?')));
    }

    /// 一つのトークンを表示する。
    fn トークンを表示用に加える(&self, 文: &mut String, 片: &入力片) {
        文.push_str(&crate::展開::トークン列を文字列へ(
            &self.状態,
            std::slice::from_ref(片),
        ));
    }

    /// tex.web の show_whatever のうち \showthe。内部値を > 付きで表示する。
    fn 値を表示する(&mut self) -> 結果<()> {
        let 文 = self.展開.表示用内部値を読む(&mut self.状態)?;
        self.診断を加える(診断種::表示, format!("> {文}"), true);
        Ok(())
    }

    /// tex.web の issue_message のうち \message。引数を展開して読み、
    /// 端末・ログへ出す（ここでは診断の記録へ残す）。
    fn メッセージを出す(&mut self) -> 結果<()> {
        let 列 = self.展開列を読む("message")?;
        let 文 = crate::展開::トークン列を文字列へ(&self.状態, &列);
        self.診断を加える(診断種::メッセージ, 文, false);
        Ok(())
    }

    fn 保留を書き出す(&mut self) -> 結果<()> {
        for 節 in std::mem::take(&mut self.保留) {
            self.節を実行する(節)?;
        }
        Ok(())
    }

    fn 開いた出力を閉じる(&mut self) -> 結果<()> {
        for 流れ in 0..16 {
            if self.開いている[流れ] {
                self.書き出し.閉じる(流れ as u8)?;
                self.開いている[流れ] = false;
            }
        }
        Ok(())
    }

    /// tex.webのscan_dimen。単位まで読み、scaled値と無限次数を返す。
    fn 寸法を読む(&mut self, 無限: bool) -> 結果<(i32, 次数)> {
        self.展開.寸法を読む(&mut self.状態, 無限)
    }

    /// mu 単位を許す scan_dimen。mu のときは 1/65536 em 単位の値になる。
    fn 寸法を読む種(&mut self, 無限: bool, mu: bool) -> 結果<(i32, 次数)> {
        self.展開.寸法を読む種(&mut self.状態, 無限, mu)
    }

    /// tex.webのscan_glue。
    fn グルーを読む(&mut self) -> 結果<グルー仕様> {
        self.展開.グルーを読む(&mut self.状態, false)
    }

    /// tex.webのscan_rule_spec。縦は\.{\\vrule}。
    fn 罫を読む(&mut self, 縦: bool) -> 結果<罫> {
        let mut 罫 = 罫 {
            幅: None,
            高さ: None,
            深さ: None,
        };
        if 縦 {
            罫.幅 = Some(既定罫);
        } else {
            罫.高さ = Some(既定罫);
            罫.深さ = Some(0);
        }
        loop {
            if self.キーワード("width")? {
                罫.幅 = Some(self.寸法を読む(false)?.0);
            } else if self.キーワード("height")? {
                罫.高さ = Some(self.寸法を読む(false)?.0);
            } else if self.キーワード("depth")? {
                罫.深さ = Some(self.寸法を読む(false)?.0);
            } else {
                return Ok(罫);
            }
        }
    }

    /// tex.webのscan_spec。to/spreadの指定と量を読む。
    fn 寸法指定を読む(&mut self) -> 結果<(仕様種, i32)> {
        if self.キーワード("to")? {
            Ok((仕様種::正確, self.寸法を読む(false)?.0))
        } else if self.キーワード("spread")? {
            Ok((仕様種::追加, self.寸法を読む(false)?.0))
        } else {
            Ok((仕様種::追加, 0))
        }
    }

    fn 箱を読む(&mut self, 種: 箱種) -> 結果<箱> {
        let (仕様, 目標) = self.寸法指定を読む()?;
        let 開き = self.空白等を飛ばす()?;
        if !matches!(開き.意味, 意味::文字(_, 文字分類::群開始)) {
            return Err(エラー::新規("箱の後に開始グループ{が必要です").位置付き(開き.入力.位置()));
        }
        let mut 節群 = Vec::new();
        let mut 段落 = None;
        let mut 前深さ = None;
        self.状態.群に入る()?;
        self.群を読む(
            種,
            &mut 節群,
            &mut 段落,
            &mut 前深さ,
            終端種::閉じる組,
            false,
        )?;
        let 箱 = match 種 {
            箱種::横 => hpack(節群, i64::from(目標), 仕様, &self.字体群),
            箱種::縦 => vpackage(
                節群,
                i64::from(目標),
                仕様,
                i64::from(self.状態.寸法(寸法パラメタ::箱最大深さ)),
            ),
        }?;
        self.状態.最終不満度を設定(箱.不満度);
        Ok(箱)
    }

    /// このリストを読むときの現在モード。tex.web の mode に対応する。
    /// 段落の中は hmode（正）、\vbox の中は -vmode、\hbox の中は -hmode、
    /// 主垂直リストは vmode。
    fn リストのモード(&self, 種: 箱種, 段落中: bool, 主リスト: bool) -> モード {
        if 段落中 {
            モード::横()
        } else {
            match 種 {
                箱種::縦 if 主リスト => モード::縦(),
                箱種::縦 => モード::内部縦(),
                _ => モード::内部横(),
            }
        }
    }

    /// 箱または主垂直リストの中身を読む。
    /// 箱は閉じる組を消費して対応するグループから出る。主垂直リストは
    /// `\end`まで読み、寄与のたびにページ組立へ渡す。
    /// 縦リストでは文字から段落を始め、`\par` か閉じる組で改行する。
    fn 群を読む(
        &mut self,
        種: 箱種,
        節群: &mut Vec<ノード>,
        段落: &mut Option<Vec<ノード>>,
        前深さ: &mut Option<i32>,
        終端: 終端種,
        主リスト: bool,
    ) -> 結果<読み終わり> {
        let mut 左境界抑制 = false;
        loop {
            // このリストの文脈から現在のモードを決める（tex.web の mode）。
            self.状態
                .モードを設定(self.リストのモード(種, 段落.is_some(), 主リスト));
            let 片 = self.読み()?.ok_or_else(|| {
                let 説明 = match 終端 {
                    終端種::閉じる組 => "グループが閉じられていません",
                    終端種::終了 => "終了命令\\endがありません",
                };
                エラー::新規(説明).位置付き(self.終端)
            })?;
            let 位置 = 片.入力.位置();
            let 抑制 = std::mem::take(&mut 左境界抑制);
            let 結果 = match &片.意味 {
                意味::文字(_, 文字分類::群終了) => {
                    if 終端 == 終端種::終了 {
                        // 主垂直リストの余分な閉じる組。対応がなければ診断する。
                        self.状態.群を出る()?;
                        Ok(())
                    } else {
                        if 種 == 箱種::縦 {
                            self.段落を流す(節群, 段落, 前深さ)?;
                        }
                        self.状態.群を出る()?;
                        return Ok(読み終わり::閉じた);
                    }
                }
                意味::文字(_, 文字分類::群開始) => {
                    self.状態.群に入る()?;
                    self.群を読む(種, 節群, 段落, 前深さ, 終端種::閉じる組, 主リスト)
                        .map(|_| ())
                }
                意味::文字(_, 文字分類::数式移動) => {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        self.段落を始める(節群, 段落, 主リスト);
                        if self.毎段落を積む(&片)? {
                            continue;
                        }
                    }
                    self.数式移動を扱う(種, 節群, 段落, 前深さ)
                }
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        self.段落を始める(節群, 段落, 主リスト);
                        if self.毎段落を積む(&片)? {
                            // 原典の no_boundary は大域変数なので、読み直す
                            // トークンのためにここで戻しておく。
                            左境界抑制 = 抑制;
                            continue;
                        }
                    }
                    let 中身 = if 種 == 箱種::縦 {
                        段落.as_mut().unwrap()
                    } else {
                        &mut *節群
                    };
                    let 字体 = self.状態.字体().ok_or_else(|| {
                        エラー::新規("文字を追加する前に字体を選択してください").位置付き(位置)
                    })?;
                    self.文字列を読む(
                        中身,
                        字体,
                        元文字 {
                            文字: *文字,
                            位置,
                            展開元: 片.入力.展開元,
                        },
                        !抑制,
                    )
                }
                意味::空白 => {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        // 縦モードの空白は無視する。
                        Ok(())
                    } else if 種 == 箱種::縦 {
                        let 字体 = self.状態.字体().ok_or_else(|| {
                            エラー::新規("空白を追加する前に字体を選択してください")
                                .位置付き(位置)
                        })?;
                        let 字体 = &self.字体群[字体];
                        段落.as_mut().unwrap().push(ノード::グルー(グルー仕様 {
                            幅: 字体.語間(),
                            伸び: 字体.語間伸び(),
                            縮み: 字体.語間縮み(),
                            伸び次数: 次数::通常,
                            縮み次数: 次数::通常,
                        }));
                        Ok(())
                    } else {
                        let 字体 = self.状態.字体().ok_or_else(|| {
                            エラー::新規("空白を追加する前に字体を選択してください")
                                .位置付き(位置)
                        })?;
                        let 字体 = &self.字体群[字体];
                        節群.push(ノード::グルー(グルー仕様 {
                            幅: 字体.語間(),
                            伸び: 字体.語間伸び(),
                            縮み: 字体.語間縮み(),
                            伸び次数: 次数::通常,
                            縮み次数: 次数::通常,
                        }));
                        Ok(())
                    }
                }
                意味::原始(原始命令::横箱) => {
                    let 子 = self.箱を読む(箱種::横)?;
                    match 段落 {
                        Some(中身) if 種 == 箱種::縦 => 中身.push(ノード::箱(子)),
                        _ => {
                            if 種 == 箱種::縦 {
                                *前深さ = Some(子.深さ);
                            }
                            節群.push(ノード::箱(子));
                        }
                    }
                    Ok(())
                }
                意味::原始(原始命令::縦箱) => {
                    if 種 == 箱種::縦 {
                        self.段落を流す(節群, 段落, 前深さ)?;
                    }
                    let 子 = self.箱を読む(箱種::縦)?;
                    if 種 == 箱種::縦 {
                        *前深さ = Some(子.深さ);
                    }
                    節群.push(ノード::箱(子));
                    Ok(())
                }
                意味::原始(原始命令::箱取り出し | 原始命令::箱複写) => {
                    let 複写 = matches!(片.意味, 意味::原始(原始命令::箱複写));
                    let 番号 = self.八ビット整数を読む(位置)?;
                    let 子 = if 複写 {
                        self.状態.箱(番号).cloned()
                    } else {
                        self.状態.箱を取り出す(番号)
                    };
                    if let Some(子) = 子 {
                        match 段落 {
                            Some(中身) if 種 == 箱種::縦 => 中身.push(ノード::箱(子)),
                            _ => {
                                if 種 == 箱種::縦 {
                                    *前深さ = Some(子.深さ);
                                }
                                節群.push(ノード::箱(子));
                            }
                        }
                    }
                    Ok(())
                }
                意味::原始(原始命令::上下移動(上げる)) => {
                    // tex.web の vmove は非垂直モードでだけ許す。
                    if 種 == 箱種::縦 && 段落.is_none() {
                        self.不正な命令を報告する(if *上げる { "raise" } else { "lower" });
                        Ok(())
                    } else {
                        let (量, _) = self.寸法を読む(false)?;
                        if let Some(mut 子) = self.箱源を読む()? {
                            子.移動量 = if *上げる { -量 } else { 量 };
                            match 段落 {
                                Some(中身) if 種 == 箱種::縦 => 中身.push(ノード::箱(子)),
                                _ => 節群.push(ノード::箱(子)),
                            }
                        }
                        Ok(())
                    }
                }
                意味::原始(原始命令::左右移動(左)) => {
                    // tex.web の hmove は垂直モードでだけ許す。
                    if 種 != 箱種::縦 || 段落.is_some() {
                        self.不正な命令を報告する(if *左 { "moveleft" } else { "moveright" });
                        Ok(())
                    } else {
                        let (量, _) = self.寸法を読む(false)?;
                        if let Some(mut 子) = self.箱源を読む()? {
                            子.移動量 = if *左 { -量 } else { 量 };
                            *前深さ = Some(子.深さ);
                            節群.push(ノード::箱(子));
                        }
                        Ok(())
                    }
                }
                意味::原始(原始命令::横跳び) => {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        return Err(エラー::新規("縦箱の中の\\hskipは段落が必要です"));
                    }
                    let 仕様 = self.グルーを読む()?;
                    match 段落 {
                        Some(中身) => 中身.push(ノード::グルー(仕様)),
                        None => 節群.push(ノード::グルー(仕様)),
                    }
                    Ok(())
                }
                意味::原始(原始命令::縦跳び) => {
                    if 種 != 箱種::縦 {
                        return Err(エラー::新規("横箱の中の\\vskipは未対応です"));
                    }
                    self.段落を流す(節群, 段落, 前深さ)?;
                    let 仕様 = self.グルーを読む()?;
                    節群.push(ノード::グルー(仕様));
                    Ok(())
                }
                意味::原始(原始命令::横fil | 原始命令::横fill | 原始命令::横ss) =>
                {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        return Err(エラー::新規("縦箱の中の\\hfilは段落が必要です"));
                    }
                    let 次数 = match 片.意味 {
                        意味::原始(原始命令::横fil) => 次数::fil,
                        意味::原始(原始命令::横fill) => 次数::fill,
                        _ => 次数::fil,
                    };
                    let 縮みも = matches!(片.意味, 意味::原始(原始命令::横ss));
                    let グルー = ノード::グルー(グルー仕様::無限(次数, 縮みも));
                    match 段落 {
                        Some(中身) => 中身.push(グルー),
                        None => 節群.push(グルー),
                    }
                    Ok(())
                }
                意味::原始(原始命令::縦fil | 原始命令::縦fill | 原始命令::縦ss) =>
                {
                    if 種 != 箱種::縦 {
                        return Err(エラー::新規("横箱の中の\\vfilは未対応です"));
                    }
                    self.段落を流す(節群, 段落, 前深さ)?;
                    let 次数 = match 片.意味 {
                        意味::原始(原始命令::縦fil) => 次数::fil,
                        意味::原始(原始命令::縦fill) => 次数::fill,
                        _ => 次数::fil,
                    };
                    let 縮みも = matches!(片.意味, 意味::原始(原始命令::縦ss));
                    節群.push(ノード::グルー(グルー仕様::無限(次数, 縮みも)));
                    Ok(())
                }
                意味::原始(原始命令::カーン) => {
                    let (値, _) = self.寸法を読む(false)?;
                    let カーン = ノード::カーン {
                        量: 値, 明示: true
                    };
                    match 段落 {
                        Some(中身) => 中身.push(カーン),
                        None => 節群.push(カーン),
                    }
                    Ok(())
                }
                意味::原始(原始命令::横罫) => {
                    if 種 != 箱種::縦 {
                        return Err(エラー::新規("横箱の中の\\hruleは未対応です"));
                    }
                    self.段落を流す(節群, 段落, 前深さ)?;
                    let 罫 = self.罫を読む(false)?;
                    節群.push(ノード::罫(罫));
                    *前深さ = None;
                    Ok(())
                }
                意味::原始(原始命令::縦罫) => {
                    if 種 == 箱種::縦 && 段落.is_none() {
                        return Err(エラー::新規("縦箱の中の\\vruleは段落が必要です"));
                    }
                    let 罫 = self.罫を読む(true)?;
                    match 段落 {
                        Some(中身) => 中身.push(ノード::罫(罫)),
                        None => 節群.push(ノード::罫(罫)),
                    }
                    Ok(())
                }
                意味::原始(原始命令::罰金) => {
                    let 値 = self.整数を読む(位置)?;
                    let 値 = i32::try_from(値).map_err(|_| {
                        エラー::新規("罰金が32ビットの範囲を超えました").位置付き(位置)
                    })?;
                    let 罰 = ノード::ペナルティ(値);
                    match 段落 {
                        Some(中身) => 中身.push(罰),
                        None => 節群.push(罰),
                    }
                    Ok(())
                }
                意味::原始(原始命令::空操作) => Ok(()),
                // tex.web の main_control の char_num と char_given: 番号を読んで
                // から文字トークンとして読み直す（vmode は段落を始める）。
                意味::原始(原始命令::文字番号) => {
                    let コード = self.文字番号を読む(位置)?;
                    self.文字を戻す(コード, 位置)?;
                    Ok(())
                }
                意味::原始(原始命令::文字指定(コード)) => {
                    self.文字を戻す(*コード as u8, 位置)?;
                    Ok(())
                }
                // tex.web の main_control の forbidden case
                // （any_mode(last_item)）。you_cant を報告し、トークンを
                // 無視して続行する（非停止モードの error は表示だけ）。
                意味::原始(原始命令::最終項目(種)) => {
                    self.不正な場合を報告する(*種);
                    Ok(())
                }
                意味::原始(原始命令::表示) => self.意味を表示する(),
                意味::原始(原始命令::値表示) => self.値を表示する(),
                意味::原始(原始命令::メッセージ) => self.メッセージを出す(),
                意味::原始(原始命令::制綴名終) => {
                    Err(エラー::新規("Extra \\endcsname"))
                }
                意味::原始(原始命令::境界抑制) => {
                    左境界抑制 = true;
                    Ok(())
                }
                意味::原始(原始命令::即時) => self.即時を実行する(),
                意味::原始(原始命令::開出力 | 原始命令::書出力 | 原始命令::閉出力) => {
                    self.拡張を保留する(片)
                }
                // tex.web の any_mode(extension) の special_node。whatsit は
                // 現在のリスト（段落なら段落の列）へ付ける。原典の \immediate は
                // cur_chr<=close_node のときだけ再帰するので、\special には
                // 効かない（即時を実行する、が入力を戻して通常の処理に回す）。
                意味::原始(原始命令::特別) => {
                    let 節 = ノード::特別 {
                        内容: self.特別を読む()?,
                    };
                    match 段落 {
                        Some(中身) => 中身.push(節),
                        None => 節群.push(節),
                    }
                    Ok(())
                }
                意味 if 割当命令か(意味) => self.割り当てる(片),
                意味::原始(原始命令::段落) => {
                    if 種 == 箱種::縦 {
                        self.段落を流す(節群, 段落, 前深さ)
                    } else {
                        Err(エラー::新規("hbox内の段落は未対応です"))
                    }
                }
                意味::原始(原始命令::箱出力) => {
                    if !主リスト {
                        return Err(エラー::新規("箱の中の\\shipoutは未対応です").位置付き(位置));
                    }
                    match self.箱源を読む()? {
                        // 原典の ship_out(null) は何もしない。
                        None => Ok(()),
                        Some(箱) => {
                            if self.ページ.ページ群.len() == usize::from(u16::MAX) {
                                return Err(エラー::新規(
                                    "DVIのページ数上限65535を超えました",
                                )
                                .位置付き(位置));
                            }
                            self.保留を書き出す()?;
                            self.ページ.ページ群.push(箱);
                            Ok(())
                        }
                    }
                }
                意味::原始(原始命令::形式出力) => {
                    if self.状態.群の深さ() > 0 {
                        return Err(エラー::新規("グループの中では\\dumpできません").位置付き(位置));
                    }
                    if !self.初期化 {
                        return Err(エラー::新規(
                            "\\dumpはINITEX（初期化実行）でのみ使えます",
                        )
                        .位置付き(位置));
                    }
                    self.段落を流す(節群, 段落, 前深さ)?;
                    self.終わりを出す(節群)?;
                    self.形式 = Some(形式::取り出す(&self.状態, &self.字体群)?);
                    return Ok(読み終わり::文書終了);
                }
                意味::原始(原始命令::終了) => {
                    if 終端 == 終端種::閉じる組 {
                        return Err(エラー::新規("グループが閉じられていません").位置付き(位置));
                    }
                    self.段落を流す(節群, 段落, 前深さ)?;
                    self.終わりを出す(節群)?;
                    if self.ページ.ページ群.is_empty() {
                        return Err(エラー::新規(
                            "ページがありません。\\shipout\\hbox{...}を指定してください",
                        )
                        .位置付き(位置));
                    }
                    return Ok(読み終わり::文書終了);
                }
                意味::未定義 => Err(未定義エラー(&片.入力)),
                _ => Err(エラー::新規("この命令・文字分類は箱の中で未対応です")),
            };
            結果.map_err(|失敗| 失敗.位置付き(位置))?;
            if 主リスト {
                self.寄与を流す(節群)?;
            }
        }
    }

    /// 節群の新しい寄与をページ組立へ渡す。
    fn 寄与を流す(&mut self, 節群: &mut Vec<ノード>) -> 結果<()> {
        for 節 in 節群.drain(..) {
            self.ページ.寄与(節);
        }
        self.ページ.処理する(&mut self.状態)
    }

    /// `\end` の残余を出す。tex.webのits_all_overと同じく、空でない
    /// 主リストへ空の箱・fillグルー・強制改行の罰金を足し、
    /// ページが残らなくなるまで繰り返す。
    fn 終わりを出す(&mut self, 節群: &mut Vec<ノード>) -> 結果<()> {
        self.寄与を流す(節群)?;
        while !self.ページ.空() {
            節群.push(ノード::箱(箱 {
                種: 箱種::横,
                幅: self.状態.寸法(寸法パラメタ::行幅),
                ..箱::default()
            }));
            節群.push(ノード::グルー(グルー仕様 {
                幅: 0,
                伸び: UNITY,
                縮み: 0,
                伸び次数: 次数::fill,
                縮み次数: 次数::通常,
            }));
            節群.push(ノード::ペナルティ(-(1 << 30)));
            self.寄与を流す(節群)?;
        }
        Ok(())
    }
    /// tex.web の new_graf の末尾。\everypar があれば、段落を始めた
    /// きっかけのトークンを入力へ戻したうえで、その手前に積む。
    /// 積んだ場合は呼び手が読み直しへ戻る。
    fn 毎段落を積む(&mut self, 片: &実行片) -> 結果<bool> {
        let Some(列) = self.状態.トークン列表(トークン列表パラメタ::毎段落)
        else {
            return Ok(false);
        };
        self.展開.戻す(片.入力.clone())?;
        self.展開.列を戻す(列.as_ref().clone())?;
        Ok(true)
    }

    /// tex.webのnew_graf。段落前グルーを縦リストへ置き、段落リストを開く。
    /// 主垂直リストでは原典の`mode=vmode`と同じく常に置く。
    fn 段落を始める(
        &mut self,
        節群: &mut Vec<ノード>,
        段落: &mut Option<Vec<ノード>>,
        主リスト: bool,
    ) {
        if 主リスト || !節群.is_empty() {
            節群.push(ノード::グルー(
                self.状態.グルー(グルーパラメタ::段落前),
            ));
        }
        *段落 = Some(vec![ノード::箱(箱 {
            種: 箱種::横,
            幅: self.状態.寸法(寸法パラメタ::段落字下げ),
            ..箱::default()
        })]);
    }

    /// 段落を改行し、行箱と行間グルー・行間の罰金を縦リストへ積む。
    /// tex.webのend_graf（line_breakとnormal_paragraph）。
    fn 段落を流す(
        &mut self,
        節群: &mut Vec<ノード>,
        段落: &mut Option<Vec<ノード>>,
        前深さ: &mut Option<i32>,
    ) -> 結果<()> {
        let Some(mut 中身) = 段落.take() else {
            return Ok(());
        };
        if 中身.is_empty() {
            // tex.web の end_graf は空の段落を無視する。
            return Ok(());
        }
        match 中身.last_mut() {
            Some(ノード::グルー(_)) => {
                *中身.last_mut().unwrap() = ノード::ペナルティ(INF_PENALTY);
            }
            _ => 中身.push(ノード::ペナルティ(INF_PENALTY)),
        }
        中身.push(ノード::グルー(
            self.状態.グルー(グルーパラメタ::段落末),
        ));
        let 行群 = self.改行する(中身)?;
        for 節 in 行群 {
            match 節 {
                ノード::箱(箱) => {
                    let 行間 = self.状態.グルー(グルーパラメタ::行間);
                    let 行スキップ = self.状態.グルー(グルーパラメタ::行スキップ);
                    let 行送り制限 = self.状態.寸法(寸法パラメタ::行送り制限);
                    if let Some(前) = *前深さ {
                        let 不足 = 行間.幅 - 前 - 箱.高さ;
                        if 不足 < 行送り制限 {
                            節群.push(ノード::グルー(行スキップ));
                        } else {
                            let mut グルー = 行間;
                            グルー.幅 = 不足;
                            節群.push(ノード::グルー(グルー));
                        }
                    }
                    *前深さ = Some(箱.深さ);
                    節群.push(ノード::箱(箱));
                }
                節 => 節群.push(節),
            }
        }
        // normal_paragraph
        if self.状態.整数(整数パラメタ::緩さ) != 0 {
            self.状態.整数を設定(整数パラメタ::緩さ, 0, false);
        }
        Ok(())
    }

    fn 節の寸法(&self, 節: &ノード) -> 結果<(i64, [i64; 4], i64)> {
        let mut 伸び = [0_i64; 4];
        let (幅, 縮み) = match 節 {
            ノード::文字 { 字体, 文字 } => {
                (i64::from(self.字体群[*字体].字形寸法を得る(*文字)?.幅), 0)
            }
            ノード::合字 { 字体, 字形 } => (
                i64::from(self.字体群[*字体].字形寸法を得る(char::from(字形.文字))?.幅),
                0,
            ),
            ノード::グルー(g) => {
                伸び[g.伸び次数.番号()] = i64::from(g.伸び);
                (i64::from(g.幅), i64::from(g.縮み))
            }
            ノード::カーン { 量, .. } => (i64::from(*量), 0),
            ノード::罫(罫) => (i64::from(罫.幅.unwrap_or(0)), 0),
            ノード::箱(箱) => (i64::from(箱.幅), 0),
            ノード::ペナルティ(_) => (0, 0),
            // tex.web の line_break は whatsit を幅0で通過する。
            ノード::特別 { .. } => (0, 0),
        };
        Ok((幅, 伸び, 縮み))
    }

    /// tex.webのline_break。段落リストを最適な改行位置で行箱へ分ける。
    fn 改行する(&mut self, mut 節群: Vec<ノード>) -> 結果<Vec<ノード>> {
        let n = 節群.len();
        for 節 in &mut 節群 {
            if let ノード::グルー(g) = 節
                && g.縮み次数 != 次数::通常
                && g.縮み != 0
            {
                // tex.webのfinite_shrink。無限の縮みは通常次数へ直して続ける。
                g.縮み次数 = 次数::通常;
            }
        }
        let mut 接頭 = 接頭表 {
            幅: vec![0; n + 1],
            伸び: vec![[0; 4]; n + 1],
            縮み: vec![0; n + 1],
        };
        for (i, 節) in 節群.iter().enumerate() {
            let (幅, 伸び, 縮み) = self.節の寸法(節)?;
            接頭.幅[i + 1] = 接頭.幅[i] + 幅;
            接頭.伸び[i + 1] = 接頭.伸び[i];
            for k in 0..4 {
                接頭.伸び[i + 1][k] += 伸び[k];
            }
            接頭.縮み[i + 1] = 接頭.縮み[i] + 縮み;
        }
        let 行幅 = i64::from(self.状態.寸法(寸法パラメタ::行幅));
        let 左 = self.状態.グルー(グルーパラメタ::左余白);
        let 右 = self.状態.グルー(グルーパラメタ::右余白);
        let mut 背景 = (
            i64::from(左.幅) + i64::from(右.幅),
            [0_i64; 4],
            i64::from(左.縮み) + i64::from(右.縮み),
        );
        背景.1[左.伸び次数.番号()] += i64::from(左.伸び);
        背景.1[右.伸び次数.番号()] += i64::from(右.伸び);

        let 予備許容度 = self.状態.整数(整数パラメタ::予備許容度);
        let 許容度 = self.状態.整数(整数パラメタ::許容度);
        let 緩さ = self.状態.整数(整数パラメタ::緩さ);
        let 緊急伸び = self.状態.寸法(寸法パラメタ::緊急伸び);
        let mut しきい値;
        let mut 二度目;
        let mut 最終;
        if 予備許容度 >= 0 {
            しきい値 = 予備許容度;
            二度目 = false;
            最終 = false;
        } else {
            しきい値 = 許容度;
            二度目 = true;
            最終 = 緊急伸び <= 0;
        }
        let mut 緊急加算 = false;
        let (区切り群, _最良行番号) = loop {
            if しきい値 > INF_BAD {
                しきい値 = INF_BAD;
            }
            let mut 能動群 = vec![能動節 {
                行番号: 1,
                適合度: DECENT_FIT,
                全不満度: 0,
                受動: None,
                直後幅: 0,
                直後伸び: [0; 4],
                直後縮み: 0,
            }];
            let mut 受動群: Vec<受動節> = Vec::new();
            let mut 前 = 0usize;
            let mut cur = 0usize;
            while cur < n && !能動群.is_empty() {
                match &節群[cur] {
                    ノード::グルー(_) => {
                        if 改行可能位置(&節群, 前) {
                            self.改行を試す(
                                &節群,
                                &接頭,
                                cur,
                                0,
                                しきい値,
                                最終,
                                行幅,
                                背景,
                                &mut 能動群,
                                &mut 受動群,
                            )?;
                        }
                    }
                    ノード::カーン { 明示: true, .. } => {
                        if cur + 1 < n && matches!(節群[cur + 1], ノード::グルー(_)) {
                            self.改行を試す(
                                &節群,
                                &接頭,
                                cur,
                                0,
                                しきい値,
                                最終,
                                行幅,
                                背景,
                                &mut 能動群,
                                &mut 受動群,
                            )?;
                        }
                    }
                    ノード::ペナルティ(罰) => {
                        self.改行を試す(
                            &節群,
                            &接頭,
                            cur,
                            *罰,
                            しきい値,
                            最終,
                            行幅,
                            背景,
                            &mut 能動群,
                            &mut 受動群,
                        )?;
                    }
                    _ => {}
                }
                前 = cur;
                cur += 1;
            }
            if cur == n {
                self.改行を試す(
                    &節群,
                    &接頭,
                    n,
                    EJECT_PENALTY,
                    しきい値,
                    最終,
                    行幅,
                    背景,
                    &mut 能動群,
                    &mut 受動群,
                )?;
                if !能動群.is_empty() {
                    let (選, 最良行, 実際) = 最良を選ぶ(&能動群, 緩さ);
                    if 緩さ == 0 || 実際 == 緩さ || 最終 {
                        let mut 列 = Vec::new();
                        let mut p = 能動群[選].受動;
                        while let Some(i) = p {
                            列.push(受動群[i].位置);
                            p = 受動群[i].前;
                        }
                        列.reverse();
                        break (列, 最良行);
                    }
                }
            }
            if !二度目 {
                しきい値 = 許容度;
                二度目 = true;
                最終 = 緊急伸び <= 0;
            } else if !緊急加算 {
                緊急加算 = true;
                背景.1[0] += i64::from(緊急伸び);
                最終 = true;
            } else {
                return Err(エラー::新規("段落の改行位置を見つけられません"));
            }
        };
        self.行を並べる(&節群, &区切り群)
    }

    /// tex.webのtry_break。
    #[allow(clippy::too_many_arguments)]
    fn 改行を試す(
        &self,
        節群: &[ノード],
        接頭: &接頭表,
        q: usize,
        mut pi: i32,
        しきい値: i32,
        最終: bool,
        行幅: i64,
        背景: (i64, [i64; 4], i64),
        能動群: &mut Vec<能動節>,
        受動群: &mut Vec<受動節>,
    ) -> 結果<()> {
        if pi.abs() >= INF_PENALTY {
            if pi > 0 {
                return Ok(());
            }
            pi = EJECT_PENALTY;
        }
        let 行罰 = self.状態.整数(整数パラメタ::行罰);
        let 隣接不満度 = self.状態.整数(整数パラメタ::隣接不満度);
        let mut 最小 = [AWFUL_BAD; 4];
        let mut 最良受動: [Option<usize>; 4] = [None; 4];
        let mut 最良行 = [0_i32; 4];
        let mut 最小値 = AWFUL_BAD;
        let mut old_l = 0_i32;
        let mut 直後: Option<(i64, [i64; 4], i64)> = None;
        let mut idx = 0usize;
        loop {
            let 末尾 = idx >= 能動群.len();
            let l = if 末尾 {
                i32::MAX
            } else {
                能動群[idx].行番号
            };
            if l > old_l {
                if 最小値 < AWFUL_BAD && (old_l != 0 || 末尾) {
                    if 直後.is_none() {
                        直後 = Some(self.アルファ(節群, 接頭, q)?);
                    }
                    let 限界 = if i64::from(隣接不満度.unsigned_abs()) >= AWFUL_BAD - 最小値
                    {
                        AWFUL_BAD - 1
                    } else {
                        最小値 + i64::from(隣接不満度.abs())
                    };
                    let (直後幅, 直後伸び, 直後縮み) = 直後.unwrap();
                    for fit in 0..4 {
                        if 最小[fit] <= 限界 {
                            let 受動番号 = 受動群.len();
                            受動群.push(受動節 {
                                位置: q,
                                前: 最良受動[fit],
                            });
                            能動群.insert(
                                idx,
                                能動節 {
                                    行番号: 最良行[fit] + 1,
                                    適合度: fit,
                                    全不満度: 最小[fit],
                                    受動: Some(受動番号),
                                    直後幅,
                                    直後伸び,
                                    直後縮み,
                                },
                            );
                            idx += 1;
                        }
                        最小[fit] = AWFUL_BAD;
                    }
                    最小値 = AWFUL_BAD;
                }
                if 末尾 {
                    break;
                }
                // easy_line=0 なので、行番号1以上は同じ同値類として扱う。
                old_l = i32::MAX - 1;
            }
            let (r適合度, r全不満度, r受動, r直後幅, r直後伸び, r直後縮み) = {
                let r = &能動群[idx];
                (
                    r.適合度,
                    r.全不満度,
                    r.受動,
                    r.直後幅,
                    r.直後伸び,
                    r.直後縮み,
                )
            };
            let 現在幅 = 背景.0 + 接頭.幅[q] - r直後幅;
            let mut 現在伸び = [0_i64; 4];
            for k in 0..4 {
                現在伸び[k] = 背景.1[k] + 接頭.伸び[q][k] - r直後伸び[k];
            }
            let 現在縮み = 背景.2 + 接頭.縮み[q] - r直後縮み;
            let 不足 = 行幅 - 現在幅;
            let (b, fit) = if 不足 > 0 {
                if 現在伸び[1] != 0 || 現在伸び[2] != 0 || 現在伸び[3] != 0 {
                    (0, DECENT_FIT)
                } else {
                    let b = 不満度を計算(不足, 現在伸び[0]);
                    let fit = if b > 12 {
                        if b > 99 { VERY_LOOSE_FIT } else { LOOSE_FIT }
                    } else {
                        DECENT_FIT
                    };
                    (b, fit)
                }
            } else {
                let b = if -不足 > 現在縮み {
                    INF_BAD + 1
                } else {
                    不満度を計算(-不足, 現在縮み)
                };
                (b, if b > 12 { TIGHT_FIT } else { DECENT_FIT })
            };
            let mut 人工 = false;
            let 残す;
            if b > INF_BAD || pi == EJECT_PENALTY {
                if 最終 && 最小値 == AWFUL_BAD && idx == 能動群.len() - 1 && idx == 0 {
                    人工 = true;
                    残す = false;
                } else if b > しきい値 {
                    能動群.remove(idx);
                    continue;
                } else {
                    残す = false;
                }
            } else if b > しきい値 {
                idx += 1;
                continue;
            } else {
                残す = true;
            }
            let mut d = if 人工 {
                0
            } else {
                let mut d = i64::from(行罰) + i64::from(b);
                if d.abs() >= 10000 {
                    d = 100_000_000;
                } else {
                    d *= d;
                }
                if pi != 0 {
                    if pi > 0 {
                        d += i64::from(pi) * i64::from(pi);
                    } else if pi > EJECT_PENALTY {
                        d -= i64::from(pi) * i64::from(pi);
                    }
                }
                if (fit as i32 - r適合度 as i32).abs() > 1 {
                    d += i64::from(隣接不満度);
                }
                d
            };
            d += r全不満度;
            if d <= 最小[fit] {
                最小[fit] = d;
                最良受動[fit] = r受動;
                最良行[fit] = l;
                if d < 最小値 {
                    最小値 = d;
                }
            }
            if 残す {
                idx += 1;
            } else {
                能動群.remove(idx);
            }
        }
        Ok(())
    }

    /// tex.webの@<Compute the values of |break_width|@>。
    fn アルファ(
        &self,
        節群: &[ノード],
        接頭: &接頭表,
        q: usize,
    ) -> 結果<(i64, [i64; 4], i64)> {
        let n = 節群.len();
        let mut 幅 = 接頭.幅[q];
        let mut 伸び = 接頭.伸び[q];
        let mut 縮み = 接頭.縮み[q];
        let mut j = q;
        while j < n {
            match &節群[j] {
                ノード::グルー(g) => {
                    幅 += i64::from(g.幅);
                    伸び[g.伸び次数.番号()] += i64::from(g.伸び);
                    縮み += i64::from(g.縮み);
                }
                ノード::ペナルティ(_) => {}
                ノード::カーン { 量, 明示: true } => 幅 += i64::from(*量),
                ノード::カーン { 明示: false, .. } => break,
                _ => break,
            }
            j += 1;
        }
        Ok((幅, 伸び, 縮み))
    }

    /// tex.webのpost_line_break。選ばれた区切りで各行をhpackし、縦リストへ積む。
    fn 行を並べる(
        &mut self, 節群: &[ノード], 区切り群: &[usize]
    ) -> 結果<Vec<ノード>> {
        let n = 節群.len();
        let 行幅 = i64::from(self.状態.寸法(寸法パラメタ::行幅));
        let 左 = self.状態.グルー(グルーパラメタ::左余白);
        let 右 = self.状態.グルー(グルーパラメタ::右余白);
        let 行間罰 = self.状態.整数(整数パラメタ::行間罰);
        let 孤児罰 = self.状態.整数(整数パラメタ::孤児罰);
        let 寡婦罰 = self.状態.整数(整数パラメタ::寡婦罰);
        let 最終行 = i32::try_from(区切り群.len()).unwrap_or(i32::MAX) + 1;
        let mut 出力 = Vec::new();
        let mut 行頭 = 0usize;
        for (k, &区切り) in 区切り群.iter().enumerate() {
            let 行番号 = i32::try_from(k).unwrap_or(i32::MAX) + 1;
            let 次 = 区切り群.get(k + 1).copied();
            let mut 行 = Vec::new();
            if 左 != ゼログルー() {
                行.push(ノード::グルー(左));
            }
            if 区切り == n {
                行.extend(節群[行頭..n].iter().cloned());
                行.push(ノード::グルー(右));
            } else {
                match &節群[区切り] {
                    ノード::グルー(_) => {
                        行.extend(節群[行頭..区切り].iter().cloned());
                        行.push(ノード::グルー(右));
                    }
                    ノード::ペナルティ(_) => {
                        行.extend(節群[行頭..=区切り].iter().cloned());
                        行.push(ノード::グルー(右));
                    }
                    ノード::カーン { .. } => {
                        // 原典はカーンをゼロ幅にして行へ残す。
                        for 節 in &節群[行頭..=区切り] {
                            let mut 節 = 節.clone();
                            if let ノード::カーン { 量, .. } = &mut 節 {
                                *量 = 0;
                            }
                            行.push(節);
                        }
                        行.push(ノード::グルー(右));
                    }
                    _ => {
                        行.extend(節群[行頭..=区切り].iter().cloned());
                        行.push(ノード::グルー(右));
                    }
                }
            }
            行頭 = 区切り + 1;
            let 上限 = 次.unwrap_or(n);
            while 行頭 < 上限
                && matches!(
                    節群[行頭],
                    ノード::グルー(_)
                        | ノード::ペナルティ(_)
                        | ノード::カーン { 明示: true, .. }
                )
            {
                行頭 += 1;
            }
            let 箱 = hpack(行, 行幅, 仕様種::正確, &self.字体群)?;
            self.状態.最終不満度を設定(箱.不満度);
            出力.push(ノード::箱(箱));
            if 行番号 + 1 != 最終行 {
                let mut 罰 = i64::from(行間罰);
                if 行番号 == 1 {
                    罰 += i64::from(孤児罰);
                }
                if 行番号 + 2 == 最終行 {
                    罰 += i64::from(寡婦罰);
                }
                if 罰 != 0 {
                    let 罰 = i32::try_from(罰).unwrap_or(if 罰 < 0 { i32::MIN } else { i32::MAX });
                    出力.push(ノード::ペナルティ(罰));
                }
            }
        }
        Ok(出力)
    }

    /// 族と大きさの数式字体。
    fn 数式字体(&self, 族: u8, 大きさ: usize) -> 結果<&フォント> {
        let 番号 = self.状態.数式フォント(族, 大きさ).ok_or_else(|| {
            エラー::新規(format!(
                "数式フォント（族{族}）が未定義です。\\textfont{族}=... を指定してください"
            ))
        })?;
        Ok(&self.字体群[番号])
    }

    /// 数式シンボル字体（族2）のfontdimen。
    fn 数式パラメータ(&self, 大きさ: usize, 番号: usize) -> i32 {
        self.状態
            .数式フォント(2, 大きさ)
            .map(|字体| self.字体群[字体].パラメータ(番号))
            .unwrap_or(0)
    }

    /// 数式拡張字体（族3）のfontdimen。
    fn 拡張パラメータ(&self, 大きさ: usize, 番号: usize) -> i32 {
        self.状態
            .数式フォント(3, 大きさ)
            .map(|字体| self.字体群[字体].パラメータ(番号))
            .unwrap_or(0)
    }

    /// tex.webのcur_mu。
    fn 数式単位(&self, 大きさ: usize) -> i32 {
        x_over_n(self.数式パラメータ(大きさ, 6), 18)
    }

    fn mu倍(&self, 値: i32, mu: i32) -> i32 {
        xn_over_d(値, mu, 65536)
    }

    /// tex.webのmath_glue。
    fn 数式グルー(&self, g: グルー仕様, mu: i32) -> グルー仕様 {
        グルー仕様 {
            幅: self.mu倍(g.幅, mu),
            伸び: if g.伸び次数 == 次数::通常 {
                self.mu倍(g.伸び, mu)
            } else {
                g.伸び
            },
            縮み: if g.縮み次数 == 次数::通常 {
                self.mu倍(g.縮み, mu)
            } else {
                g.縮み
            },
            伸び次数: g.伸び次数,
            縮み次数: g.縮み次数,
        }
    }

    /// tex.webのscan_dimen(mu=true, inf=false, shortcut=false)。
    fn mu寸法を読む(&mut self) -> 結果<i32> {
        self.寸法を読む種(false, true).map(|(値, _)| 値)
    }

    /// tex.webのscan_glue(mu_val)。
    fn muグルーを読む(&mut self) -> 結果<グルー仕様> {
        self.展開.グルーを読む(&mut self.状態, true)
    }

    /// tex.webのscan_fifteen_bit_int。
    fn 十五ビット整数を読む(&mut self, 位置: usize) -> 結果<i32> {
        let 値 = self.整数を読む(位置)?;
        if !(0..=0x7FFF).contains(&値) {
            return Err(エラー::新規("数式文字コードは0から32767までです").位置付き(位置));
        }
        Ok(値 as i32)
    }

    /// tex.webのscan_twenty_seven_bit_int。
    fn 二十七ビット整数を読む(&mut self, 位置: usize) -> 結果<i32> {
        let 値 = self.整数を読む(位置)?;
        if !(0..=0x7FF_FFFF).contains(&値) {
            return Err(エラー::新規("区切りコードは0から2^27-1までです").位置付き(位置));
        }
        Ok(値 as i32)
    }

    /// tex.webのscan_delimiter。`根号` は\.{\\radical} の後か。
    fn 区切りを読む(&mut self, 根号: bool, 位置: usize) -> 結果<区切> {
        let 値 = if 根号 {
            self.二十七ビット整数を読む(位置)?
        } else {
            let 片 = self.空白等を飛ばす()?;
            match 片.意味 {
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    if u32::from(文字) < 256 {
                        self.状態.区切りコード(文字 as u8)
                    } else {
                        -1
                    }
                }
                意味::原始(原始命令::区切り文字) => {
                    self.二十七ビット整数を読む(片.入力.位置())?
                }
                _ => -1,
            }
        };
        if 値 < 0 {
            return Err(エラー::新規(
                "区切りがありません（'(' などの文字か \\delimiter が必要です）",
            )
            .位置付き(位置));
        }
        Ok(区切::コードから(値))
    }

    /// 数式モードでの文字の原子。tex.webのset_math_char。
    fn 数式コードから原子(&self, コード: i32) -> 数式節 {
        let 族 = ((コード / 256) % 16) as u8;
        let 文字 = (コード % 256) as u8;
        let (種, 族) = if コード >= 可変族コード {
            let 現在 = self.状態.整数(整数パラメタ::現在族);
            (
                数式原子種::通常,
                if (0..16).contains(&現在) {
                    現在 as u8
                } else {
                    族
                },
            )
        } else {
            (
                match コード / 4096 {
                    1 => 数式原子種::演算子,
                    2 => 数式原子種::二項,
                    3 => 数式原子種::関係,
                    4 => 数式原子種::開き,
                    5 => 数式原子種::閉じ,
                    6 => 数式原子種::句読点,
                    7 => 数式原子種::内部,
                    _ => 数式原子種::通常,
                },
                族,
            )
        };
        数式節::原子 {
            種,
            核: 数式場::文字 {
                族,
                文字,
                本文文字: false,
            },
            下: 数式場::空,
            上: 数式場::空,
            限界: 数式限界種::通常,
        }
    }

    /// 数式の文字を一つの場にする。族の選択はscan_mathと同じ。
    fn 数式文字の場(&self, 文字: char, 位置: usize) -> 結果<数式場> {
        if u32::from(文字) >= 256 {
            return Err(エラー::新規("数式ではU+00FFまでの文字だけを扱います").位置付き(位置));
        }
        let コード = self.状態.数式コード(文字 as u8);
        let 族 = ((コード / 256) % 16) as u8;
        let 文字 = (コード % 256) as u8;
        let 族 = if コード >= 可変族コード {
            let 現在 = self.状態.整数(整数パラメタ::現在族);
            if (0..16).contains(&現在) {
                現在 as u8
            } else {
                族
            }
        } else {
            族
        };
        Ok(数式場::文字 {
            族,
            文字,
            本文文字: false,
        })
    }

    /// scan_math の一項目。文字か`\mathchar`か`{...}`。
    fn 数式場を読む(&mut self) -> 結果<数式場> {
        let 片 = self
            .読み()?
            .ok_or_else(|| エラー::新規("数式の項目が必要です").位置付き(self.終端))?;
        let 位置 = 片.入力.位置();
        match 片.意味 {
            意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                self.数式文字の場(文字, 位置)
            }
            意味::文字(_, 文字分類::群開始) => {
                self.状態.群に入る()?;
                let 内 = self.数式列を読む(数式終端::群);
                self.状態.群を出る()?;
                Ok(数式場::リスト(内?.列))
            }
            意味::原始(原始命令::数式文字) => {
                let コード = self.十五ビット整数を読む(位置)?;
                let 原子 = self.数式コードから原子(コード);
                match 原子 {
                    数式節::原子 { 核, .. } => Ok(核),
                    _ => unreachable!(),
                }
            }
            意味::原始(原始命令::数式文字指定(コード)) => {
                let 原子 = self.数式コードから原子(コード);
                match 原子 {
                    数式節::原子 { 核, .. } => Ok(核),
                    _ => unreachable!(),
                }
            }
            // tex.web の mmode+char_num: 番号を読んで数式の文字にする。
            意味::原始(原始命令::文字番号) => {
                let コード = self.文字番号を読む(位置)?;
                self.数式文字の場(char::from(コード), 位置)
            }
            // tex.web の mmode+char_given。
            意味::原始(原始命令::文字指定(コード)) => {
                self.数式文字の場(char::from(コード as u8), 位置)
            }
            意味::原始(原始命令::区切り文字) => {
                let 値 = self.二十七ビット整数を読む(位置)?;
                let コード = 値 / 0x10000;
                Ok(数式場::文字 {
                    族: ((コード / 256) % 16) as u8,
                    文字: (コード % 256) as u8,
                    本文文字: false,
                })
            }
            _ => Err(
                エラー::新規("上付き・下付き・原子の核には文字か{...}が必要です")
                    .位置付き(位置),
            ),
        }
    }

    /// `^` と `_`。tex.webのsub_sup。
    fn 上下を付ける(&mut self, 列: &mut Vec<数式節>, 上か: bool) -> 結果<()> {
        let 対象 = match 列.last() {
            Some(数式節::原子 { .. }) => 列.len() - 1,
            _ => {
                列.push(数式節::原子 {
                    種: 数式原子種::通常,
                    核: 数式場::空,
                    下: 数式場::空,
                    上: 数式場::空,
                    限界: 数式限界種::通常,
                });
                列.len() - 1
            }
        };
        let 場 = self.数式場を読む()?;
        if let 数式節::原子 { 上, 下, .. } = &mut 列[対象] {
            let 枠 = if 上か { 上 } else { 下 };
            if !枠.空か() {
                return Err(エラー::新規(if 上か {
                    "上付きが二重です"
                } else {
                    "下付きが二重です"
                }));
            }
            *枠 = 場;
        }
        Ok(())
    }

    /// `{...}` の数式群を一つの原子にまとめる。tex.webのmath_groupの単純化。
    fn まとめた群(&self, 内: Vec<数式節>) -> 数式節 {
        if let [
            数式節::原子 {
                種: 数式原子種::通常,
                核,
                下: 数式場::空,
                上: 数式場::空,
                ..
            },
        ] = 内.as_slice()
        {
            return 数式節::原子 {
                種: 数式原子種::通常,
                核: 核.clone(),
                下: 数式場::空,
                上: 数式場::空,
                限界: 数式限界種::通常,
            };
        }
        数式節::原子 {
            種: 数式原子種::通常,
            核: 数式場::リスト(内),
            下: 数式場::空,
            上: 数式場::空,
            限界: 数式限界種::通常,
        }
    }

    /// 数式リストを読む。`\over` 系は列の残りを分母にして一つの分数にまとめる。
    fn 数式列を読む(&mut self, 終端: 数式終端) -> 結果<読んだ数式> {
        let mut 列 = Vec::new();
        let mut 分数: Option<分数指定> = None;
        loop {
            // 数式モードを保つ（表示は mmode、行内は -mmode）。
            self.状態.モードを設定(self.数式モード);
            let Some(片) = self.読み()? else {
                return Err(エラー::新規("数式が閉じられていません").位置付き(self.終端));
            };
            let 位置 = 片.入力.位置();
            if 割当命令か(&片.意味) {
                self.割り当てる(片)?;
                continue;
            }
            let 終わり = match 片.意味 {
                意味::文字(_, 文字分類::数式移動) => match 終端 {
                    数式終端::群 => {
                        return Err(エラー::新規("数式の中の余分な$です").位置付き(位置));
                    }
                    数式終端::右 => {
                        return Err(エラー::新規("\\left に対応する\\right がありません")
                            .位置付き(位置));
                    }
                    数式終端::数式(表示) => {
                        if 表示 {
                            let 次 = self.読み()?;
                            if !matches!(
                                次,
                                Some(次)
                                    if matches!(次.意味, 意味::文字(_, 文字分類::数式移動))
                            ) {
                                return Err(
                                    エラー::新規("表示数式は$$で閉じてください").位置付き(位置)
                                );
                            }
                        }
                        true
                    }
                },
                意味::文字(_, 文字分類::群終了) => match 終端 {
                    数式終端::群 => true,
                    _ => {
                        return Err(エラー::新規("数式の中の余分な}です").位置付き(位置));
                    }
                },
                意味::文字(_, 文字分類::群開始) => {
                    self.状態.群に入る()?;
                    let 内 = self.数式列を読む(数式終端::群);
                    self.状態.群を出る()?;
                    列.push(self.まとめた群(内?.列));
                    false
                }
                意味::空白 => false,
                意味::文字(文字, 文字分類::英字 | 文字分類::その他) => {
                    if u32::from(文字) >= 256 {
                        return Err(エラー::新規("数式ではU+00FFまでの文字だけを扱います")
                            .位置付き(位置));
                    }
                    let コード = self.状態.数式コード(文字 as u8);
                    列.push(self.数式コードから原子(コード));
                    false
                }
                意味::文字(_, 文字分類::上付き) => {
                    self.上下を付ける(&mut 列, true)?;
                    false
                }
                意味::文字(_, 文字分類::下付き) => {
                    self.上下を付ける(&mut 列, false)?;
                    false
                }
                意味::原始(原始命令::数式文字) => {
                    let コード = self.十五ビット整数を読む(位置)?;
                    列.push(self.数式コードから原子(コード));
                    false
                }
                意味::原始(原始命令::数式文字指定(コード)) => {
                    列.push(self.数式コードから原子(コード));
                    false
                }
                // tex.web の mmode+char_num: 番号を読んで文字として読み直す。
                意味::原始(原始命令::文字番号) => {
                    let コード = self.文字番号を読む(位置)?;
                    self.文字を戻す(コード, 位置)?;
                    continue;
                }
                // tex.web の mmode+char_given。
                意味::原始(原始命令::文字指定(コード)) => {
                    列.push(self.数式コードから原子(self.状態.数式コード(コード as u8)));
                    false
                }
                意味::原始(原始命令::数式原子(種)) => {
                    let 核 = self.数式場を読む()?;
                    列.push(数式節::原子 {
                        種,
                        核,
                        下: 数式場::空,
                        上: 数式場::空,
                        限界: 数式限界種::通常,
                    });
                    false
                }
                意味::原始(原始命令::上下移動(上げる)) => {
                    // tex.web の mmode+vmove。箱を通常原子として置く。
                    let (量, _) = self.寸法を読む(false)?;
                    if let Some(mut 子) = self.箱源を読む()? {
                        子.移動量 = if 上げる { -量 } else { 量 };
                        列.push(数式節::原子 {
                            種: 数式原子種::通常,
                            核: 数式場::箱(子),
                            下: 数式場::空,
                            上: 数式場::空,
                            限界: 数式限界種::通常,
                        });
                    }
                    false
                }
                意味::原始(原始命令::左右移動(左)) => {
                    // tex.web の mmode+hmove は禁止。トークンを無視して続行する。
                    self.不正な命令を報告する(if 左 { "moveleft" } else { "moveright" });
                    false
                }
                意味::原始(原始命令::箱取り出し | 原始命令::箱複写) => {
                    let 複写 = matches!(片.意味, 意味::原始(原始命令::箱複写));
                    let 番号 = self.八ビット整数を読む(位置)?;
                    let 子 = if 複写 {
                        self.状態.箱(番号).cloned()
                    } else {
                        self.状態.箱を取り出す(番号)
                    };
                    if let Some(子) = 子 {
                        列.push(数式節::原子 {
                            種: 数式原子種::通常,
                            核: 数式場::箱(子),
                            下: 数式場::空,
                            上: 数式場::空,
                            限界: 数式限界種::通常,
                        });
                    }
                    false
                }
                意味::原始(原始命令::分数(種)) => {
                    if 分数.is_some() {
                        return Err(エラー::新規("分数指定が二重です。{ }で囲んでください")
                            .位置付き(位置));
                    }
                    let 線幅 = match 種 {
                        分数種::上 => None,
                        分数種::重ね => Some(0),
                        分数種::幅指定 => Some(self.寸法を読む(false)?.0),
                    };
                    分数 = Some(分数指定 {
                        分子: std::mem::take(&mut 列),
                        線幅,
                        左区切り: None,
                        右区切り: None,
                    });
                    false
                }
                意味::原始(原始命令::区切り分数(種)) => {
                    if 分数.is_some() {
                        return Err(エラー::新規("分数指定が二重です。{ }で囲んでください")
                            .位置付き(位置));
                    }
                    // tex.web の math_fraction: 区切りを読んでから太さを決める。
                    let 左 = self.区切りを読む(false, 位置)?;
                    let 右 = self.区切りを読む(false, 位置)?;
                    let 線幅 = match 種 {
                        分数種::上 => None,
                        分数種::重ね => Some(0),
                        分数種::幅指定 => Some(self.寸法を読む(false)?.0),
                    };
                    分数 = Some(分数指定 {
                        分子: std::mem::take(&mut 列),
                        線幅,
                        左区切り: Some(左),
                        右区切り: Some(右),
                    });
                    false
                }
                意味::原始(原始命令::数式選択) => {
                    // tex.web の append_choices: 四つの `{...}` を順に読む。
                    let 表示 = self.数式群を読む()?;
                    let 本文 = self.数式群を読む()?;
                    let スクリプト = self.数式群を読む()?;
                    let スクリプトスクリプト = self.数式群を読む()?;
                    列.push(数式節::選択 {
                        表示,
                        本文,
                        スクリプト,
                        スクリプトスクリプト,
                    });
                    false
                }
                意味::原始(原始命令::数式様式(様式)) => {
                    列.push(数式節::様式(様式));
                    false
                }
                // tex.web の any_mode(extension): 数式では mlist へ whatsit を
                // 付ける。\immediate は \special には効かない（入力へ戻す）。
                意味::原始(原始命令::特別) => {
                    列.push(数式節::特別(self.特別を読む()?));
                    false
                }
                意味::原始(原始命令::即時) => {
                    self.即時を実行する()?;
                    false
                }
                意味::原始(原始命令::数式カーン) => {
                    let 量 = self.mu寸法を読む()?;
                    列.push(数式節::カーン { 量, mu: true });
                    false
                }
                意味::原始(原始命令::数式グルー) => {
                    let 仕様 = self.muグルーを読む()?;
                    列.push(数式節::グルー {
                        仕様,
                        種類: 数式グルー種::mu,
                    });
                    false
                }
                意味::原始(原始命令::非スクリプト) => {
                    列.push(数式節::グルー {
                        仕様: グルー仕様::新規(0),
                        種類: 数式グルー種::条件,
                    });
                    false
                }
                意味::原始(原始命令::上線) => {
                    let 核 = self.数式場を読む()?;
                    列.push(数式節::上線 { 核 });
                    false
                }
                意味::原始(原始命令::下線) => {
                    let 核 = self.数式場を読む()?;
                    列.push(数式節::下線 { 核 });
                    false
                }
                意味::原始(原始命令::左右区切り(左)) => {
                    if !左 {
                        match 終端 {
                            数式終端::右 => true,
                            _ => {
                                return Err(エラー::新規("余分な\\rightです").位置付き(位置));
                            }
                        }
                    } else {
                        let 左区切 = self.区切りを読む(false, 位置)?;
                        self.状態.群に入る()?;
                        let 内 = self.数式列を読む(数式終端::右);
                        let 内 = match 内 {
                            Ok(内) => 内.列,
                            Err(失敗) => {
                                self.状態.群を出る()?;
                                return Err(失敗);
                            }
                        };
                        let 右区切 = self.区切りを読む(false, 位置)?;
                        self.状態.群を出る()?;
                        let mut 中身 = Vec::with_capacity(内.len() + 2);
                        中身.push(数式節::境界 {
                            左: true,
                            区切り: 左区切,
                        });
                        中身.extend(内);
                        中身.push(数式節::境界 {
                            左: false,
                            区切り: 右区切,
                        });
                        列.push(数式節::原子 {
                            種: 数式原子種::内部,
                            核: 数式場::リスト(中身),
                            下: 数式場::空,
                            上: 数式場::空,
                            限界: 数式限界種::通常,
                        });
                        false
                    }
                }
                意味::原始(原始命令::式番号(左)) => {
                    // tex.web の start_eq_no: 表示数式の最上位でだけ許す。
                    if !matches!(終端, 数式終端::数式(true)) {
                        return Err(エラー::新規(
                            "\\eqno と \\leqno は表示数式の中だけで使えます",
                        )
                        .位置付き(位置));
                    }
                    let 式 = match 分数.take() {
                        Some(分数) => vec![数式節::分数 {
                            分子: 分数.分子,
                            分母: std::mem::take(&mut 列),
                            線幅: 分数.線幅,
                            左区切り: 分数.左区切り,
                            右区切り: 分数.右区切り,
                        }],
                        None => std::mem::take(&mut 列),
                    };
                    // 式番号は本文様式の mlist として `$` まで読む。
                    // 原典の start_eq_no は通常の数式モード（-mmode）へ入る。
                    let 前の数式モード = self.数式モード;
                    self.数式モード = モード::内部数式();
                    let 番号 = self.数式列を読む(数式終端::数式(false));
                    self.数式モード = 前の数式モード;
                    let 番号 = 番号?;
                    // 表示数式を閉じる残りの `$` を読む（原典の「もう一つの$」の検査）。
                    let 次 = self.読み()?;
                    if !matches!(
                        次,
                        Some(片) if matches!(片.意味, 意味::文字(_, 文字分類::数式移動))
                    ) {
                        return Err(
                            エラー::新規("表示数式は$$で閉じてください").位置付き(位置)
                        );
                    }
                    return Ok(読んだ数式 {
                        列: 式,
                        式番号: Some((左, 番号.列)),
                    });
                }
                意味::原始(原始命令::根号) => {
                    let 区切り = self.区切りを読む(true, 位置)?;
                    let 核 = self.数式場を読む()?;
                    列.push(数式節::原子 {
                        種: 数式原子種::通常,
                        核: 数式場::根号 {
                            区切り,
                            核: Box::new(核),
                        },
                        下: 数式場::空,
                        上: 数式場::空,
                        限界: 数式限界種::通常,
                    });
                    false
                }
                意味::原始(原始命令::数式アクセント) => {
                    let コード = self.十五ビット整数を読む(位置)?;
                    let mut 族 = ((コード / 256) % 16) as u8;
                    if コード >= 可変族コード {
                        let 現在 = self.状態.整数(整数パラメタ::現在族);
                        if (0..16).contains(&現在) {
                            族 = 現在 as u8;
                        }
                    }
                    let 核 = self.数式場を読む()?;
                    列.push(数式節::原子 {
                        種: 数式原子種::通常,
                        核: 数式場::アクセント {
                            族,
                            文字: (コード % 256) as u8,
                            核: Box::new(核),
                        },
                        下: 数式場::空,
                        上: 数式場::空,
                        限界: 数式限界種::通常,
                    });
                    false
                }
                意味::原始(原始命令::中央揃え) => {
                    let 箱 = self.箱を読む(箱種::縦)?;
                    列.push(数式節::原子 {
                        種: 数式原子種::通常,
                        核: 数式場::中央箱(箱),
                        下: 数式場::空,
                        上: 数式場::空,
                        限界: 数式限界種::通常,
                    });
                    false
                }
                意味::原始(原始命令::区切り文字) => {
                    let 値 = self.二十七ビット整数を読む(位置)?;
                    let コード = 値 / 0x10000;
                    列.push(self.数式コードから原子(コード));
                    false
                }
                意味::原始(原始命令::限界指定(限界)) => {
                    if let Some(数式節::原子 {
                        種: 数式原子種::演算子,
                        限界: 現在,
                        ..
                    }) = 列.last_mut()
                    {
                        *現在 = 限界;
                    }
                    false
                }
                意味::原始(原始命令::罰金) => {
                    let 値 = self.整数を読む(位置)?;
                    let 値 = i32::try_from(値).map_err(|_| {
                        エラー::新規("罰金が32ビットの範囲を超えました").位置付き(位置)
                    })?;
                    列.push(数式節::罰金(値));
                    false
                }
                意味::原始(原始命令::段落) => {
                    return Err(エラー::新規("数式の中の\\parです").位置付き(位置));
                }
                意味::原始(原始命令::終了) => {
                    return Err(エラー::新規("数式の中で\\endが現れました").位置付き(位置));
                }
                意味::原始(原始命令::表示) => {
                    self.意味を表示する()?;
                    false
                }
                意味::原始(原始命令::値表示) => {
                    self.値を表示する()?;
                    false
                }
                意味::原始(原始命令::メッセージ) => {
                    self.メッセージを出す()?;
                    false
                }
                _ => {
                    return Err(
                        エラー::新規("この命令・文字分類は数式の中で未対応です").位置付き(位置)
                    );
                }
            };
            if 終わり {
                return Ok(読んだ数式 {
                    列: match 分数 {
                        Some(分数) => vec![数式節::分数 {
                            分子: 分数.分子,
                            分母: 列,
                            線幅: 分数.線幅,
                            左区切り: 分数.左区切り,
                            右区切り: 分数.右区切り,
                        }],
                        None => 列,
                    },
                    式番号: None,
                });
            }
        }
    }

    /// `{...}` を一つの数式リストとして読む。\mathchoice の四つの引数に使う。
    fn 数式群を読む(&mut self) -> 結果<Vec<数式節>> {
        let 片 = self
            .読み()?
            .ok_or_else(|| エラー::新規("数式の群がありません").位置付き(self.終端))?;
        let 位置 = 片.入力.位置();
        if !matches!(片.意味, 意味::文字(_, 文字分類::群開始)) {
            return Err(エラー::新規("数式の群は{で始めてください").位置付き(位置));
        }
        self.状態.群に入る()?;
        let 内 = self.数式列を読む(数式終端::群);
        self.状態.群を出る()?;
        Ok(内?.列)
    }

    /// `$` の処理。tex.webのinit_math〜after_mathの部分集合。
    fn 数式移動を扱う(
        &mut self,
        種: 箱種,
        節群: &mut Vec<ノード>,
        段落: &mut Option<Vec<ノード>>,
        前深さ: &mut Option<i32>,
    ) -> 結果<()> {
        let 表示 = match self.読み()? {
            Some(次) if matches!(次.意味, 意味::文字(_, 文字分類::数式移動)) => {
                true
            }
            Some(次) => {
                self.戻す(vec![次])?;
                false
            }
            None => false,
        };
        if 表示 {
            let 中身あり = 段落.as_ref().is_some_and(|中身| {
                !中身.is_empty()
                    && !中身
                        .iter()
                        .all(|節| matches!(節, ノード::箱(箱) if 箱.節群.is_empty() && 箱.幅 >= 0))
            });
            if 中身あり {
                self.段落を流す(節群, 段落, 前深さ)?;
                // tex.web の init_math: 直前の行箱から pre_display_size を求める。
                let 行 = 節群.iter().rev().find_map(|節| match 節 {
                    ノード::箱(箱) if 箱.種 == 箱種::横 => Some(箱.clone()),
                    _ => None,
                });
                self.表示前寸法 = match 行 {
                    Some(行) => self.行の自然幅(&行),
                    None => -MAX_DIMEN,
                };
            } else {
                // 空の段落でも原典は行を作って幅を測る。中身は空の箱だけなので、
                // 段落末と右余白を足して行幅へ詰めた行と同じになる。
                let mut 行 = 段落.take().unwrap_or_default();
                行.push(ノード::グルー(self.状態.グルー(グルーパラメタ::段落末)));
                行.push(ノード::グルー(self.状態.グルー(グルーパラメタ::右余白)));
                let 行幅 = i64::from(self.状態.寸法(寸法パラメタ::行幅));
                let 行 = hpack(行, 行幅, 仕様種::正確, &self.字体群)?;
                self.表示前寸法 = self.行の自然幅(&行);
            }
        }
        self.数式を組む(節群, 段落, 前深さ, 表示, 種 == 箱種::縦)
    }

    /// tex.web の @<Calculate the natural width, |w|, by which the characters of
    /// the final line extend to the right of the reference point, plus two ems@>。
    /// 直前の行箱の「見える」節の右端を求める。伸縮のあるグルーより後ろに
    /// 見える節があれば、位置は機械依存の丸めを含まないので最大寸法になる。
    fn 行の自然幅(&self, 行: &箱) -> i32 {
        let quad = self
            .状態
            .字体()
            .map(|字体| self.字体群[字体].パラメータ(5))
            .unwrap_or(0);
        let mut v = i64::from(行.移動量) + 2 * i64::from(quad);
        let mut w = -i64::from(MAX_DIMEN);
        for 節 in &行.節群 {
            let (幅, 見える) = match 節 {
                ノード::文字 { 字体, 文字 } => (
                    self.字体群[*字体]
                        .字形寸法を得る(*文字)
                        .map(|詳細| 詳細.幅)
                        .unwrap_or(0),
                    true,
                ),
                ノード::合字 { 字体, 字形 } => (
                    self.字体群[*字体]
                        .字形寸法を得る(char::from(字形.文字))
                        .map(|詳細| 詳細.幅)
                        .unwrap_or(0),
                    true,
                ),
                ノード::箱(箱) => (箱.幅, true),
                ノード::罫(罫) => (罫.幅.unwrap_or(0), true),
                ノード::カーン { 量, .. } => (*量, false),
                ノード::グルー(g) => {
                    let 伸縮が一致 = match 行.グルー符号 {
                        グルー符号::伸び => 行.グルー次数 == g.伸び次数 && g.伸び != 0,
                        グルー符号::縮み => 行.グルー次数 == g.縮み次数 && g.縮み != 0,
                        _ => false,
                    };
                    if 伸縮が一致 {
                        v = i64::from(MAX_DIMEN);
                    }
                    (g.幅, false)
                }
                ノード::ペナルティ(_) => (0, false),
                // tex.web の @<Let d be the width of the whatsit@> は d:=0 で、
                // 「見える」節にはしない。
                ノード::特別 { .. } => (0, false),
            };
            if 見える {
                if v < i64::from(MAX_DIMEN) {
                    v += i64::from(幅);
                    w = v;
                } else {
                    w = i64::from(MAX_DIMEN);
                    break;
                }
            } else if v < i64::from(MAX_DIMEN) {
                v += i64::from(幅);
            }
        }
        i32::try_from(w).unwrap_or(MAX_DIMEN)
    }

    /// 数式リストを読み、hlist へ変換して現在のリストへ置く。
    /// `再開` は表示数式の後で段落を続けるか（縦リストのとき）。
    fn 数式を組む(
        &mut self,
        節群: &mut Vec<ノード>,
        段落: &mut Option<Vec<ノード>>,
        前深さ: &mut Option<i32>,
        表示: bool,
        再開: bool,
    ) -> 結果<()> {
        self.状態.群に入る()?;
        self.状態.整数を設定(整数パラメタ::現在族, -1, false);
        let 前の数式モード = self.数式モード;
        self.数式モード = if 表示 {
            モード::数式()
        } else {
            モード::内部数式()
        };
        let 読んだ = self.数式列を読む(数式終端::数式(表示));
        self.数式モード = 前の数式モード;
        let 読んだ = match 読んだ {
            Ok(読んだ) => 読んだ,
            Err(失敗) => {
                self.状態.群を出る()?;
                return Err(失敗);
            }
        };
        let 列 = 読んだ.列;
        let 式番号 = 読んだ.式番号;
        let 様式 = if 表示 { 表示様式 } else { 本文様式 };
        let 罰金 = !表示 && 段落.is_some();
        let 横 = self.数式を横リストへ(列, 様式, 罰金);
        let 横 = match 横 {
            Ok(横) => 横,
            Err(失敗) => {
                self.状態.群を出る()?;
                return Err(失敗);
            }
        };
        self.状態.群を出る()?;
        if 表示 {
            let mut b = hpack(横, 0, 仕様種::追加, &self.字体群)?;
            self.状態.最終不満度を設定(b.不満度);
            let z = i64::from(self.状態.寸法(寸法パラメタ::行幅));
            // \parshape と \hangindent は未対応なので表示の字下げは 0。
            let s = 0_i64;
            let mut a = match &式番号 {
                Some((_, 番号)) => {
                    let 横 = self.数式を横リストへ(番号.clone(), 本文様式, false)?;
                    Some(hpack(横, 0, 仕様種::追加, &self.字体群)?)
                }
                None => None,
            };
            let l = matches!(式番号, Some((true, _)));
            let mut w = i64::from(b.幅);
            let mut e = a.as_ref().map_or(0, |a| i64::from(a.幅));
            // 式番号がないときは原典どおり q=0。
            let q = if a.is_some() {
                e + i64::from(self.数式パラメータ(0, 6))
            } else {
                0
            };
            if w + q > z {
                // tex.web の @<Squeeze the equation as much as possible...@>。
                let mut 縮み = [0_i64; 4];
                for 節 in &b.節群 {
                    if let ノード::グルー(g) = 節 {
                        縮み[g.縮み次数.番号()] += i64::from(g.縮み);
                    }
                }
                if e != 0
                    && ((w - 縮み[0] + q <= z)
                        || 縮み[1] != 0
                        || 縮み[2] != 0
                        || 縮み[3] != 0)
                {
                    let 節群 = std::mem::take(&mut b.節群);
                    b = hpack(節群, z - q, 仕様種::正確, &self.字体群)?;
                    self.状態.最終不満度を設定(b.不満度);
                } else {
                    e = 0;
                    if w > z {
                        let 節群 = std::mem::take(&mut b.節群);
                        b = hpack(節群, z, 仕様種::正確, &self.字体群)?;
                        self.状態.最終不満度を設定(b.不満度);
                    }
                }
                w = i64::from(b.幅);
            }
            // @<Determine the displacement, |d|, of the left edge...@>
            let mut d = tex_half(z - w);
            if e > 0 && d < 2 * e {
                d = tex_half(z - w - e);
                if matches!(b.節群.first(), Some(ノード::グルー(_))) {
                    d = 0;
                }
            }
            // @<Append the glue or equation number preceding the display@>
            let 短い = !((d + s <= i64::from(self.表示前寸法)) || l);
            let g1 = if 短い {
                グルーパラメタ::表示上短
            } else {
                グルーパラメタ::表示上前
            };
            let mut g2 = Some(if 短い {
                グルーパラメタ::表示下短
            } else {
                グルーパラメタ::表示下前
            });
            節群.push(ノード::ペナルティ(
                self.状態.整数(整数パラメタ::表示前罰),
            ));
            if l && e == 0 {
                if let Some(mut a) = a.take() {
                    a.移動量 = 収める(s)?;
                    self.縦に積む(節群, a, 前深さ);
                    節群.push(ノード::ペナルティ(INF_PENALTY));
                }
            } else {
                節群.push(ノード::グルー(self.状態.グルー(g1)));
            }
            // @<Append the display and perhaps also the equation number@>
            if e != 0 && let Some(a) = a.take() {
                let r = ノード::カーン {
                    量: 収める(z - w - e - d)?,
                    明示: true,
                };
                let 群 = if l {
                    d = 0;
                    vec![ノード::箱(a), r, ノード::箱(b)]
                } else {
                    vec![ノード::箱(b), r, ノード::箱(a)]
                };
                b = hpack(群, 0, 仕様種::追加, &self.字体群)?;
                self.状態.最終不満度を設定(b.不満度);
            }
            b.移動量 = 収める(s + d)?;
            self.縦に積む(節群, b, 前深さ);
            // @<Append the glue or equation number following the display@>
            if let Some(mut a) = a.take() && e == 0 && !l {
                節群.push(ノード::ペナルティ(INF_PENALTY));
                a.移動量 = 収める(s + z - i64::from(a.幅))?;
                self.縦に積む(節群, a, 前深さ);
                g2 = None;
            }
            節群.push(ノード::ペナルティ(
                self.状態.整数(整数パラメタ::表示後罰),
            ));
            if let Some(g2) = g2 {
                節群.push(ノード::グルー(self.状態.グルー(g2)));
            }
            if 再開 {
                *段落 = Some(Vec::new());
            }
        } else {
            let 周囲 = self.状態.寸法(寸法パラメタ::数式周囲);
            let 対象 = match 段落 {
                Some(中身) => 中身,
                None => 節群,
            };
            if 周囲 != 0 {
                対象.push(ノード::カーン {
                    量: 周囲,
                    明示: true,
                });
            }
            対象.extend(横);
            if 周囲 != 0 {
                対象.push(ノード::カーン {
                    量: 周囲,
                    明示: true,
                });
            }
        }
        Ok(())
    }

    /// append_to_vlist。行間グルーを挟んで縦リストへ箱を積む。
    fn 縦に積む(&self, 節群: &mut Vec<ノード>, 箱: 箱, 前深さ: &mut Option<i32>) {
        let 行間 = self.状態.グルー(グルーパラメタ::行間);
        let 行スキップ = self.状態.グルー(グルーパラメタ::行スキップ);
        let 行送り制限 = self.状態.寸法(寸法パラメタ::行送り制限);
        if let Some(前) = *前深さ {
            let 不足 = 行間.幅 - 前 - 箱.高さ;
            if 不足 < 行送り制限 {
                節群.push(ノード::グルー(行スキップ));
            } else {
                let mut グルー = 行間;
                グルー.幅 = 不足;
                節群.push(ノード::グルー(グルー));
            }
        }
        *前深さ = Some(箱.深さ);
        節群.push(ノード::箱(箱));
    }

    // ---- mlist_to_hlist ----

    /// 数式の横リスト変換。tex.webのmlist_to_hlistの部分集合。
    fn 数式を横リストへ(
        &mut self,
        列: Vec<数式節>,
        様式: i32,
        罰金を入れる: bool,
    ) -> 結果<Vec<ノード>> {
        let mut 作業列 = 列;
        let mut 一巡 = Vec::new();
        let mut 直前 = 数式原子種::演算子;
        let 初期様式 = 様式;
        let mut 様式 = 様式;
        let mut 最大高 = 0_i32;
        let mut 最大深 = 0_i32;
        let mut i = 0;
        while i < 作業列.len() {
            match 作業列[i].clone() {
                数式節::原子 { 種: 元種, .. } => {
                    let mut 種 = 元種;
                    if 種 == 数式原子種::二項
                        && matches!(
                            直前,
                            数式原子種::二項
                                | 数式原子種::演算子
                                | 数式原子種::関係
                                | 数式原子種::開き
                                | 数式原子種::句読点
                        )
                    {
                        種 = 数式原子種::通常;
                    }
                    if matches!(種, 数式原子種::関係 | 数式原子種::閉じ | 数式原子種::句読点)
                    {
                        直前の二項を通常に(&mut 一巡);
                    }
                    if 種 == 数式原子種::通常 {
                        self.通常原子を調整する(&mut 作業列, i, 様式の大きさ(様式));
                    }
                    let (核, 下, 上, 限界) = match &作業列[i] {
                        数式節::原子 {
                            核, 下, 上, 限界,
                        ..
                        } => (核.clone(), 下.clone(), 上.clone(), *限界),
                        _ => unreachable!(),
                    };
                    let (中身, 罰) = self.原子を組む(種, 核, 下, 上, 限界, 様式)?;
                    最大寸法を更新(
                        &mut 最大高,
                        &mut 最大深,
                        &mut self.状態.最終不満度,
                        &中身,
                        &self.字体群,
                    )?;
                    一巡.push(一巡節::原子 { 種, 罰, 中身 });
                    直前 = 種;
                }
                数式節::分数 {
                    分子,
                    分母,
                    線幅,
                    左区切り,
                    右区切り,
                } => {
                    let 中身 =
                        self.分数を組む(&分子, &分母, 線幅, 左区切り, 右区切り, 様式)?;
                    最大寸法を更新(
                        &mut 最大高,
                        &mut 最大深,
                        &mut self.状態.最終不満度,
                        &中身,
                        &self.字体群,
                    )?;
                    一巡.push(一巡節::原子 {
                        種: 数式原子種::通常,
                        罰: INF_PENALTY,
                        中身,
                    });
                    直前 = 数式原子種::通常;
                }
                数式節::選択 {
                    表示,
                    本文,
                    スクリプト,
                    スクリプトスクリプト,
                } => {
                    // tex.web の choice_node: 現在の様式の mlist を選んで差し込み、
                    // 様式ノードに変える。
                    let 選ばれた = match 様式 / 2 {
                        0 => 表示,
                        1 => 本文,
                        2 => スクリプト,
                        _ => スクリプトスクリプト,
                    };
                    一巡.push(一巡節::様式(様式));
                    作業列.splice(i..=i, 選ばれた);
                    if i < 作業列.len() {
                        continue;
                    }
                }
                数式節::上線 { 核 } => {
                    let 中身 = self.上線を組む(核, 様式)?;
                    最大寸法を更新(
                        &mut 最大高,
                        &mut 最大深,
                        &mut self.状態.最終不満度,
                        &中身,
                        &self.字体群,
                    )?;
                    一巡.push(一巡節::原子 {
                        種: 数式原子種::通常,
                        罰: INF_PENALTY,
                        中身,
                    });
                    直前 = 数式原子種::通常;
                }
                数式節::下線 { 核 } => {
                    let 中身 = self.下線を組む(核, 様式)?;
                    最大寸法を更新(
                        &mut 最大高,
                        &mut 最大深,
                        &mut self.状態.最終不満度,
                        &中身,
                        &self.字体群,
                    )?;
                    一巡.push(一巡節::原子 {
                        種: 数式原子種::通常,
                        罰: INF_PENALTY,
                        中身,
                    });
                    直前 = 数式原子種::通常;
                }
                数式節::境界 { 左, 区切り } => {
                    if !左 {
                        直前の二項を通常に(&mut 一巡);
                    }
                    一巡.push(一巡節::境界 { 左, 区切り });
                    直前 = if 左 {
                        数式原子種::開き
                    } else {
                        数式原子種::閉じ
                    };
                }
                数式節::様式(s) => {
                    様式 = s;
                    一巡.push(一巡節::様式(s));
                }
                数式節::グルー { 仕様, 種類 } => match 種類 {
                    数式グルー種::mu => {
                        let mu = self.数式単位(様式の大きさ(様式));
                        一巡.push(一巡節::ノード(ノード::グルー(
                            self.数式グルー(仕様, mu),
                        )));
                    }
                    数式グルー種::条件 => {
                        if 様式の大きさ(様式) != 0
                            && matches!(
                                作業列.get(i + 1),
                                Some(数式節::グルー { .. }) | Some(数式節::カーン { .. })
                            )
                        {
                            i += 1;
                        }
                    }
                    数式グルー種::通常 => {
                        一巡.push(一巡節::ノード(ノード::グルー(仕様)))
                    }
                },
                数式節::カーン { 量, mu } => {
                    let 量 = if mu {
                        self.mu倍(量, self.数式単位(様式の大きさ(様式)))
                    } else {
                        量
                    };
                    一巡.push(一巡節::ノード(ノード::カーン { 量, 明示: true }));
                }
                数式節::罰金(値) => 一巡.push(一巡節::ノード(ノード::ペナルティ(値))),
                数式節::特別(内容) => {
                    一巡.push(一巡節::ノード(ノード::特別 { 内容 }))
                }
            }
            i += 1;
        }
        直前の二項を通常に(&mut 一巡);
        self.数式の第二巡(一巡, 初期様式, 罰金を入れる, 最大高, 最大深)
    }

    /// 原子間の間隔を原典の8×8表から入れる。
    fn 原子間隔(
        &self,
        出力: &mut Vec<ノード>,
        直前: Option<数式原子種>,
        種: 数式原子種,
        様式: i32,
        mu: i32,
    ) {
        const 表: &[u8] = b"0234000122*4000133**3**344*0400400*000000234000111*1111112341011";
        let Some(前) = 直前 else { return };
        let 桁 = 表[前.番号() * 8 + 種.番号()];
        let パラメタ = match 桁 {
            b'0' | b'*' => None,
            b'1' => (様式 < スクリプト様式).then_some(グルーパラメタ::数式細間隔),
            b'2' => Some(グルーパラメタ::数式細間隔),
            b'3' => (様式 < スクリプト様式).then_some(グルーパラメタ::数式中間隔),
            b'4' => (様式 < スクリプト様式).then_some(グルーパラメタ::数式太間隔),
            _ => None,
        };
        if let Some(パラメタ) = パラメタ {
            let g = self.数式グルー(self.状態.グルー(パラメタ), mu);
            出力.push(ノード::グルー(g));
        }
    }

    /// mlist_to_hlist の第二巡。原子の間に間隔と罰金を挿す。
    fn 数式の第二巡(
        &self,
        一巡: Vec<一巡節>,
        初期様式: i32,
        罰金を入れる: bool,
        最大高: i32,
        最大深: i32,
    ) -> 結果<Vec<ノード>> {
        let mut 出力 = Vec::new();
        let mut 直前: Option<数式原子種> = None;
        let mut 様式 = 初期様式;
        let mut 大きさ = 様式の大きさ(様式);
        let mut mu = self.数式単位(大きさ);
        for (番号, 節) in 一巡.iter().enumerate() {
            match 節 {
                一巡節::様式(s) => {
                    様式 = *s;
                    大きさ = 様式の大きさ(様式);
                    mu = self.数式単位(大きさ);
                }
                一巡節::ノード(ノード) => 出力.push(ノード.clone()),
                一巡節::原子 { 種, 罰, 中身 } => {
                    self.原子間隔(&mut 出力, 直前, *種, 様式, mu);
                    出力.extend(中身.iter().cloned());
                    if 罰金を入れる && *罰 < INF_PENALTY {
                        let 次 = 一巡.get(番号 + 1);
                        let 入れる = !matches!(
                            次,
                            None | Some(一巡節::ノード(ノード::ペナルティ(_)))
                                | Some(一巡節::原子 {
                                    種: 数式原子種::関係,
                                    ..
                                })
                        );
                        if 入れる {
                            出力.push(ノード::ペナルティ(*罰));
                        }
                    }
                    直前 = Some(*種);
                }
                一巡節::境界 { 左, 区切り } => {
                    let 種 = if *左 {
                        数式原子種::開き
                    } else {
                        数式原子種::閉じ
                    };
                    self.原子間隔(&mut 出力, 直前, 種, 様式, mu);
                    出力.push(ノード::箱(self.左右の区切りを組む(
                        *区切り,
                        初期様式,
                        最大高,
                        最大深,
                    )?));
                    直前 = Some(種);
                }
            }
        }
        Ok(出力)
    }

    /// 一つの原子を箱の列にする。tex.webの第1巡の核変換とスクリプト付け。
    fn 原子を組む(
        &mut self,
        種: 数式原子種,
        mut 核: 数式場,
        mut 下: 数式場,
        mut 上: 数式場,
        mut 限界: 数式限界種,
        様式: i32,
    ) -> 結果<(Vec<ノード>, i32)> {
        if let 数式場::アクセント {
            族, 文字, 核: 内
        } = 核.clone()
        {
            if let Some(mut 中身) =
                self.アクセントを組む(族, 文字, (*内).clone(), &mut 下, &mut 上, 様式)?
            {
                // 原典の mlist 第一巡の delta はアクセントの局所変数とは別で、
                // ここでは 0 のまま make_scripts へ渡る。
                self.スクリプトを付ける(&mut 中身, 下, 上, 0, 様式)?;
                return Ok((中身, INF_PENALTY));
            }
            核 = *内;
        }
        let (mut 中身, delta, スクリプトを付けるか) = if 種 == 数式原子種::演算子 {
            let (列, d, 限界後) = self.演算子を組む(&mut 核, &下, &上, &mut 限界, 様式)?;
            (列, d, 限界後 != 数式限界種::上下)
        } else {
            let (列, d) = self.核を組む(&核, 様式, 下.空か())?;
            (列, d, true)
        };
        if スクリプトを付けるか {
            self.スクリプトを付ける(&mut 中身, 下, 上, delta, 様式)?;
        }
        let 罰 = match 種 {
            数式原子種::二項 => self.状態.整数(整数パラメタ::二項罰),
            数式原子種::関係 => self.状態.整数(整数パラメタ::関係罰),
            _ => INF_PENALTY,
        };
        Ok((中身, 罰))
    }

    /// 核の欄を箱の列にする。tex.webの@<Convert n nucleus...@>の核の部分。
    /// `下が空` のときだけ斜体補正をカーンとして核の後に置く。
    fn 核を組む(
        &mut self,
        場: &数式場,
        様式: i32,
        下が空: bool,
    ) -> 結果<(Vec<ノード>, i32)> {
        match 場 {
            数式場::空 => Ok((Vec::new(), 0)),
            数式場::文字 {
                族, 文字, 本文文字
            } => {
                let 大きさ = 様式の大きさ(様式);
                let フォント = self.数式字体(*族, 大きさ)?;
                let Some(詳細) = フォント.文字詳細(char::from(*文字)) else {
                    return Err(エラー::新規(format!(
                        "数式字体に文字U+{:04X}がありません",
                        文字
                    )));
                };
                let 字体番号 = self.状態.数式フォント(*族, 大きさ).unwrap();
                let mut 節群 = vec![ノード::文字 {
                    字体: 字体番号,
                    文字: char::from(*文字),
                }];
                let mut delta = 詳細.斜体;
                if *本文文字 && フォント.語間() != 0 {
                    delta = 0;
                }
                if 下が空 && delta != 0 {
                    節群.push(ノード::カーン {
                        量: delta,
                        明示: false,
                    });
                    delta = 0;
                }
                Ok((節群, delta))
            }
            数式場::箱(箱) => Ok((vec![ノード::箱(箱.clone())], 0)),
            数式場::リスト(列) => {
                let 横 = self.数式を横リストへ(列.clone(), 様式, false)?;
                let 箱 = self.箱を自然に詰める(横)?;
                Ok((vec![ノード::箱(箱)], 0))
            }
            数式場::根号 { 区切り, 核 } => {
                let 大きさ = 様式の大きさ(様式);
                let 既定線 = self.拡張パラメータ(大きさ, 8);
                let x = self.clean_box((**核).clone(), 詰めた様式(様式))?;
                let clr = if 様式 < 本文様式 {
                    既定線 + (self.数式パラメータ(大きさ, 5).abs() / 4)
                } else {
                    既定線 + (既定線.abs() / 4)
                };
                let v = 収める(
                    i64::from(x.高さ) + i64::from(x.深さ) + i64::from(clr) + i64::from(既定線),
                )?;
                let mut y = self.可変区切り(*区切り, 大きさ, v)?;
                let delta =
                    i64::from(y.深さ) - (i64::from(x.高さ) + i64::from(x.深さ) + i64::from(clr));
                let clr = if delta > 0 {
                    収める(i64::from(clr) + i64::from(half(収める(delta)?)))?
                } else {
                    clr
                };
                y.移動量 = 収める(-(i64::from(x.高さ) + i64::from(clr)))?;
                let 棒 = self.上棒(x, clr, y.高さ)?;
                let 箱 = hpack(
                    vec![ノード::箱(y), ノード::箱(棒)],
                    0,
                    仕様種::追加,
                    &self.字体群,
                )?;
                self.状態.最終不満度を設定(箱.不満度);
                Ok((vec![ノード::箱(箱)], 0))
            }
            数式場::中央箱(箱) => {
                let mut v = 箱.clone();
                let delta = i64::from(v.高さ) + i64::from(v.深さ);
                let 軸 = i64::from(self.数式パラメータ(様式の大きさ(様式), 22));
                v.高さ = 収める(軸 + tex_half(delta))?;
                v.深さ = 収める(delta - i64::from(v.高さ))?;
                Ok((vec![ノード::箱(v)], 0))
            }
            数式場::アクセント { .. } => unreachable!("アクセントは原子を組む側で扱います"),
        }
    }

    /// 上付き・下付きを核の箱へ付ける。tex.webのmake_scripts。
    fn スクリプトを付ける(
        &mut self,
        核: &mut Vec<ノード>,
        下: 数式場,
        上: 数式場,
        delta: i32,
        様式: i32,
    ) -> 結果<()> {
        if 下.空か() && 上.空か() {
            return Ok(());
        }
        let 大きさ = 様式の大きさ(様式);
        let (mut shift_up, mut shift_down) = if matches!(核.first(), Some(ノード::文字 { .. }))
        {
            (0, 0)
        } else {
            let z = self.箱を自然に詰める(核.clone())?;
            let t = if 様式 < スクリプト様式 { 1 } else { 2 };
            (
                z.高さ - self.数式パラメータ(t, 18),
                z.深さ + self.数式パラメータ(t, 19),
            )
        };
        let 既定線 = self.拡張パラメータ(大きさ, 8);
        let x高 = self.数式パラメータ(大きさ, 5);
        let 字間 = self.状態.寸法(寸法パラメタ::スクリプト間隔);
        let x;
        if 上.空か() {
            let mut b = self.clean_box(下, 下付様式(様式))?;
            b.幅 += 字間;
            let 最小 = self.数式パラメータ(大きさ, 16);
            if shift_down < 最小 {
                shift_down = 最小;
            }
            let clr = b.高さ - (x高 * 4).abs() / 5;
            if shift_down < clr {
                shift_down = clr;
            }
            b.移動量 = shift_down;
            x = vec![ノード::箱(b)];
        } else {
            let mut b = self.clean_box(上, 上付様式(様式))?;
            b.幅 += 字間;
            let clr = if 様式 % 2 == 1 {
                self.数式パラメータ(大きさ, 15)
            } else if 様式 < 本文様式 {
                self.数式パラメータ(大きさ, 13)
            } else {
                self.数式パラメータ(大きさ, 14)
            };
            if shift_up < clr {
                shift_up = clr;
            }
            let clr = b.深さ + x高.abs() / 4;
            if shift_up < clr {
                shift_up = clr;
            }
            if 下.空か() {
                b.移動量 = -shift_up;
                x = vec![ノード::箱(b)];
            } else {
                let mut y = self.clean_box(下, 下付様式(様式))?;
                y.幅 += 字間;
                let 最小 = self.数式パラメータ(大きさ, 17);
                if shift_down < 最小 {
                    shift_down = 最小;
                }
                let mut clr = 4 * 既定線 - ((shift_up - b.深さ) - (y.高さ - shift_down));
                if clr > 0 {
                    shift_down += clr;
                    clr = (x高 * 4).abs() / 5 - (shift_up - b.深さ);
                    if clr > 0 {
                        shift_up += clr;
                        shift_down -= clr;
                    }
                }
                b.移動量 = delta;
                let 間 = (shift_up - b.深さ) - (y.高さ - shift_down);
                let 群 = vec![
                    ノード::箱(b),
                    ノード::カーン {
                        量: 間, 明示: true
                    },
                    ノード::箱(y),
                ];
                let mut v = self.箱を自然に詰める縦(群)?;
                v.移動量 = shift_down;
                x = vec![ノード::箱(v)];
            }
        }
        核.extend(x);
        Ok(())
    }

    /// 数式場を「きれいな箱」にする。tex.webのclean_box。
    fn clean_box(&mut self, 場: 数式場, 様式: i32) -> 結果<箱> {
        let 列 = match 場 {
            数式場::空 => Vec::new(),
            数式場::文字 { .. }
            | 数式場::アクセント { .. }
            | 数式場::根号 { .. }
            | 数式場::中央箱(_) => vec![数式節::原子 {
                種: 数式原子種::通常,
                核: 場,
                下: 数式場::空,
                上: 数式場::空,
                限界: 数式限界種::通常,
            }],
            数式場::箱(b) => {
                if b.移動量 == 0 {
                    return Ok(b);
                }
                return self.箱を自然に詰める(vec![ノード::箱(b)]);
            }
            数式場::リスト(列) => 列,
        };
        let 横 = self.数式を横リストへ(列, 様式, false)?;
        let mut 箱 = self.箱を自然に詰める(横)?;
        // 単一の文字の後の不要な斜体補正カーンを取り除く。
        if let [ノード::文字 { .. }, ノード::カーン { 明示: false, .. }] = 箱.節群.as_slice()
        {
            箱.節群.pop();
        }
        Ok(箱)
    }

    /// 箱を目標幅に詰め直す。tex.webのrebox。
    fn rebox(&mut self, b: 箱, 幅: i32) -> 結果<箱> {
        if b.幅 == 幅 || b.節群.is_empty() {
            let mut b = b;
            b.幅 = 幅;
            return Ok(b);
        }
        let b = if b.種 == 箱種::縦 {
            self.箱を自然に詰める(vec![ノード::箱(b)])?
        } else {
            b
        };
        let mut 中身 = b.節群.clone();
        if let [ノード::文字 { 字体, 文字 }] = 中身.as_slice() {
            let 自然 = self.字体群[*字体].字形寸法を得る(*文字)?.幅;
            if 自然 != b.幅 {
                中身.push(ノード::カーン {
                    量: b.幅 - 自然,
                    明示: false,
                });
            }
        }
        let mut 列 = vec![ノード::グルー(ssグルー())];
        列.extend(中身);
        列.push(ノード::グルー(ssグルー()));
        let 箱 = hpack(列, i64::from(幅), 仕様種::正確, &self.字体群)?;
        self.状態.最終不満度を設定(箱.不満度);
        Ok(箱)
    }

    /// tex.webのmake_fraction。
    fn 分数を組む(
        &mut self,
        分子: &[数式節],
        分母: &[数式節],
        線幅: Option<i32>,
        左区切り: Option<区切>,
        右区切り: Option<区切>,
        様式: i32,
    ) -> 結果<Vec<ノード>> {
        let 大きさ = 様式の大きさ(様式);
        let 既定線 = self.拡張パラメータ(大きさ, 8);
        let 太さ = 線幅.unwrap_or(既定線);
        let mut x = self.clean_box(数式場::リスト(分子.to_vec()), 分子様式(様式))?;
        let mut z = self.clean_box(数式場::リスト(分母.to_vec()), 分母様式(様式))?;
        if x.幅 < z.幅 {
            x = self.rebox(x, z.幅)?;
        } else {
            z = self.rebox(z, x.幅)?;
        }
        let (mut shift_up, mut shift_down) = if 様式 < 本文様式 {
            (
                self.数式パラメータ(大きさ, 8),
                self.数式パラメータ(大きさ, 11),
            )
        } else {
            let down = self.数式パラメータ(大きさ, 12);
            let up = if 太さ != 0 {
                self.数式パラメータ(大きさ, 9)
            } else {
                self.数式パラメータ(大きさ, 10)
            };
            (up, down)
        };
        let 軸 = self.数式パラメータ(大きさ, 22);
        if 太さ == 0 {
            let clr = if 様式 < 本文様式 {
                7 * 既定線
            } else {
                3 * 既定線
            };
            let delta = half(clr - ((shift_up - x.深さ) - (z.高さ - shift_down)));
            if delta > 0 {
                shift_up += delta;
                shift_down += delta;
            }
        } else {
            let clr = if 様式 < 本文様式 {
                3 * 太さ
            } else {
                太さ
            };
            let delta = half(太さ);
            let delta1 = clr - ((shift_up - x.深さ) - (軸 + delta));
            let delta2 = clr - ((軸 - delta) - (z.高さ - shift_down));
            if delta1 > 0 {
                shift_up += delta1;
            }
            if delta2 > 0 {
                shift_down += delta2;
            }
        }
        let mut 節群 = vec![ノード::箱(x.clone())];
        if 太さ == 0 {
            節群.push(ノード::カーン {
                量: (shift_up - x.深さ) - (z.高さ - shift_down),
                明示: true,
            });
        } else {
            節群.push(ノード::カーン {
                量: (shift_up - x.深さ) - (軸 + half(太さ)),
                明示: true,
            });
            節群.push(ノード::罫(罫 {
                幅: None,
                高さ: Some(太さ),
                深さ: Some(0),
            }));
            節群.push(ノード::カーン {
                量: (軸 - half(太さ)) - (z.高さ - shift_down),
                明示: true,
            });
        }
        節群.push(ノード::箱(z.clone()));
        let v = 箱 {
            種: 箱種::縦,
            節群,
            幅: x.幅,
            高さ: shift_up + x.高さ,
            深さ: z.深さ + shift_down,
            ..箱::default()
        };
        if 左区切り.is_none() && 右区切り.is_none() {
            return Ok(vec![ノード::箱(v)]);
        }
        // tex.web の @<Put the \(f)fraction into a box with its delimiters...@>
        let delta = if 様式 < 本文様式 {
            self.数式パラメータ(大きさ, 19)
        } else {
            self.数式パラメータ(大きさ, 20)
        };
        let mut 列 = Vec::new();
        if let Some(区切り) = 左区切り {
            列.push(ノード::箱(self.可変区切り(区切り, 大きさ, delta)?));
        }
        列.push(ノード::箱(v));
        if let Some(区切り) = 右区切り {
            列.push(ノード::箱(self.可変区切り(区切り, 大きさ, delta)?));
        }
        let 箱 = hpack(列, 0, 仕様種::追加, &self.字体群)?;
        self.状態.最終不満度を設定(箱.不満度);
        Ok(vec![ノード::箱(箱)])
    }

    /// tex.webのmake_over。
    fn 上線を組む(&mut self, 核: 数式場, 様式: i32) -> 結果<Vec<ノード>> {
        let 大きさ = 様式の大きさ(様式);
        let 既定線 = self.拡張パラメータ(大きさ, 8);
        let b = self.clean_box(核, 詰めた様式(様式))?;
        Ok(vec![ノード::箱(self.上棒(b, 3 * 既定線, 既定線)?)])
    }

    /// tex.webのmake_under。
    fn 下線を組む(&mut self, 核: 数式場, 様式: i32) -> 結果<Vec<ノード>> {
        let 大きさ = 様式の大きさ(様式);
        let 既定線 = self.拡張パラメータ(大きさ, 8);
        let x = self.clean_box(核, 様式)?;
        let 節群 = vec![
            ノード::箱(x.clone()),
            ノード::カーン {
                量: 3 * 既定線,
                明示: true,
            },
            ノード::罫(罫 {
                幅: None,
                高さ: Some(既定線),
                深さ: Some(0),
            }),
        ];
        let mut y = self.箱を自然に詰める縦(節群)?;
        let delta = y.高さ + y.深さ + 既定線;
        y.高さ = x.高さ;
        y.深さ = delta - y.高さ;
        Ok(vec![ノード::箱(y)])
    }

    /// tex.webのoverbar。
    fn 上棒(&mut self, b: 箱, k: i32, t: i32) -> 結果<箱> {
        let 節群 = vec![
            ノード::カーン {
                量: t, 明示: true
            },
            ノード::罫(罫 {
                幅: None,
                高さ: Some(t),
                深さ: Some(0),
            }),
            ノード::カーン {
                量: k, 明示: true
            },
            ノード::箱(b),
        ];
        self.箱を自然に詰める縦(節群)
    }

    /// tex.webのmake_math_accent。
    fn アクセントを組む(
        &mut self,
        族: u8,
        文字: u8,
        内: 数式場,
        下: &mut 数式場,
        上: &mut 数式場,
        様式: i32,
    ) -> 結果<Option<Vec<ノード>>> {
        let 大きさ = 様式の大きさ(様式);
        let Some(字体) = self.状態.数式フォント(族, 大きさ) else {
            return Ok(None);
        };
        let Some(mut 詳細) = self.字体群[字体].文字詳細(char::from(文字)) else {
            return Ok(None);
        };
        let x高 = self.字体群[字体].パラメータ(5);
        let スキュー = match &内 {
            数式場::文字 { 族, 文字, .. } => self.スキュー量(*族, *文字, 大きさ),
            _ => 0,
        };
        let mut x = self.clean_box(内.clone(), 詰めた様式(様式))?;
        let w = x.幅;
        let mut h = x.高さ;
        let mut c = 文字;
        while 詳細.タグ == 2 {
            let 次 = 詳細.残り;
            let Some(次詳細) = self.字体群[字体].文字詳細(char::from(次)) else {
                break;
            };
            if 次詳細.幅 > w {
                break;
            }
            c = 次;
            詳細 = 次詳細;
        }
        let mut delta = if h < x高 { h } else { x高 };
        if (!下.空か() || !上.空か()) && matches!(内, 数式場::文字 { .. }) {
            let 原子 = 数式節::原子 {
                種: 数式原子種::通常,
                核: 内.clone(),
                下: 下.clone(),
                上: 上.clone(),
                限界: 数式限界種::通常,
            };
            let 新 = self.clean_box(数式場::リスト(vec![原子]), 様式)?;
            *下 = 数式場::空;
            *上 = 数式場::空;
            delta = 足す(delta, 新.高さ - h)?;
            h = 新.高さ;
            x = 新;
        }
        let mut y = self.文字箱(字体, c)?;
        y.移動量 = 足す(スキュー, half(w - y.幅))?;
        y.幅 = 0;
        let 新幅 = x.幅;
        let 群 = vec![
            ノード::箱(y),
            ノード::カーン {
                量: -delta,
                明示: true,
            },
            ノード::箱(x),
        ];
        let mut y = self.箱を自然に詰める縦(群)?;
        y.幅 = 新幅;
        if y.高さ < h {
            y.節群.insert(
                0,
                ノード::カーン {
                    量: h - y.高さ,
                    明示: true,
                },
            );
            y.高さ = h;
        }
        Ok(Some(vec![ノード::箱(y)]))
    }

    /// アクセント位置の補正量。make_math_accent の @<Compute the amount of skew@>。
    fn スキュー量(&self, 族: u8, 文字: u8, 大きさ: usize) -> i32 {
        let Some(字体) = self.状態.数式フォント(族, 大きさ) else {
            return 0;
        };
        self.字体群[字体].スキュー(char::from(文字)).unwrap_or(0)
    }

    /// tex.webのmake_left_right。
    fn 左右の区切りを組む(
        &self,
        区切り: 区切,
        様式: i32,
        最大高: i32,
        最大深: i32,
    ) -> 結果<箱> {
        let 大きさ = 様式の大きさ(様式);
        let 軸 = i64::from(self.数式パラメータ(大きさ, 22));
        let delta2 = i64::from(最大深) + 軸;
        let mut delta1 = i64::from(最大高) + i64::from(最大深) - delta2;
        if delta2 > delta1 {
            delta1 = delta2;
        }
        let mut delta = (delta1 / 500) * i64::from(self.状態.整数(整数パラメタ::区切り因子));
        let 下限 = delta1 + delta1 - i64::from(self.状態.寸法(寸法パラメタ::区切り不足));
        if delta < 下限 {
            delta = 下限;
        }
        self.可変区切り(区切り, 大きさ, 収める(delta)?)
    }

    /// tex.webのvar_delimiter。指定の大きさ以上で最小の区切りを箱にする。
    fn 可変区切り(&self, 区切り: 区切, 大きさ: usize, v: i32) -> 結果<箱> {
        let mut 最良字体: Option<usize> = None;
        let mut 最良文字 = 0_u8;
        let mut 最良寸法 = 0_i32;
        let mut 拡張 = false;
        let mut 大を試す = false;
        let (mut 族, mut 候補) = (区切り.小族, 区切り.小文字);
        '探す: loop {
            if 族 != 0 || 候補 != 0 {
                let mut z = i32::from(族) + 大きさ as i32 * 16 + 16;
                loop {
                    z -= 16;
                    if let Some(g) = self.状態.数式フォント((z % 16) as u8, (z / 16) as usize)
                    {
                        let フォント = &self.字体群[g];
                        let mut y = 候補;
                        while let Some(詳細) = フォント.文字詳細(char::from(y)) {
                            if 詳細.タグ == 3 {
                                最良字体 = Some(g);
                                最良文字 = y;
                                拡張 = true;
                                break '探す;
                            }
                            let u = 収める(i64::from(詳細.高さ) + i64::from(詳細.深さ))?;
                            if u > 最良寸法 {
                                最良字体 = Some(g);
                                最良文字 = y;
                                最良寸法 = u;
                                拡張 = false;
                                if u >= v {
                                    break '探す;
                                }
                            }
                            if 詳細.タグ == 2 {
                                y = 詳細.残り;
                            } else {
                                break;
                            }
                        }
                    }
                    if z < 16 {
                        break;
                    }
                }
            }
            if 大を試す {
                break;
            }
            大を試す = true;
            族 = 区切り.大族;
            候補 = 区切り.大文字;
        }
        let mut 箱 = match 最良字体 {
            Some(字体) if 拡張 => self.拡張区切りを組む(字体, 最良文字, v)?,
            Some(字体) => self.文字箱(字体, 最良文字)?,
            None => 箱::default(),
        };
        箱.移動量 = half(箱.高さ - 箱.深さ) - self.数式パラメータ(大きさ, 22);
        Ok(箱)
    }

    /// char_box。文字一つだけの箱。幅には斜体補正を含める。
    fn 文字箱(&self, 字体: usize, 文字: u8) -> 結果<箱> {
        let 詳細 = self.字体群[字体]
            .文字詳細(char::from(文字))
            .ok_or_else(|| エラー::新規(format!("字体に文字U+{文字:04X}がありません")))?;
        Ok(箱 {
            種: 箱種::横,
            節群: vec![ノード::文字 {
                字体,
                文字: char::from(文字),
            }],
            幅: 足す(詳細.幅, 詳細.斜体)?,
            高さ: 詳細.高さ,
            深さ: 詳細.深さ,
            ..箱::default()
        })
    }

    /// var_delimiter の @<Construct an extensible character...@>。
    fn 拡張区切りを組む(&self, 字体: usize, 文字: u8, v: i32) -> 結果<箱> {
        let フォント = &self.字体群[字体];
        let 詳細 = フォント
            .文字詳細(char::from(文字))
            .ok_or_else(|| エラー::新規(format!("字体に文字U+{文字:04X}がありません")))?;
        let r = フォント
            .拡張片(詳細.残り)
            .ok_or_else(|| エラー::新規("拡張文字の部品表がありません"))?;
        // r は TFM の語の並びで、ext_bot, ext_rep, ext_mid, ext_top の順。
        let (下, 繰返, 中, 上) = (r[0], r[1], r[2], r[3]);
        let 高さ深さ = |c: u8| -> 結果<i64> {
            let 詳細 = フォント.文字詳細(char::from(c)).ok_or_else(|| {
                エラー::新規(format!("拡張の部品U+{c:04X}が字体にありません"))
            })?;
            Ok(i64::from(詳細.高さ) + i64::from(詳細.深さ))
        };
        let 繰返詳細 = フォント.文字詳細(char::from(繰返)).ok_or_else(|| {
            エラー::新規(format!("拡張の繰返し部品U+{繰返:04X}が字体にありません"))
        })?;
        let 幅 = i64::from(繰返詳細.幅) + i64::from(繰返詳細.斜体);
        let u = 高さ深さ(繰返)?;
        let mut w = 0_i64;
        if 下 != 0 {
            w += 高さ深さ(下)?;
        }
        if 中 != 0 {
            w += 高さ深さ(中)?;
        }
        if 上 != 0 {
            w += 高さ深さ(上)?;
        }
        let mut n = 0_i32;
        if u > 0 {
            while w < i64::from(v) {
                w += u;
                n += 1;
                if 中 != 0 {
                    w += u;
                }
            }
        }
        let mut 下から = Vec::new();
        if 下 != 0 {
            下から.push(下);
        }
        for _ in 0..n {
            下から.push(繰返);
        }
        if 中 != 0 {
            下から.push(中);
            for _ in 0..n {
                下から.push(繰返);
            }
        }
        if 上 != 0 {
            下から.push(上);
        }
        let mut 高さ = 0;
        let mut 積んだ = Vec::new();
        for c in 下から {
            let b = self.文字箱(字体, c)?;
            高さ = b.高さ;
            積んだ.push(b);
        }
        積んだ.reverse();
        let 幅 = 収める(幅)?;
        Ok(箱 {
            種: 箱種::縦,
            節群: 積んだ.into_iter().map(ノード::箱).collect(),
            幅,
            高さ,
            深さ: 収める(w - i64::from(高さ))?,
            ..箱::default()
        })
    }

    /// tex.webのmake_op。
    fn 演算子を組む(
        &mut self,
        核: &mut 数式場,
        下: &数式場,
        上: &数式場,
        限界: &mut 数式限界種,
        様式: i32,
    ) -> 結果<(Vec<ノード>, i32, 数式限界種)> {
        let 大きさ = 様式の大きさ(様式);
        if *限界 == 数式限界種::通常 && 様式 < 本文様式 {
            *限界 = 数式限界種::上下;
        }
        let mut delta = 0;
        if let 数式場::文字 { 族, 文字, .. } = 核 {
            let フォント = self.数式字体(*族, 大きさ)?;
            if 様式 < 本文様式
                && let Some(詳細) = フォント.文字詳細(char::from(*文字))
                && 詳細.タグ == 2
                && フォント.存在する(char::from(詳細.残り))
            {
                *文字 = 詳細.残り;
            }
            let 詳細 = フォント
                .文字詳細(char::from(*文字))
                .ok_or_else(|| エラー::新規("演算子の文字が数式字体にありません"))?;
            delta = 詳細.斜体;
            let mut x = self.clean_box(核.clone(), 様式)?;
            if !下.空か() && *限界 != 数式限界種::上下 {
                x.幅 -= delta;
            }
            x.移動量 = half(x.高さ - x.深さ) - self.数式パラメータ(大きさ, 22);
            *核 = 数式場::箱(x);
        }
        if *限界 != 数式限界種::上下 {
            let (列, _) = self.核を組む(核, 様式, false)?;
            return Ok((列, delta, *限界));
        }
        let mut x = self.clean_box(上.clone(), 上付様式(様式))?;
        let mut y = self.clean_box(核.clone(), 様式)?;
        let mut z = self.clean_box(下.clone(), 下付様式(様式))?;
        let 幅 = y.幅.max(x.幅).max(z.幅);
        x = self.rebox(x, 幅)?;
        y = self.rebox(y, 幅)?;
        z = self.rebox(z, 幅)?;
        x.移動量 = half(delta);
        z.移動量 = -x.移動量;
        let mut v = 箱 {
            種: 箱種::縦,
            幅,
            高さ: y.高さ,
            深さ: y.深さ,
            ..箱::default()
        };
        let mut 節群 = Vec::new();
        let mut shift_up = 0;
        if !上.空か() {
            shift_up = self.拡張パラメータ(大きさ, 11) - x.深さ;
            let 最小 = self.拡張パラメータ(大きさ, 9);
            if shift_up < 最小 {
                shift_up = 最小;
            }
            節群.push(ノード::カーン {
                量: self.拡張パラメータ(大きさ, 13),
                明示: true,
            });
            節群.push(ノード::箱(x.clone()));
            節群.push(ノード::カーン {
                量: shift_up,
                明示: true,
            });
        }
        節群.push(ノード::箱(y));
        let mut shift_down = 0;
        if !下.空か() {
            shift_down = self.拡張パラメータ(大きさ, 12) - z.高さ;
            let 最小 = self.拡張パラメータ(大きさ, 10);
            if shift_down < 最小 {
                shift_down = 最小;
            }
            節群.push(ノード::カーン {
                量: shift_down,
                明示: true,
            });
            節群.push(ノード::箱(z.clone()));
            節群.push(ノード::カーン {
                量: self.拡張パラメータ(大きさ, 13),
                明示: true,
            });
        }
        if !上.空か() {
            v.高さ += self.拡張パラメータ(大きさ, 13) + x.高さ + x.深さ + shift_up;
        }
        if !下.空か() {
            v.深さ += self.拡張パラメータ(大きさ, 13) + z.高さ + z.深さ + shift_down;
        }
        v.節群 = 節群;
        Ok((vec![ノード::箱(v)], delta, *限界))
    }

    /// 隣接する通常原子の合字・カーン。tex.webのmake_ordの部分集合。
    fn 通常原子を調整する(
        &mut self, 列: &mut Vec<数式節>, i: usize, 大きさ: usize
    ) {
        let (族, mut 文字) = match 列.get(i) {
            Some(数式節::原子 {
                核: 数式場::文字 { 族, 文字, .. },
                下: 数式場::空,
                上: 数式場::空,
                ..
            }) => (*族, *文字),
            _ => return,
        };
        let (次族, mut 次文字) = match 列.get(i + 1) {
            Some(数式節::原子 {
                種,
                核: 数式場::文字 { 族, 文字, .. },
                ..
            }) if 種.番号() <= 数式原子種::句読点.番号() => (*族, *文字),
            _ => return,
        };
        if 族 != 次族 {
            return;
        }
        let Some(字体) = self.状態.数式フォント(族, 大きさ) else {
            return;
        };
        if let 数式節::原子 {
            核: 数式場::文字 { 本文文字, .. },
            ..
        } = &mut 列[i]
        {
            *本文文字 = true;
        }
        let フォント = &self.字体群[字体];
        for _ in 0..100 {
            let 命令 = フォント.命令を得る(Some(文字), Some(次文字));
            match 命令 {
                Ok(Some(TFM命令::カーン(量))) => {
                    列.insert(i + 1, 数式節::カーン { 量, mu: false });
                    return;
                }
                Ok(Some(TFM命令::合字 {
                    operation,
                    replacement,
                })) => match operation {
                    1 | 5 => {
                        文字 = replacement;
                        文字を置く(列, i, replacement);
                    }
                    2 | 6 => {
                        次文字 = replacement;
                        文字を置く(列, i + 1, replacement);
                    }
                    3 | 7 | 11 => {
                        列.insert(
                            i + 1,
                            数式節::原子 {
                                種: 数式原子種::通常,
                                核: 数式場::文字 {
                                    族,
                                    文字: replacement,
                                    本文文字: operation == 11,
                                },
                                下: 数式場::空,
                                上: 数式場::空,
                                限界: 数式限界種::通常,
                            },
                        );
                        return;
                    }
                    _ => {
                        let p = 列.remove(i + 1);
                        let (p下, p上) = match p {
                            数式節::原子 { 下, 上, .. } => (下, 上),
                            _ => (数式場::空, 数式場::空),
                        };
                        if let 数式節::原子 {
                            核:
                                数式場::文字 {
                                    文字: q文字, ..
                                },
                            下,
                            上,
                            ..
                        } = &mut 列[i]
                        {
                            *q文字 = replacement;
                            *下 = p下;
                            *上 = p上;
                        }
                        文字 = replacement;
                        match 列.get(i + 1) {
                            Some(数式節::原子 {
                                核: 数式場::文字 { 文字, .. },
                                ..
                            }) => 次文字 = *文字,
                            _ => return,
                        }
                    }
                },
                _ => return,
            }
            if 列
                .get(i + 1)
                .is_none_or(|節| !matches!(節, 数式節::原子 { .. }))
            {
                return;
            }
        }
    }

    /// 自然幅の横箱。
    fn 箱を自然に詰める(&mut self, 節群: Vec<ノード>) -> 結果<箱> {
        let 箱 = hpack(節群, 0, 仕様種::追加, &self.字体群)?;
        self.状態.最終不満度を設定(箱.不満度);
        Ok(箱)
    }

    /// 自然高さの縦箱。
    fn 箱を自然に詰める縦(&mut self, 節群: Vec<ノード>) -> 結果<箱> {
        let 箱 = vpackage(節群, 0, 仕様種::追加, i64::from(MAX_DIMEN))?;
        self.状態.最終不満度を設定(箱.不満度);
        Ok(箱)
    }

    fn 文字列を読む(
        &mut self,
        節群: &mut Vec<ノード>,
        字体: usize,
        最初: 元文字,
        左境界: bool,
    ) -> 結果<()> {
        let mut 列 = vec![最初];
        let mut 右境界 = true;
        while let Some(片) = self.読み()? {
            if let 意味::文字(文字, 文字分類::英字 | 文字分類::その他) = 片.意味
            {
                列.push(元文字 {
                    文字,
                    位置: 片.入力.位置(),
                    展開元: 片.入力.展開元,
                });
            } else {
                右境界 = !matches!(片.意味, 意味::原始(原始命令::境界抑制));
                self.戻す(vec![片])?;
                break;
            }
        }
        for 要素 in 合字::合字を組む(&self.字体群[字体], &列, 左境界, 右境界)?
        {
            let 節 = match 要素 {
                組版要素::字形(字形) if 字形.合字か => {
                    ノード::合字 { 字体, 字形 }
                }
                組版要素::字形(字形) => ノード::文字 {
                    字体,
                    文字: char::from(字形.文字),
                },
                組版要素::カーン(量) => ノード::カーン { 量, 明示: false },
            };
            節群.push(節);
        }
        Ok(())
    }
}
