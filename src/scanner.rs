//! tex.web: Input stacks and states / get_next の部分集合。
//! 行の読込と、必要時に行うトークン化を分ける。文字の分類は実行時のcatcode表を使う。
//! 行末文字（end_line_char）は行を読む時点の値を buffer[limit] へ置き、
//! ほかの文字と同じく catcode で処理する。
use crate::{エラー, 結果};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 文字分類 {
    制御記号,
    群開始,
    群終了,
    数式移動,
    整列移動,
    行末,
    引数印,
    上付き,
    下付き,
    無視,
    空白,
    英字,
    その他,
    有効文字,
    注釈,
    無効,
}

impl 文字分類 {
    /// tex.web の command code（0〜15）。
    pub fn 番号(self) -> u8 {
        self as u8
    }

    /// tex.web の command code（0〜15）との対応。
    pub fn 番号から(番号: u8) -> Option<Self> {
        Some(match 番号 {
            0 => Self::制御記号,
            1 => Self::群開始,
            2 => Self::群終了,
            3 => Self::数式移動,
            4 => Self::整列移動,
            5 => Self::行末,
            6 => Self::引数印,
            7 => Self::上付き,
            8 => Self::下付き,
            9 => Self::無視,
            10 => Self::空白,
            11 => Self::英字,
            12 => Self::その他,
            13 => Self::有効文字,
            14 => Self::注釈,
            15 => Self::無効,
            _ => return None,
        })
    }
}

/// 256文字分のcatcode表。原典の ASCII 範囲に加え、範囲外の文字は
/// 暫定として英字（Unicode の字母）かその他に分ける。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 文字分類表 {
    表: [文字分類; 256],
}

impl Default for 文字分類表 {
    fn default() -> Self {
        Self::新規()
    }
}

impl 文字分類表 {
    pub fn 新規() -> Self {
        use 文字分類::*;
        let mut 表 = [その他; 256];
        表[0] = 無視;
        表[13] = 行末;
        表[32] = 空白;
        表[35] = 引数印;
        表[36] = 数式移動;
        表[37] = 注釈;
        表[38] = 整列移動;
        表[92] = 制御記号;
        表[94] = 上付き;
        表[95] = 下付き;
        表[123] = 群開始;
        表[125] = 群終了;
        表[126] = 有効文字;
        表[127] = 無効;
        for 文字 in b'A'..=b'Z' {
            表[usize::from(文字)] = 英字;
        }
        for 文字 in b'a'..=b'z' {
            表[usize::from(文字)] = 英字;
        }
        Self { 表 }
    }
    pub fn 得る(&self, 文字: char) -> 文字分類 {
        if (文字 as u32) < 256 {
            self.表[文字 as usize]
        } else if 文字.is_alphabetic() {
            文字分類::英字
        } else {
            文字分類::その他
        }
    }
    pub fn 設定する(&mut self, 文字: u8, 分類: 文字分類) {
        self.表[usize::from(文字)] = 分類;
    }
}

/// tex.web の is_hex。十六進の数字は小文字の a〜f だけを認める。
fn is_hex(c: char) -> bool {
    c.is_ascii_digit() || ('a'..='f').contains(&c)
}

/// tex.web の hex_to_cur_chr の一文字分。
fn hexの数字(c: char) -> u32 {
    if let Some(d) = c.to_digit(10) {
        d
    } else {
        c as u32 - 'a' as u32 + 10
    }
}

fn hexの文字(c: char, cc: char) -> char {
    char::from_u32(16 * hexの数字(c) + hexの数字(cc)).unwrap_or('\0')
}

/// `^^c` の展開。c の6ビット目を反転する（tex.web の c±@'100）。
fn xor_64(c: char) -> char {
    let 値 = c as u32;
    char::from_u32(if 値 < 64 { 値 + 64 } else { 値 - 64 }).unwrap_or('\0')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 種別 {
    文字(char, 文字分類),
    制御綴(String),
    空白,
    /// \noexpand が入力へ挿す内部マーカー。字句処理は生成しない。
    抑制印,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct トークン {
    pub 種別: 種別,
    /// 元入力のUTF-8バイト位置。展開後の仮想文字列の位置ではない。
    pub 位置: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum 字句状態 {
    行頭,
    行中,
    空白読み飛ばし,
}

/// 入力の一行。文字の位置は元入力のUTF-8バイト位置。
struct 行 {
    文字: Vec<(usize, char)>,
    /// 行末文字を置く位置（末尾の空白を除いた後の終端）。
    終端: usize,
}

pub struct 字句器 {
    行群: Vec<行>,
    次の行: usize,
    /// 現在の行のバッファ。行末文字を含む（tex.web の buffer）。
    バッファ: Vec<(usize, char)>,
    /// バッファ内の次の位置（tex.web の loc）。
    位置: usize,
    state: 字句状態,
}

impl 字句器 {
    pub fn 新規(source: &str) -> Self {
        let mut 行群 = Vec::new();
        let mut base = 0;
        for line in source.split_inclusive('\n') {
            let text = line.strip_suffix('\n').unwrap_or(line);
            let text = text
                .strip_suffix('\r')
                .unwrap_or(text)
                .trim_end_matches(' ');
            行群.push(行 {
                文字: text.char_indices().map(|(n, c)| (base + n, c)).collect(),
                終端: base + text.len(),
            });
            base += line.len();
        }
        Self {
            行群,
            次の行: 0,
            バッファ: Vec::new(),
            位置: 0,
            state: 字句状態::行頭,
        }
    }

    /// 次の行をバッファへ読む（tex.web の input_ln と firm_up_the_line）。
    /// 行末文字が有効なら buffer[limit] へ置き、無効なら置かない。
    fn 行を読む(&mut self, 行末文字: i32) -> bool {
        let Some(行) = self.行群.get(self.次の行) else {
            return false;
        };
        self.バッファ = 行.文字.clone();
        if (0..=255).contains(&行末文字) {
            self.バッファ.push((行.終端, char::from(行末文字 as u8)));
        }
        self.次の行 += 1;
        self.位置 = 0;
        true
    }

    /// tex.web の line。現在バッファにある行の番号（1始まり、未読込みは0）。
    pub fn 現在行(&self) -> i64 {
        self.次の行 as i64
    }

    /// 位置 `位置` の文字を、tex.web の `^^` 展開（sup_mark）を適用して調べる。
    /// (展開後の文字, 分類, 消費する文字数) を返し、バッファは変えない。
    fn 調べる(
        &self,
        表: &文字分類表,
        位置: usize,
    ) -> Option<(char, 文字分類, usize)> {
        let &(_, mut c) = self.バッファ.get(位置)?;
        let mut 消費 = 1;
        loop {
            let 分類 = 表.得る(c);
            if 分類 == 文字分類::上付き {
                if let Some(&(_, 次)) = self.バッファ.get(位置 + 消費)
                    && 次 == c
                    && let Some(&(_, c2)) = self.バッファ.get(位置 + 消費 + 1)
                    && (c2 as u32) < 128
                {
                    let (新, 追加) = if is_hex(c2)
                        && let Some(&(_, c3)) = self.バッファ.get(位置 + 消費 + 2)
                        && is_hex(c3)
                    {
                        (hexの文字(c2, c3), 3)
                    } else {
                        (xor_64(c2), 2)
                    };
                    消費 += 追加;
                    c = 新;
                    continue;
                }
            }
            return Some((c, 分類, 消費));
        }
    }

    /// tex.web の scan a control sequence。行のバッファの外は読まない。
    fn 制御綴を読む(&mut self, 表: &文字分類表) -> 種別 {
        let Some((mut c, 分類, 長)) = self.調べる(表, self.位置) else {
            // loc>limit では null_cs（\csname\endcsname と同じ空の制御綴）。
            return 種別::制御綴(String::new());
        };
        self.位置 += 長;
        let mut 名前 = String::new();
        if 分類 == 文字分類::英字 {
            loop {
                名前.push(c);
                let Some((次, 次分類, 次長)) = self.調べる(表, self.位置) else {
                    break;
                };
                if 次分類 != 文字分類::英字 {
                    break;
                }
                c = 次;
                self.位置 += 次長;
            }
            self.state = 字句状態::空白読み飛ばし;
        } else {
            名前.push(c);
            self.state = if 分類 == 文字分類::空白 {
                字句状態::空白読み飛ばし
            } else {
                字句状態::行中
            };
        }
        種別::制御綴(名前)
    }

    pub fn 次のトークン(
        &mut self,
        表: &文字分類表,
        行末文字: i32,
    ) -> 結果<Option<トークン>> {
        loop {
            if self.位置 >= self.バッファ.len() {
                if !self.行を読む(行末文字) {
                    return Ok(None);
                }
                // tex.web: 行を使い切ったら state:=new_line。
                self.state = 字句状態::行頭;
                continue;
            }
            let Some((c, 分類, 長)) = self.調べる(表, self.位置) else {
                unreachable!("位置がバッファ内なら文字があります")
            };
            let 位置 = self.バッファ[self.位置].0;
            self.位置 += 長;
            match 分類 {
                文字分類::無視 => {}
                文字分類::注釈 => {
                    // Finish line: 残りを読み捨てる。
                    self.位置 = self.バッファ.len();
                }
                文字分類::行末 => {
                    self.位置 = self.バッファ.len();
                    match self.state {
                        字句状態::行中 => {
                            self.state = 字句状態::行頭;
                            return Ok(Some(トークン {
                                種別: 種別::空白,
                                位置,
                            }));
                        }
                        字句状態::行頭 => {
                            return Ok(Some(トークン {
                                種別: 種別::制御綴("par".into()),
                                位置,
                            }));
                        }
                        字句状態::空白読み飛ばし => {}
                    }
                }
                文字分類::空白 => {
                    if self.state == 字句状態::行中 {
                        self.state = 字句状態::空白読み飛ばし;
                        return Ok(Some(トークン {
                            種別: 種別::空白,
                            位置,
                        }));
                    }
                }
                文字分類::制御記号 => {
                    let 種別 = self.制御綴を読む(表);
                    return Ok(Some(トークン { 種別, 位置 }));
                }
                文字分類::無効 => {
                    return Err(エラー::新規("入力行に不正な文字があります").位置付き(位置));
                }
                _ => {
                    if self.state != 字句状態::行中 {
                        self.state = 字句状態::行中;
                    }
                    return Ok(Some(トークン {
                        種別: 種別::文字(c, 分類),
                        位置,
                    }));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn 種別列で行末(s: &str, 表: &文字分類表, 行末文字: i32) -> Vec<種別> {
        let mut 字句 = 字句器::新規(s);
        let mut result = Vec::new();
        while let Some(t) = 字句.次のトークン(表, 行末文字).unwrap() {
            result.push(t.種別);
        }
        result
    }
    fn 種別列で(s: &str, 表: &文字分類表) -> Vec<種別> {
        種別列で行末(s, 表, 13)
    }
    fn 種別列(s: &str) -> Vec<種別> {
        種別列で(s, &文字分類表::新規())
    }
    #[test]
    fn 行状態とコメントを読む() {
        assert_eq!(
            種別列("  a   b  \n\n% comment\nc"),
            vec![
                種別::文字('a', 文字分類::英字),
                種別::空白,
                種別::文字('b', 文字分類::英字),
                種別::空白,
                種別::制御綴("par".into()),
                種別::文字('c', 文字分類::英字),
                種別::空白,
            ]
        );
        assert_eq!(種別列("a%comment\nb"), 種別列("ab"));
        assert_eq!(種別列("a\r\nb\r\n"), 種別列("a\nb\n"));
    }
    #[test]
    fn 制御語後の空白と入力位置() {
        let 表 = 文字分類表::新規();
        let mut s = 字句器::新規("\\relax  a");
        assert_eq!(
            s.次のトークン(&表, 13).unwrap().unwrap().種別,
            種別::制御綴("relax".into())
        );
        assert_eq!(s.次のトークン(&表, 13).unwrap().unwrap().位置, 8);
        assert_eq!(
            種別列("\\ a"),
            vec![
                種別::制御綴(" ".into()),
                種別::文字('a', 文字分類::英字),
                種別::空白
            ]
        );
    }
    #[test]
    fn catcode表に従って文字と制御綴を区切る() {
        use 文字分類::*;
        let mut 表 = 文字分類表::新規();
        表.設定する(b'@', 英字);
        assert_eq!(
            種別列で("\\a@b @", &表),
            vec![
                種別::制御綴("a@b".into()),
                種別::文字('@', 英字),
                種別::空白,
            ]
        );
        表.設定する(b'@', その他);
        assert_eq!(
            種別列で("\\a@b", &表),
            vec![
                種別::制御綴("a".into()),
                種別::文字('@', その他),
                種別::文字('b', 英字),
                種別::空白,
            ]
        );
        表.設定する(b' ', その他);
        assert_eq!(
            種別列で("a b", &表),
            vec![
                種別::文字('a', 英字),
                種別::文字(' ', その他),
                種別::文字('b', 英字),
                種別::空白,
            ]
        );
    }
    #[test]
    fn 生成済みのトークンは後のcatcode変更で変わらない() {
        use 文字分類::*;
        let mut 表 = 文字分類表::新規();
        表.設定する(b'@', 英字);
        let mut s = 字句器::新規("a@b");
        assert_eq!(
            s.次のトークン(&表, 13).unwrap().unwrap().種別,
            種別::文字('a', 英字)
        );
        assert_eq!(
            s.次のトークン(&表, 13).unwrap().unwrap().種別,
            種別::文字('@', 英字)
        );
        表.設定する(b'@', その他);
        assert_eq!(
            s.次のトークン(&表, 13).unwrap().unwrap().種別,
            種別::文字('b', 英字)
        );
    }
    #[test]
    fn 行末文字を行の末尾へ付ける() {
        use 文字分類::*;
        let 表 = 文字分類表::新規();
        // 13（car_ret）は行中の文字の後へ空白を出す。
        assert_eq!(
            種別列で行末("a\nb", &表, 13),
            vec![
                種別::文字('a', 英字),
                種別::空白,
                種別::文字('b', 英字),
                種別::空白,
            ]
        );
        // 空行は行頭状態の car_ret なので \par になる。
        assert_eq!(
            種別列で行末("a\n\nb", &表, 13),
            vec![
                種別::文字('a', 英字),
                種別::空白,
                種別::制御綴("par".into()),
                種別::文字('b', 英字),
                種別::空白,
            ]
        );
        // 32（spacer）の空行は無視され、\par にならない。
        assert_eq!(
            種別列で行末("a\n\nb", &表, 32),
            vec![
                種別::文字('a', 英字),
                種別::空白,
                種別::文字('b', 英字),
                種別::空白,
            ]
        );
    }
    #[test]
    fn 行末文字が無効なら付けない() {
        use 文字分類::*;
        let 表 = 文字分類表::新規();
        // 原典の end_line_char_inactive は 0〜255 の外。
        for 行末文字 in [-1, 256, 1000] {
            assert_eq!(
                種別列で行末("a\n\nb", &表, 行末文字),
                vec![種別::文字('a', 英字), 種別::文字('b', 英字),],
                "行末文字={行末文字}"
            );
        }
        // 255 は有効で、その文字コードが行末へ付く。
        assert_eq!(
            種別列で行末("a\nb", &表, 255),
            vec![
                種別::文字('a', 英字),
                種別::文字('\u{ff}', その他),
                種別::文字('b', 英字),
                種別::文字('\u{ff}', その他),
            ]
        );
    }
    #[test]
    fn 英字の行末文字は制御語へ取り込まれる() {
        use 文字分類::*;
        let 表 = 文字分類表::新規();
        // 行末文字が英字なら、行末の制御語はその文字までを名前にする。
        // 次の行へは続かない。
        assert_eq!(
            種別列で行末("\\a\nX", &表, 88),
            vec![
                種別::制御綴("aX".into()),
                種別::文字('X', 英字),
                種別::文字('X', 英字),
            ]
        );
    }
    #[test]
    fn 上付き記号の二重は文字コードを短縮する() {
        use 文字分類::*;
        // ^^A は 64 との xor で文字 1。^^41 は十六進の 0x41。
        assert_eq!(
            種別列("^^A"),
            vec![種別::文字('\u{1}', その他), 種別::空白]
        );
        assert_eq!(
            種別列("^^41"),
            vec![種別::文字('A', 英字), 種別::空白]
        );
        // 十六進は小文字の a〜f だけ。^^a の後が十六進でなければ xor になる。
        assert_eq!(
            種別列("^^a!"),
            vec![
                種別::文字('!', その他),
                種別::文字('!', その他),
                種別::空白
            ]
        );
        // 二つ目の ^ がなければ短縮しない。
        assert_eq!(
            種別列("^A"),
            vec![種別::文字('^', 上付き), 種別::文字('A', 英字), 種別::空白]
        );
        // 制御綴の走査でも短縮し、結果の catcode で区切る。
        let mut 表 = 文字分類表::新規();
        表.設定する(0, 英字);
        assert_eq!(
            種別列で("\\a^^@^^@a", &表),
            vec![種別::制御綴("a\u{0}\u{0}a".into())]
        );
        // 行末文字も短縮の対象になる（^^M は改行文字）。
        assert_eq!(
            種別列("^^M"),
            vec![種別::制御綴("par".into())]
        );
    }

    #[test]
    fn 行末文字は行を読む時の値を使う() {
        let 表 = 文字分類表::新規();
        let mut s = 字句器::新規("a\nb");
        assert_eq!(
            s.次のトークン(&表, 13).unwrap().unwrap().種別,
            種別::文字('a', 文字分類::英字)
        );
        // 1行目の行末は13で処理する。
        assert_eq!(s.次のトークン(&表, 13).unwrap().unwrap().種別, 種別::空白);
        // 2行目はこの時点の -1 で読むので、行末文字が付かない。
        assert_eq!(
            s.次のトークン(&表, -1).unwrap().unwrap().種別,
            種別::文字('b', 文字分類::英字)
        );
        assert_eq!(s.次のトークン(&表, -1).unwrap(), None);
    }
}
