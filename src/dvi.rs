//! tex.web: Device-independent file format / hlist_out / vlist_out / ship_out.
//! Standard DVI id=2. Movements use the shortest form and reuse w/x/y/z as in
//! the original movement procedure; push/pop pairs are elided when possible.
use crate::{
    エラー,
    処理::{MAX_DIMEN, グルー仕様, グルー符号, ノード, 文書, 次数, 箱, 箱種},
    字幅::フォント,
    結果,
};

const NUM: i32 = 25_400_000;
const DEN: i32 = 473_628_672;
/// tex.webのdvi_buf_size。movementが過去の命令を書き換えられる範囲を決める。
const バッファ長: usize = 800;
const 半分: usize = バッファ長 / 2;

// tex.webのmovementが使うinfo。y_here/z_hereは横ではw_here/x_hereに対応する。
const Y_HERE: u8 = 1;
const Z_HERE: u8 = 2;
const YZ_OK: u8 = 3;
const Y_OK: u8 = 4;
const Z_OK: u8 = 5;
const D_FIXED: u8 = 6;
const NONE_SEEN: u8 = 0;
const Y_SEEN: u8 = 6;
const Z_SEEN: u8 = 12;

/// tex.webのhlist_out/vlist_outのグルー設定。cur_glueとcur_gを保つ。
struct グルー設定 {
    符号: グルー符号,
    次数: 次数,
    比: f64,
    累積: f64,
    丸め: i32,
}

impl グルー設定 {
    fn 新規(箱: &箱) -> Self {
        Self {
            符号: 箱.グルー符号,
            次数: 箱.グルー次数,
            比: 箱.グルー比,
            累積: 0.0,
            丸め: 0,
        }
    }
    /// このグルーの実効幅。原典の@<Move right or output leaders@>と同じく、
    /// 丸めは累積値に対して行い、誤差を各グルーへ配分する。
    fn 調整(&mut self, g: &グルー仕様) -> i32 {
        let 幅 = i64::from(g.幅) - i64::from(self.丸め);
        let 調整 = match self.符号 {
            グルー符号::伸び if g.伸び次数 == self.次数 => {
                self.累積 += f64::from(g.伸び);
                Some(self.累積)
            }
            グルー符号::縮み if g.縮み次数 == self.次数 => {
                self.累積 -= f64::from(g.縮み);
                Some(self.累積)
            }
            _ => None,
        };
        if let Some(累積) = 調整 {
            let 値 = (self.比 * 累積).clamp(-1_000_000_000.0, 1_000_000_000.0);
            self.丸め = 値.round() as i32;
        }
        i32::try_from(幅 + i64::from(self.丸め)).unwrap_or(if 幅 < 0 {
            i32::MIN
        } else {
            i32::MAX
        })
    }
}

/// tex.webのmovement node。過去に出した移動命令を後から書き換えるために積む。
#[derive(Clone, Copy)]
struct 移動節 {
    幅: i32,
    位置: usize,
    情報: u8,
}

enum 発見 {
    書き換え(usize, u8),
    再利用(usize),
}

struct DVI書出し器 {
    bytes: Vec<u8>,
    used: Vec<usize>,
    selected: Option<usize>,
    max_push: u16,
    /// DVIの読み手が思っている位置（tex.webのdvi_h/dvi_v）。
    dvi_h: i32,
    dvi_v: i32,
    /// TeXが思っている位置（tex.webのcur_h/cur_v）。
    cur_h: i32,
    cur_v: i32,
    /// tex.webのdown_ptr/right_ptr。
    下スタック: Vec<移動節>,
    右スタック: Vec<移動節>,
    /// dvi_swapの状態。バイトを書くたびに進め、書込み済みの範囲を決め��。
    バッファ位置: usize,
    バッファ限界: usize,
    dvi_gone: usize,
}

impl DVI書出し器 {
    fn バイト(&mut self, b: u8) {
        self.bytes.push(b);
        self.バッファ位置 += 1;
        if self.バッファ位置 == self.バッファ限界 {
            if self.バッファ限界 == バッファ長 {
                self.バッファ限界 = 半分;
                self.バッファ位置 = 0;
            } else {
                self.バッファ限界 = バッファ長;
            }
            self.dvi_gone += 半分;
        }
    }

    /// tex.webのdvi_four。負数は二の補数の4バイト。
    fn 整数(&mut self, n: i32) {
        for b in n.to_be_bytes() {
            self.バイト(b);
        }
    }

    fn 出力位置(&self) -> 結果<i32> {
        i32::try_from(self.bytes.len())
            .map_err(|_| エラー::新規("DVI file exceeds signed 32-bit offsets"))
    }

    fn 横へ(&mut self, 量: i32) -> 結果<()> {
        self.cur_h = self
            .cur_h
            .checked_add(量)
            .ok_or_else(|| エラー::新規("DVIの横位置が32ビットを超えました"))?;
        Ok(())
    }

    fn 縦へ(&mut self, 量: i32) -> 結果<()> {
        self.cur_v = self
            .cur_v
            .checked_add(量)
            .ok_or_else(|| エラー::新規("DVIの縦位置が32ビットを超えました"))?;
        Ok(())
    }

    /// tex.webのsynch_h。
    fn 横を合わせる(&mut self) -> 結果<()> {
        if self.cur_h != self.dvi_h {
            let 量 = self
                .cur_h
                .checked_sub(self.dvi_h)
                .ok_or_else(|| エラー::新規("DVIの横位置が32ビットを超えました"))?;
            self.移動(量, 143);
            self.dvi_h = self.cur_h;
        }
        Ok(())
    }

    /// tex.webのsynch_v。
    fn 縦を合わせる(&mut self) -> 結果<()> {
        if self.cur_v != self.dvi_v {
            let 量 = self
                .cur_v
                .checked_sub(self.dvi_v)
                .ok_or_else(|| エラー::新規("DVIの縦位置が32ビットを超えました"))?;
            self.移動(量, 157);
            self.dvi_v = self.cur_v;
        }
        Ok(())
    }

    /// tex.webのmovement。同じ量の過去のdown/right命令をy/z（横はw/x）へ書き換える。
    fn 移動(&mut self, w: i32, o: u8) {
        let 下 = o == 157;
        let 位置 = self.bytes.len();
        let 新節 = 移動節 {
            幅: w,
            位置,
            情報: 0,
        };
        let q = if 下 {
            self.下スタック.push(新節);
            self.下スタック.len() - 1
        } else {
            self.右スタック.push(新節);
            self.右スタック.len() - 1
        };
        let mut mstate = NONE_SEEN;
        let mut p = q;
        let mut 結果 = None;
        while p > 0 {
            p -= 1;
            let 節 = if 下 {
                self.下スタック[p]
            } else {
                self.右スタック[p]
            };
            if 節.幅 != w {
                if mstate == NONE_SEEN && 節.情報 == Y_HERE {
                    mstate = Y_SEEN;
                } else if mstate == NONE_SEEN && 節.情報 == Z_HERE {
                    mstate = Z_SEEN;
                } else if (mstate == Y_SEEN && 節.情報 == Z_HERE)
                    || (mstate == Z_SEEN && 節.情報 == Y_HERE)
                {
                    break;
                }
                continue;
            }
            let 情報 = 節.情報;
            let 変更先 = if (mstate == NONE_SEEN || mstate == Z_SEEN)
                && (情報 == YZ_OK || 情報 == Y_OK)
            {
                Some(Y_HERE)
            } else if (mstate == NONE_SEEN && 情報 == Z_OK)
                || (mstate == Y_SEEN && (情報 == YZ_OK || 情報 == Z_OK))
            {
                Some(Z_HERE)
            } else if (mstate == NONE_SEEN && (情報 == Y_HERE || 情報 == Z_HERE))
                || (mstate == Y_SEEN && 情報 == Z_HERE)
                || (mstate == Z_SEEN && 情報 == Y_HERE)
            {
                Some(情報)
            } else {
                None
            };
            match 変更先 {
                Some(新情報) if 新情報 != 情報 => {
                    if 節.位置 >= self.dvi_gone {
                        結果 = Some(発見::書き換え(p, 新情報));
                    }
                    break;
                }
                Some(_) => {
                    結果 = Some(発見::再利用(p));
                    break;
                }
                None => {}
            }
        }
        match 結果 {
            Some(発見::書き換え(p, 情報)) => {
                let デルタ = if 情報 == Y_HERE { 5 } else { 10 };
                let 位置 = if 下 {
                    self.下スタック[p].位置
                } else {
                    self.右スタック[p].位置
                };
                self.bytes[位置] += デルタ;
                if 下 {
                    self.下スタック[p].情報 = 情報;
                } else {
                    self.右スタック[p].情報 = 情報;
                }
                self.再利用移動(o, p, 情報, 下);
            }
            Some(発見::再利用(p)) => {
                let 情報 = if 下 {
                    self.下スタック[p].情報
                } else {
                    self.右スタック[p].情報
                };
                self.再利用移動(o, p, 情報, 下);
            }
            None => {
                if 下 {
                    self.下スタック[q].情報 = YZ_OK;
                } else {
                    self.右スタック[q].情報 = YZ_OK;
                }
                self.通常移動(w, o);
            }
        }
    }

    /// tex.webの@<Generate a |y0| or |z0| command...@>。
    fn 再利用移動(&mut self, o: u8, p: usize, 情報: u8, 下: bool) {
        let q = if 下 {
            self.下スタック.len() - 1
        } else {
            self.右スタック.len() - 1
        };
        if 情報 == Y_HERE {
            if 下 {
                self.下スタック[q].情報 = Y_HERE;
                for i in (p + 1..q).rev() {
                    match self.下スタック[i].情報 {
                        YZ_OK => self.下スタック[i].情報 = Z_OK,
                        Y_OK => self.下スタック[i].情報 = D_FIXED,
                        _ => {}
                    }
                }
            } else {
                self.右スタック[q].情報 = Y_HERE;
                for i in (p + 1..q).rev() {
                    match self.右スタック[i].情報 {
                        YZ_OK => self.右スタック[i].情報 = Z_OK,
                        Y_OK => self.右スタック[i].情報 = D_FIXED,
                        _ => {}
                    }
                }
            }
            self.バイト(o + 4); // y0 or w0
        } else {
            if 下 {
                self.下スタック[q].情報 = Z_HERE;
                for i in (p + 1..q).rev() {
                    match self.下スタック[i].情報 {
                        YZ_OK => self.下スタック[i].情報 = Y_OK,
                        Z_OK => self.下スタック[i].情報 = D_FIXED,
                        _ => {}
                    }
                }
            } else {
                self.右スタック[q].情報 = Z_HERE;
                for i in (p + 1..q).rev() {
                    match self.右スタック[i].情報 {
                        YZ_OK => self.右スタック[i].情報 = Y_OK,
                        Z_OK => self.右スタック[i].情報 = D_FIXED,
                        _ => {}
                    }
                }
            }
            self.バイト(o + 9); // z0 or x0
        }
    }

    /// tex.webの@<Generate a |down| or |right| command for |w|...@>。
    fn 通常移動(&mut self, mut w: i32, o: u8) {
        if w.unsigned_abs() >= 8_388_608 {
            self.バイト(o + 3);
            self.整数(w);
            return;
        }
        if w.unsigned_abs() >= 32_768 {
            self.バイト(o + 2);
            if w < 0 {
                w += 16_777_216;
            }
            self.バイト((w / 65_536) as u8);
            w %= 65_536;
            self.バイト((w / 256) as u8);
            self.バイト((w % 256) as u8);
            return;
        }
        if w.unsigned_abs() >= 128 {
            self.バイト(o + 1);
            if w < 0 {
                w += 65_536;
            }
            self.バイト((w / 256) as u8);
            self.バイト((w % 256) as u8);
            return;
        }
        self.バイト(o);
        if w < 0 {
            w += 256;
        }
        self.バイト(w as u8);
    }

    /// tex.webのdvi_pop。直前のpushが何も出していなければ取り消す。
    fn dvi_pop(&mut self, l: usize) {
        if l == self.bytes.len() && self.バッファ位置 > 0 {
            self.bytes.pop();
            self.バッファ位置 -= 1;
        } else {
            self.バイト(142);
        }
    }

    /// tex.webのprune_movements。この箱より内側の移動節を捨てる。
    fn 移動節を刈る(&mut self, l: usize) {
        while self.下スタック.last().is_some_and(|節| 節.位置 >= l) {
            self.下スタック.pop();
        }
        while self.右スタック.last().is_some_and(|節| 節.位置 >= l) {
            self.右スタック.pop();
        }
    }

    /// tex.webのdvi_font_def。TeX82は最大256字体なのでfnt_def1を使う。
    fn 字体定義を書く(&mut self, id: usize, f: &フォント) -> 結果<()> {
        let id = u8::try_from(id).map_err(|_| エラー::新規("too many DVI fonts"))?;
        let len = u8::try_from(f.名前.len())
            .map_err(|_| エラー::新規("DVI font name exceeds 255 bytes"))?;
        self.バイト(243); // fnt_def1
        self.バイト(id);
        for b in f.検査値.to_be_bytes() {
            self.バイト(b);
        }
        self.整数(f.寸法);
        self.整数(f.設計寸法);
        self.バイト(0); // 領域名なし
        self.バイト(len);
        for b in f.名前.bytes() {
            self.バイト(b);
        }
        Ok(())
    }

    /// 文字を出し、字幅を返す。DVIの読み手はset_charで字幅だけ進む。
    fn 文字を書く(
        &mut self, 字体: usize, 文字: char, 字体群: &[フォント]
    ) -> 結果<i32> {
        if !self.used.contains(&字体) {
            self.字体定義を書く(字体, &字体群[字体])?;
            self.used.push(字体);
        }
        if self.selected != Some(字体) {
            if 字体 <= 63 {
                self.バイト(171 + 字体 as u8); // fnt_num_0
            } else {
                let k = u8::try_from(字体).map_err(|_| エラー::新規("too many DVI fonts"))?;
                self.バイト(235); // fnt1
                self.バイト(k);
            }
            self.selected = Some(字体);
        }
        let c = u8::try_from(文字 as u32)
            .map_err(|_| エラー::新規("DVI prototype character exceeds 255"))?;
        if c >= 128 {
            self.バイト(128); // set1
        }
        self.バイト(c);
        Ok(字体群[字体].字形寸法を得る(文字)?.幅)
    }

    /// tex.webのspecial_out。位置を同期してから xxx 命令で内容を出す。
    /// 長さが256未満なら xxx1、それ以上は xxx4 を使う。
    fn 特別を書く(&mut self, 内容: &[u8]) -> 結果<()> {
        self.横を合わせる()?;
        self.縦を合わせる()?;
        if 内容.len() < 256 {
            self.バイト(239); // xxx1
            self.バイト(内容.len() as u8);
        } else {
            let 長さ = i32::try_from(内容.len())
                .map_err(|_| エラー::新規("special の内容が長すぎます"))?;
            self.バイト(242); // xxx4
            self.整数(長さ);
        }
        for &b in 内容 {
            self.バイト(b);
        }
        Ok(())
    }

    /// tex.webのhlist_out。
    fn 横リストを書く(
        &mut self, b: &箱, 字体群: &[フォント], 深さ: u16
    ) -> 結果<()> {
        let base_line = self.cur_v;
        let mut 設定 = グルー設定::新規(b);
        self.max_push = self.max_push.max(深さ);
        if 深さ > 0 {
            self.バイト(141); // push
        }
        let save_loc = self.bytes.len();
        for 節 in &b.節群 {
            match 節 {
                ノード::文字 { 字体, 文字 } => {
                    self.横を合わせる()?;
                    self.縦を合わせる()?;
                    let 幅 = self.文字を書く(*字体, *文字, 字体群)?;
                    self.横へ(幅)?;
                    self.dvi_h = self.cur_h;
                }
                ノード::合字 { 字体, 字形 } => {
                    self.横を合わせる()?;
                    self.縦を合わせる()?;
                    let 幅 = self.文字を書く(*字体, char::from(字形.文字), 字体群)?;
                    self.横へ(幅)?;
                    self.dvi_h = self.cur_h;
                }
                ノード::グルー(g) => {
                    let 幅 = 設定.調整(g);
                    self.横へ(幅)?;
                }
                ノード::カーン { 量, .. } => self.横へ(*量)?,
                ノード::ペナルティ(_) => {}
                ノード::特別 { 内容 } => self.特別を書く(内容)?,
                ノード::罫(罫) => {
                    let 高さ = 罫.高さ.unwrap_or(b.高さ);
                    let 深さ = 罫.深さ.unwrap_or(b.深さ);
                    let 太さ = 高さ.saturating_add(深さ);
                    let 幅 = 罫.幅.unwrap_or(-(1 << 30));
                    if 太さ > 0 && 幅 > 0 {
                        self.横を合わせる()?;
                        self.cur_v = base_line.checked_add(深さ).ok_or_else(|| {
                            エラー::新規("DVIの縦位置が32ビットを超えました")
                        })?;
                        self.縦を合わせる()?;
                        self.バイト(132); // set_rule
                        self.整数(太さ);
                        self.整数(幅);
                        self.cur_v = base_line;
                        self.dvi_h = self.dvi_h.checked_add(幅).ok_or_else(|| {
                            エラー::新規("DVIの横位置が32ビットを超えました")
                        })?;
                    }
                    self.横へ(幅)?;
                }
                ノード::箱(子) => {
                    if 子.節群.is_empty() {
                        self.横へ(子.幅)?;
                    } else {
                        let save_h = self.dvi_h;
                        let save_v = self.dvi_v;
                        self.cur_v = base_line.checked_add(子.移動量).ok_or_else(|| {
                            エラー::新規("DVIの縦位置が32ビットを超えました")
                        })?;
                        let edge = self.cur_h;
                        match 子.種 {
                            箱種::横 => self.横リストを書く(子, 字体群, 深さ + 1)?,
                            箱種::縦 => self.縦リストを書く(子, 字体群, 深さ + 1)?,
                        }
                        self.dvi_h = save_h;
                        self.dvi_v = save_v;
                        self.cur_h = edge.checked_add(子.幅).ok_or_else(|| {
                            エラー::新規("DVIの横位置が32ビットを超えました")
                        })?;
                        self.cur_v = base_line;
                    }
                }
            }
        }
        self.移動節を刈る(save_loc);
        if 深さ > 0 {
            self.dvi_pop(save_loc);
        }
        Ok(())
    }

    /// tex.webのvlist_out。入口は箱の下端で、原典は高さだけ戻して上端から始める。
    fn 縦リストを書く(
        &mut self, b: &箱, 字体群: &[フォント], 深さ: u16
    ) -> 結果<()> {
        let left_edge = self.cur_h;
        self.cur_v = self
            .cur_v
            .checked_sub(b.高さ)
            .ok_or_else(|| エラー::新規("DVIの縦位置が32ビットを超えました"))?;
        let mut 設定 = グルー設定::新規(b);
        self.max_push = self.max_push.max(深さ);
        if 深さ > 0 {
            self.バイト(141); // push
        }
        let save_loc = self.bytes.len();
        for 節 in &b.節群 {
            match 節 {
                ノード::箱(子) => {
                    if 子.節群.is_empty() {
                        self.縦へ(子.高さ)?;
                        self.縦へ(子.深さ)?;
                    } else {
                        self.縦へ(子.高さ)?;
                        self.縦を合わせる()?;
                        let save_h = self.dvi_h;
                        let save_v = self.dvi_v;
                        self.cur_h = left_edge.checked_add(子.移動量).ok_or_else(|| {
                            エラー::新規("DVIの横位置が32ビットを超えました")
                        })?;
                        match 子.種 {
                            箱種::横 => self.横リストを書く(子, 字体群, 深さ + 1)?,
                            箱種::縦 => self.縦リストを書く(子, 字体群, 深さ + 1)?,
                        }
                        self.dvi_h = save_h;
                        self.dvi_v = save_v;
                        self.cur_v = save_v.checked_add(子.深さ).ok_or_else(|| {
                            エラー::新規("DVIの縦位置が32ビットを超えました")
                        })?;
                        self.cur_h = left_edge;
                    }
                }
                ノード::グルー(g) => {
                    let 幅 = 設定.調整(g);
                    self.縦へ(幅)?;
                }
                ノード::カーン { 量, .. } => self.縦へ(*量)?,
                ノード::ペナルティ(_) => {}
                ノード::特別 { 内容 } => self.特別を書く(内容)?,
                ノード::罫(罫) => {
                    let 太さ = 罫
                        .高さ
                        .unwrap_or(-(1 << 30))
                        .saturating_add(罫.深さ.unwrap_or(-(1 << 30)));
                    let 幅 = 罫.幅.unwrap_or(b.幅);
                    self.縦へ(太さ)?;
                    if 太さ > 0 && 幅 > 0 {
                        self.横を合わせる()?;
                        self.縦を合わせる()?;
                        self.バイト(137); // put_rule
                        self.整数(太さ);
                        self.整数(幅);
                    }
                }
                ノード::文字 { .. } | ノード::合字 { .. } => {
                    return Err(エラー::新規("縦箱の中の文字は段落が必要です"));
                }
            }
        }
        self.移動節を刈る(save_loc);
        if 深さ > 0 {
            self.dvi_pop(save_loc);
        }
        Ok(())
    }
}

pub struct 出力結果 {
    pub バイト列: Vec<u8>,
    pub 使用字体: Vec<usize>,
}

pub fn 版面を書き出す(doc: &文書) -> 結果<Vec<u8>> {
    Ok(依存付きで書き出す(doc)?.バイト列)
}

pub fn 依存付きで書き出す(doc: &文書) -> 結果<出力結果> {
    if doc.ページ群.is_empty() {
        return Err(エラー::新規("DVI requires at least one page"));
    }
    let count =
        u16::try_from(doc.ページ群.len()).map_err(|_| エラー::新規("too many DVI pages"))?;
    let mut w = DVI書出し器 {
        bytes: Vec::new(),
        used: Vec::new(),
        selected: None,
        max_push: 0,
        dvi_h: 0,
        dvi_v: 0,
        cur_h: 0,
        cur_v: 0,
        下スタック: Vec::new(),
        右スタック: Vec::new(),
        バッファ位置: 0,
        バッファ限界: バッファ長,
        dvi_gone: 0,
    };
    w.バイト(247); // pre
    w.バイト(2);
    w.整数(NUM);
    w.整数(DEN);
    w.整数(doc.倍率);
    let comment = b"knutex 0.1";
    w.バイト(comment.len() as u8);
    for &b in comment {
        w.バイト(b);
    }
    let mut last_bop = -1;
    let mut max_h = 0;
    let mut max_v = 0;
    for page in &doc.ページ群 {
        let extent = page
            .高さ
            .checked_add(page.深さ)
            .filter(|n| *n <= MAX_DIMEN)
            .ok_or_else(|| エラー::新規("Huge page cannot be shipped out"))?;
        if page.高さ > MAX_DIMEN || page.深さ > MAX_DIMEN || page.幅 > MAX_DIMEN {
            return Err(エラー::新規("Huge page cannot be shipped out"));
        }
        max_h = max_h.max(page.幅);
        max_v = max_v.max(extent);
        let bop = w.出力位置()?;
        w.バイト(139); // bop
        for _ in 0..10 {
            w.整数(0); // TeX count registers start at zero
        }
        w.整数(last_bop);
        last_bop = bop;
        w.selected = None;
        w.dvi_h = 0;
        w.dvi_v = 0;
        w.cur_h = 0;
        w.cur_v = page.高さ;
        match page.種 {
            箱種::横 => w.横リストを書く(page, &doc.字体群, 0)?,
            箱種::縦 => w.縦リストを書く(page, &doc.字体群, 0)?,
        }
        w.バイト(140); // eop
    }
    let post = w.出力位置()?;
    w.バイト(248); // post
    w.整数(last_bop);
    w.整数(NUM);
    w.整数(DEN);
    w.整数(doc.倍率);
    w.整数(max_v);
    w.整数(max_h);
    for b in w.max_push.to_be_bytes() {
        w.バイト(b);
    }
    for b in count.to_be_bytes() {
        w.バイト(b);
    }
    let mut 使用 = w.used.clone();
    使用.sort_unstable();
    for f in 使用.into_iter().rev() {
        w.字体定義を書く(f, &doc.字体群[f])?;
    }
    w.バイト(249); // post_post
    w.整数(post);
    w.バイト(2);
    for _ in 0..4 {
        w.バイト(223);
    }
    while !w.bytes.len().is_multiple_of(4) {
        w.バイト(223);
    }
    Ok(出力結果 {
        バイト列: w.bytes,
        使用字体: w.used,
    })
}
