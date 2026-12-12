//! Knuth's tex.web is the reference; this is an intentionally small subset.
#[path = "mf.rs"]
pub mod mf;
#[path = "互換プロファイル.rs"]
pub mod 互換プロファイル;
#[path = "pdf.rs"]
pub mod pdf;
#[path = "gf.rs"]
pub mod gf;
#[path = "engine.rs"]
pub mod 処理;
#[path = "dvi.rs"]
pub mod 出力;
#[path = "ligature.rs"]
pub mod 合字;
#[path = "scanner.rs"]
pub mod 字句;
#[path = "tfm.rs"]
pub mod 字幅;
#[path = "pl.rs"]
pub mod プロパティ;
#[path = "展開.rs"]
pub mod 展開;
#[path = "束.rs"]
pub mod 束;
#[path = "tar.rs"]
pub mod 格納;
#[path = "版面.rs"]
pub mod 版面;
#[path = "状態.rs"]
pub mod 状態;
#[path = "書き出し.rs"]
pub mod 書き出し;
#[path = "形式.rs"]
pub mod 形式;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct エラー {
    pub 説明: String,
    pub 位置: Option<usize>,
}

impl エラー {
    pub fn 新規(説明: impl Into<String>) -> Self {
        Self {
            説明: 説明.into(),
            位置: None,
        }
    }
    pub fn 位置付き(mut self, 位置: usize) -> Self {
        self.位置.get_or_insert(位置);
        self
    }
}

impl std::fmt::Display for エラー {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.説明)
    }
}
impl std::error::Error for エラー {}
pub type 結果<T> = std::result::Result<T, エラー>;
