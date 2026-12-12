//! tex.web's main_lig_loop expressed as a cursor and a queue of pending glyphs.
//! The eight TFM ligature operations retain/delete the operands and advance
//! the cursor; this is not string replacement. Boundary items never ship out.
use crate::{
    エラー,
    字幅::{TFM命令, フォント},
    結果,
};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 元文字 {
    pub 文字: char,
    pub 位置: usize,
    pub 展開元: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 字形 {
    pub 文字: u8,
    pub 合字か: bool,
    /// Original characters consumed, in order, including earlier ligatures.
    /// Retained operands are not consumed components (as in lig_ptr).
    pub 元文字列: Vec<元文字>,
    pub 左境界: bool,
    pub 右境界: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum 組版要素 {
    字形(字形),
    カーン(i32),
}

struct 処理中字形 {
    文字: Option<u8>,
    合字: bool,
    元文字列: Vec<元文字>,
    左結合: bool,
    右結合: bool,
}
impl 処理中字形 {
    fn 境界を作る() -> Self {
        Self {
            文字: None,
            合字: false,
            元文字列: Vec::new(),
            左結合: false,
            右結合: false,
        }
    }
    fn 送り出す(self, output: &mut Vec<組版要素>) {
        if let Some(文字) = self.文字 {
            output.push(組版要素::字形(字形 {
                文字,
                合字か: self.合字,
                元文字列: self.元文字列,
                左境界: self.左結合,
                右境界: self.右結合,
            }));
        }
    }
}

/// The flags suppress a boundary as \noboundary does, not a real character.
pub fn 合字を組む(
    字体: &フォント,
    input: &[元文字],
    左境界: bool,
    右境界: bool,
) -> 結果<Vec<組版要素>> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let mut queue = VecDeque::new();
    for &source in input {
        字体
            .字形寸法を得る(source.文字)
            .map_err(|e| e.位置付き(source.位置))?;
        let 文字 = u8::try_from(source.文字 as u32)
            .map_err(|_| エラー::新規("TFM character exceeds 255").位置付き(source.位置))?;
        queue.push_back(処理中字形 {
            文字: Some(文字),
            合字: false,
            元文字列: vec![source],
            左結合: false,
            右結合: false,
        });
    }
    if 右境界 {
        queue.push_back(処理中字形::境界を作る());
    }
    let mut left = if 左境界 {
        処理中字形::境界を作る()
    } else {
        queue.pop_front().unwrap()
    };
    let mut output = Vec::new();
    // TeX allows interrupting infinite ligature loops. This prototype instead
    // bounds rewrite steps; it must diagnose a cycle rather than hang or omit it.
    let mut budget = input.len().saturating_mul(64).saturating_add(4096);
    while let Some(mut right) = queue.pop_front() {
        if budget == 0 {
            return Err(
                エラー::新規("ligature rewrite budget exceeded (possible cycle)")
                    .位置付き(input[0].位置),
            );
        }
        budget -= 1;
        match 字体.命令を得る(left.文字, right.文字)? {
            None => {
                left.送り出す(&mut output);
                left = right;
            }
            Some(TFM命令::カーン(kern)) => {
                left.送り出す(&mut output);
                output.push(組版要素::カーン(kern));
                left = right;
            }
            Some(TFM命令::合字 {
                operation,
                replacement,
            }) => {
                // Matches the cases in tex.web's "Do ligature or kern command".
                // Noncanonical opcodes take its othercases (same as op 0).
                let (keep_left, keep_right, pass) = match operation {
                    1 => (false, true, 0),
                    2 => (true, false, 0),
                    3 => (true, true, 0),
                    5 => (false, true, 1),
                    6 => (true, false, 1),
                    7 => (true, true, 1),
                    11 => (true, true, 2),
                    _ => (false, false, 0),
                };
                let 左結合 = left.文字.is_none()
                    || (!keep_left && left.左結合)
                    || (!keep_right && right.左結合);
                let 右結合 = right.文字.is_none()
                    || (!keep_left && left.右結合)
                    || (!keep_right && right.右結合);
                let mut 元文字列 = if keep_left {
                    Vec::new()
                } else {
                    std::mem::take(&mut left.元文字列)
                };
                if !keep_right {
                    元文字列.append(&mut right.元文字列);
                }
                let replacement = 処理中字形 {
                    文字: Some(replacement),
                    合字: true,
                    元文字列,
                    左結合,
                    右結合,
                };
                if keep_right {
                    queue.push_front(right);
                }
                if keep_left {
                    queue.push_front(replacement);
                } else {
                    left = replacement;
                }
                // With the left operand retained, the cursor stays there.
                for _ in 0..pass {
                    left.送り出す(&mut output);
                    match queue.pop_front() {
                        Some(next) => left = next,
                        None => return Ok(output),
                    }
                }
            }
        }
    }
    left.送り出す(&mut output);
    Ok(output)
}
