//! TRIP/TRAP の容量・診断設定を一か所にまとめた互換プロファイル。
//!
//! 値の出典は原典の手順書（`upstream/knuth/trip/tripman.tex` の Appendix A、
//! `upstream/knuth/trap/trapman.tex` の Appendix A）と、その記録である
//! `docs/trip.md`。通常の字形生成・組版の設定とは混ぜず、TRIP/TRAP の
//! 再現と比較にだけ使う。
//!
//! 入力と参照資料は `upstream/knuth/SHA256SUMS` と同じ SHA-256 で固定し、
//! 版は手順書と参照ログの表示から確かめる。容量・診断の検査は
//! `tex.web`・`mf.web` の「定数の整合を確かめる」節に合わせる。

use std::path::{Path, PathBuf};

/// 拷問テストの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 対象 {
    トリップ,
    トラップ,
}

/// 実行の段階。初期化は INITEX/INIMF で format/base を作る側。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 段階 {
    初期化,
    本実行,
}

impl 段階 {
    /// 診断や記録に使う段階の名前。
    pub fn 名前(self) -> &'static str {
        match self {
            Self::初期化 => "初期化",
            Self::本実行 => "本実行",
        }
    }
}

/// 原典の資料。経路はリポジトリの根からの相対。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 資料 {
    pub 名前: &'static str,
    pub 経路: &'static str,
    pub 用途: &'static str,
    /// 保存した原典の SHA-256（小文字の十六進）。`upstream/knuth/SHA256SUMS` と同じ値。
    pub sha256: &'static str,
}

impl 資料 {
    /// リポジトリの根から資料の経路を組み立てる。
    pub fn 経路(&self, リポジトリ根: &Path) -> PathBuf {
        リポジトリ根.join(self.経路)
    }

    /// 保存した資料の SHA-256 を計算し、記録と比べる。
    pub fn ハッシュを確かめる(&self, リポジトリ根: &Path) -> crate::結果<()> {
        let 内容 = std::fs::read(self.経路(リポジトリ根)).map_err(|原因| {
            crate::エラー::新規(format!("{}を読めません: {原因}", self.経路))
        })?;
        let 実際 = crate::束::ハッシュ(&内容);
        if 実際 != self.sha256 {
            return Err(crate::エラー::新規(format!(
                "{}のSHA-256が記録と違います: 実際 {実際} / 記録 {}",
                self.経路, self.sha256
            )));
        }
        Ok(())
    }
}

/// 原典の手順書が指定する容量。指定のない容量は tex.web/mf.web の標準値を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 容量 {
    pub mem_min: i32,
    /// TeX の `mem_bot`。METAFONT には対応する定数がないため `None`。
    pub mem_bot: Option<i32>,
    pub mem_top: i32,
    pub mem_max: i32,
}

/// 診断・画面・デバッグの設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 診断 {
    pub error_line: i32,
    pub half_error_line: i32,
    pub max_print_line: i32,
    pub screen_width: Option<i32>,
    pub screen_depth: Option<i32>,
    pub gf_buf_size: Option<i32>,
    /// 原典の `debug` マクロを無効（null）にするか。
    pub debugを無効化: bool,
    /// 原典の `gubed` マクロを無効（null）にするか。
    pub gubedを無効化: bool,
    /// 画面への表示をログへ記録する変更を入れるか。
    pub 画面をログへ: bool,
}

/// 原典の入力で最初に一致しなくなる位置と診断の要約。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 不一致 {
    pub 段階: 段階,
    pub 行: usize,
    pub 桁: usize,
    /// 診断の説明のうち、位置とともに再現を確かめる先頭部分。
    pub 説明: &'static str,
}

/// TRIP/TRAP の実行条件と、その条件で最初に止まる位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 互換プロファイル {
    pub 名前: &'static str,
    pub 対象: 対象,
    pub 原典の版: &'static str,
    pub 入力: 資料,
    pub 参照資料: &'static [資料],
    pub 容量: 容量,
    pub 診断: 診断,
    pub 最初の不一致: &'static [不一致],
}

impl 互換プロファイル {
    /// 入力資料の経路。
    pub fn 入力経路(&self, リポジトリ根: &Path) -> PathBuf {
        self.入力.経路(リポジトリ根)
    }

    /// 入力資料を読む。作業ファイルは作らない。
    pub fn 入力を読む(&self, リポジトリ根: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(self.入力経路(リポジトリ根))
    }

    /// 段階ごとの最初の不一致。
    pub fn 最初の不一致(&self, 段階: 段階) -> Option<&'static 不一致> {
        self.最初の不一致.iter().find(|不一致| 不一致.段階 == 段階)
    }

    /// 実際の停止位置と診断が、記録した最初の不一致と一致するか。
    pub fn 一致する(&self, 段階: 段階, 行: usize, 桁: usize, 説明: &str) -> bool {
        self.最初の不一致(段階)
            .is_some_and(|期待| 期待.行 == 行 && 期待.桁 == 桁 && 説明.starts_with(期待.説明))
    }

    /// 原典の制約に対する設定の整合を確かめる。
    ///
    /// 容量と診断の条件は、`tex.web`・`mf.web` の「定数の整合を確かめる」節
    /// （`bad:=...` を立てる検査）に合わせる。
    pub fn 設定を検査する(&self) -> crate::結果<()> {
        let 容量 = self.容量;
        let 誤り = |説明: String| crate::エラー::新規(説明);
        if !(容量.mem_min <= 容量.mem_top && 容量.mem_top <= 容量.mem_max) {
            return Err(誤り(format!(
                "{}の容量の順序が不正です: mem_min={} mem_top={} mem_max={}",
                self.名前, 容量.mem_min, 容量.mem_top, 容量.mem_max
            )));
        }
        if let Some(mem_bot) = 容量.mem_bot
            && !(容量.mem_min <= mem_bot && mem_bot <= 容量.mem_top)
        {
            return Err(誤り(format!(
                "{}のmem_bot={mem_bot}がmem_min={}とmem_top={}の間にありません",
                self.名前, 容量.mem_min, 容量.mem_top
            )));
        }
        // tex.web は mem_bot+1100>mem_top、mf.web は mem_min+1100>mem_top を誤りとする。
        let 下端 = 容量.mem_bot.unwrap_or(容量.mem_min);
        if 下端 + 1100 > 容量.mem_top {
            return Err(誤り(format!(
                "{}のmem_top={}は下端{}+1100より大きい必要があります",
                self.名前, 容量.mem_top, 下端
            )));
        }
        // tex.web §25 は mem_top>=256+11、両者とも mem_max<max_halfword=65535 を要求する。
        if self.対象 == 対象::トリップ && 容量.mem_top < 256 + 11 {
            return Err(誤り(format!(
                "{}のmem_top={}は267以上である必要があります",
                self.名前, 容量.mem_top
            )));
        }
        if 容量.mem_max >= 65535 {
            return Err(誤り(format!(
                "{}のmem_max={}はmax_halfword=65535より小さい必要があります",
                self.名前, 容量.mem_max
            )));
        }
        let 診断 = self.診断;
        if !(30..=診断.error_line - 15).contains(&診断.half_error_line) {
            return Err(誤り(format!(
                "{}のhalf_error_line={}は30以上かつerror_line-15以下である必要があります",
                self.名前, 診断.half_error_line
            )));
        }
        if 診断.max_print_line < 60 {
            return Err(誤り(format!(
                "{}のmax_print_line={}は60以上である必要があります",
                self.名前, 診断.max_print_line
            )));
        }
        for (名前, 値) in [
            ("screen_width", 診断.screen_width),
            ("screen_depth", 診断.screen_depth),
            ("gf_buf_size", 診断.gf_buf_size),
        ] {
            if let Some(値) = 値
                && 値 <= 0
            {
                return Err(誤り(format!(
                    "{}の{名前}={値}は正の値である必要があります",
                    self.名前
                )));
            }
        }
        // mf.web は gf_buf_size mod 8<>0 を誤りとする（tex.web の dvi_buf_size と同じ）。
        if let Some(gf_buf_size) = 診断.gf_buf_size
            && gf_buf_size % 8 != 0
        {
            return Err(誤り(format!(
                "{}のgf_buf_size={gf_buf_size}は8の倍数である必要があります",
                self.名前
            )));
        }
        // TRIP の本実行は trip.tfm、TRAP の本実行は trap.base を読む段階を記録する。
        if self.最初の不一致(段階::本実行).is_none() {
            return Err(誤り(format!(
                "{}に本実行の最初の不一致が記録されていません",
                self.名前
            )));
        }
        Ok(())
    }

    /// 実行記録に残す一行の要約。
    pub fn 概要(&self) -> String {
        let mut 容量文 = format!("mem_min={}", self.容量.mem_min);
        if let Some(mem_bot) = self.容量.mem_bot {
            容量文.push_str(&format!(" mem_bot={mem_bot}"));
        }
        容量文.push_str(&format!(
            " mem_top={} mem_max={}",
            self.容量.mem_top, self.容量.mem_max
        ));
        let mut 文 = format!(
            "{} プロファイル: {}; 入力 {}; 容量 {}; 診断 error_line={} half_error_line={} max_print_line={}",
            self.名前,
            self.原典の版,
            self.入力.経路,
            容量文,
            self.診断.error_line,
            self.診断.half_error_line,
            self.診断.max_print_line,
        );
        for (名前, 値) in [
            ("screen_width", self.診断.screen_width),
            ("screen_depth", self.診断.screen_depth),
            ("gf_buf_size", self.診断.gf_buf_size),
        ] {
            if let Some(値) = 値 {
                文.push_str(&format!(" {名前}={値}"));
            }
        }
        if self.診断.画面をログへ {
            文.push_str(" 画面をログへ");
        }
        文
    }
}

const TRIPの参照資料: &[資料] = &[
    資料 {
        名前: "trip.pl",
        経路: "upstream/knuth/trip/trip.pl",
        用途: "専用字体tripのプロパティリスト",
        sha256: "93b38cc794f0c4a462667e25ef34a83552cbcdd62a42b10f739a431166525a79",
    },
    資料 {
        名前: "tripin.log",
        経路: "upstream/knuth/trip/tripin.log",
        用途: "INITEX実行時の参照ログ",
        sha256: "ba01328756a8901d7c38162c9012014e9540322bf0963e105286f2a6ccb494cc",
    },
    資料 {
        名前: "trip.log",
        経路: "upstream/knuth/trip/trip.log",
        用途: "本実行の参照ログ",
        sha256: "61a653523bdccab9fd3f9aa61d170d0198c322c951938327b7daef9b70f26d8b",
    },
    資料 {
        名前: "trip.typ",
        経路: "upstream/knuth/trip/trip.typ",
        用途: "DVIをDVItypeした参照出力",
        sha256: "64efc62b962c592c2973f8c45a78e9e5d473f8b9da53ee53bc275a98041675cc",
    },
    資料 {
        名前: "trip.fot",
        経路: "upstream/knuth/trip/trip.fot",
        用途: "端末出力の参照",
        sha256: "89e275ac12d025c06022e8dd6eb556b765954af2654b39ac2fbd451cf631b370",
    },
    資料 {
        名前: "tripman.tex",
        経路: "upstream/knuth/trip/tripman.tex",
        用途: "手順と許容差分の原典",
        sha256: "a3e47254ad87fc3fdba210d61764c93b021740f56465971f5a41103405add48b",
    },
];

const TRAPの参照資料: &[資料] = &[
    資料 {
        名前: "trap.pl",
        経路: "upstream/knuth/trap/trap.pl",
        用途: "専用字体のプロパティリスト",
        sha256: "bc75c721f9e462ca5716fc729483b07bd377a0bc25e09d2e4187f5bad1abdd4c",
    },
    資料 {
        名前: "trapin.log",
        経路: "upstream/knuth/trap/trapin.log",
        用途: "INIMF実行時の参照ログ",
        sha256: "d1f19ac54cc51e08ec8bc8ab8b3a1a5456bc1606743813a33de85f1a008417cd",
    },
    資料 {
        名前: "trap.log",
        経路: "upstream/knuth/trap/trap.log",
        用途: "本実行の参照ログ",
        sha256: "74cab955c5e59aa61832455ecd858e18a96d87a55b32b0997236a3f654b2ffce",
    },
    資料 {
        名前: "trap.typ",
        経路: "upstream/knuth/trap/trap.typ",
        用途: "GFをGFtypeした参照出力",
        sha256: "70ec360bb63ee34a9f52a62b7e7955854c8ad89696249a3edff45a6387accef9",
    },
    資料 {
        名前: "trap.fot",
        経路: "upstream/knuth/trap/trap.fot",
        用途: "端末出力の参照",
        sha256: "54f3463fe174c65e8bfc98aa6bf571e56e5b0e9d6ed13d232d1cbf888d544a70",
    },
    資料 {
        名前: "trapin.fot",
        経路: "upstream/knuth/trap/trapin.fot",
        用途: "INIMFの端末出力の参照",
        sha256: "b2aad4a50f9d45ec9c1df5d7895270c07fcf830be697afaad5bcadb5d0bffd15",
    },
    資料 {
        名前: "trapman.tex",
        経路: "upstream/knuth/trap/trapman.tex",
        用途: "手順と許容差分の原典",
        sha256: "bd47d25af6cdd0f7e4a342498db978dfba8bbe2e3f470498790c14305bc49925",
    },
];

const TRIPの不一致: &[不一致] = &[不一致 {
    段階: 段階::本実行,
    行: 76,
    桁: 51,
    説明: "未定義または未対応の制御綴です",
}];

const TRAPの不一致: &[不一致] = &[
    不一致 {
        段階: 段階::本実行,
        行: 25,
        桁: 1,
        説明: "未定義のMETAFONT変数です: ÿ",
    },
    不一致 {
        段階: 段階::初期化,
        行: 22,
        桁: 5,
        説明: "METAFONTのbase保存（dump）はD-08の判断待ちです",
    },
];

/// TeX側のTRIP。`mem_min=mem_bot=1`、`mem_top=mem_max=3000`。
pub const トリップ: 互換プロファイル = 互換プロファイル {
    名前: "TRIP",
    対象: 対象::トリップ,
    原典の版: "TRIP Version 3, January 1990 / TeX 3.141592653",
    入力: 資料 {
        名前: "trip.tex",
        経路: "upstream/knuth/trip/trip.tex",
        用途: "テスト入力",
        sha256: "15f15c2ca1470085299056ec89dea5f51e9fe9303ef25581b2f2eaf7809ae97b",
    },
    参照資料: TRIPの参照資料,
    容量: 容量 {
        mem_min: 1,
        mem_bot: Some(1),
        mem_top: 3000,
        mem_max: 3000,
    },
    診断: 診断 {
        error_line: 64,
        half_error_line: 32,
        max_print_line: 72,
        screen_width: None,
        screen_depth: None,
        gf_buf_size: None,
        debugを無効化: false,
        gubedを無効化: false,
        画面をログへ: false,
    },
    最初の不一致: TRIPの不一致,
};

/// METAFONT側のTRAP。`mem_min=0` なので `mem_top=mem_max=3000`。
pub const トラップ: 互換プロファイル = 互換プロファイル {
    名前: "TRAP",
    対象: 対象::トラップ,
    原典の版: "TRAP Version 2, January 1990 / METAFONT 2.71828182",
    入力: 資料 {
        名前: "trap.mf",
        経路: "upstream/knuth/trap/trap.mf",
        用途: "テスト入力",
        sha256: "22b254232d1d2e0ff1789514630efd27796d8efa175e5e48de9d8520efcf130c",
    },
    参照資料: TRAPの参照資料,
    容量: 容量 {
        mem_min: 0,
        mem_bot: None,
        mem_top: 3000,
        mem_max: 3000,
    },
    診断: 診断 {
        error_line: 64,
        half_error_line: 32,
        max_print_line: 72,
        screen_width: Some(100),
        screen_depth: Some(200),
        gf_buf_size: Some(8),
        debugを無効化: true,
        gubedを無効化: true,
        画面をログへ: true,
    },
    最初の不一致: TRAPの不一致,
};

/// 名前（`TRIP`/`TRAP`、大小文字を問わない）からプロファイルを引く。
pub fn 名前で探す(名前: &str) -> Option<&'static 互換プロファイル> {
    match 名前.to_ascii_uppercase().as_str() {
        "TRIP" => Some(&トリップ),
        "TRAP" => Some(&トラップ),
        _ => None,
    }
}
