//! TeX の `\openout`・`\write`・`\closeout` の出力先。
//!
//! 原典（tex.web §53）は流れ 0〜15 を出力ファイル、16 をログ、17 を端末とする。
//! エンジンは流れの番号と中身だけを渡し、どこへ出すかはこの trait の実装が決める。

use crate::{エラー, 結果};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Write,
    path::{Component, Path, PathBuf},
};

/// 原典のログの流れ。
pub const ログ: u8 = 16;
/// 原典の端末の流れ。
pub const 端末: u8 = 17;

/// 診断出力の種類。原典の selector の使い分けに対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 診断種 {
    /// \show などの表示。`> ` で始まる診断行。
    表示,
    /// \message。改行を伴わない。
    メッセージ,
    /// tex.web の error。範囲外の値を直すなどの回復の記録。
    誤り,
}

/// エンジンが出した診断。原典の端末・ログへの表示に相当する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 診断 {
    pub 種: 診断種,
    pub 内容: String,
    /// 内容の後に改行を出すか。\message は出さない。
    pub 改行: bool,
}

/// `\openout`・`\write`・`\closeout` を受け取る先。
pub trait 書き出し先 {
    /// `\openout`。同じ流れが開いていれば閉じてから開き直す。
    fn 開く(&mut self, 流れ: u8, 名前: &str) -> 結果<()>;
    /// `\write` の展開済みの内容。
    fn 書く(&mut self, 流れ: u8, 内容: &str) -> 結果<()>;
    /// `\closeout`。
    fn 閉じる(&mut self, 流れ: u8) -> 結果<()>;
}

/// 出力をメモリへ残す。試験と、書き出しを捨てる既定の組版に使う。
#[derive(Debug, Default)]
pub struct 記録 {
    /// 開いた順の流れと名前。
    pub 開いた: Vec<(u8, String)>,
    /// 流れごとに書いた内容。
    pub 内容: BTreeMap<u8, String>,
    /// 閉じた順の流れ。
    pub 閉じた: Vec<u8>,
}

impl 記録 {
    /// 流れへ書いた内容。まだ何も書いていなければ空。
    pub fn 取る(&self, 流れ: u8) -> &str {
        self.内容.get(&流れ).map(String::as_str).unwrap_or("")
    }
}

impl 書き出し先 for 記録 {
    fn 開く(&mut self, 流れ: u8, 名前: &str) -> 結果<()> {
        self.開いた.push((流れ, 名前.to_owned()));
        self.内容.insert(流れ, String::new());
        Ok(())
    }
    fn 書く(&mut self, 流れ: u8, 内容: &str) -> 結果<()> {
        self.内容.entry(流れ).or_default().push_str(内容);
        Ok(())
    }
    fn 閉じる(&mut self, 流れ: u8) -> 結果<()> {
        self.閉じた.push(流れ);
        Ok(())
    }
}

/// 流れ 0〜15 をディレクトリ直下のファイルへ書き、16・17 は記録へ残す。
pub struct ディレクトリ {
    根: PathBuf,
    開いている: BTreeMap<u8, File>,
    記録: 記録,
}

impl ディレクトリ {
    pub fn 新規(根: impl Into<PathBuf>) -> Self {
        Self {
            根: 根.into(),
            開いている: BTreeMap::new(),
            記録: 記録::default(),
        }
    }

    /// 16・17 の流れを含む、これまでの書き出しの記録。
    pub fn 記録(&self) -> &記録 {
        &self.記録
    }

    fn 経路(&self, 名前: &str) -> 結果<PathBuf> {
        let 経路 = Path::new(名前);
        let mut 部品 = 経路.components();
        let 直下の名前 = matches!(部品.next(), Some(Component::Normal(_))) && 部品.next().is_none();
        if !直下の名前 || 名前.contains(['\\', ':']) {
            return Err(エラー::新規(format!(
                "出力ファイル名はディレクトリ直下の名前だけにしてください: {名前}"
            )));
        }
        Ok(self.根.join(経路))
    }
}

impl 書き出し先 for ディレクトリ {
    fn 開く(&mut self, 流れ: u8, 名前: &str) -> 結果<()> {
        if 流れ >= 16 {
            return Err(エラー::新規(format!("流れ{流れ}は開けません")));
        }
        let 経路 = self.経路(名前)?;
        self.閉じる(流れ)?;
        std::fs::create_dir_all(&self.根)
            .map_err(|失敗| エラー::新規(format!("{}: {失敗}", self.根.display())))?;
        let ファイル = File::create(&経路)
            .map_err(|失敗| エラー::新規(format!("{}: {失敗}", 経路.display())))?;
        self.開いている.insert(流れ, ファイル);
        self.記録.開く(流れ, 名前)
    }

    fn 書く(&mut self, 流れ: u8, 内容: &str) -> 結果<()> {
        self.記録.書く(流れ, 内容)?;
        if let Some(ファイル) = self.開いている.get_mut(&流れ) {
            ファイル
                .write_all(内容.as_bytes())
                .map_err(|失敗| エラー::新規(format!("出力に失敗しました: {失敗}")))?;
        }
        Ok(())
    }

    fn 閉じる(&mut self, 流れ: u8) -> 結果<()> {
        if let Some(mut ファイル) = self.開いている.remove(&流れ) {
            ファイル
                .flush()
                .map_err(|失敗| エラー::新規(format!("出力の確定に失敗しました: {失敗}")))?;
            self.記録.閉じる(流れ)?;
        }
        Ok(())
    }
}
