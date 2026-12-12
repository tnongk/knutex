//! tex.web: scan_toks、macro_call、get_x_token、トークン列入力。
//! 定義・引数は未展開で読み、実行用の取得でのみマクロを展開する。
use crate::{
    エラー,
    処理::{MAX_DIMEN, UNITY, グルー仕様, 次数, 箱種},
    字句::{トークン, 字句器, 文字分類, 種別},
    状態::{
        レジスタ値, レジスタ種, 原始命令, 変換種, 意味, 整数パラメタ, 最終項目種,
        条件区切り種, 条件種, 状態,
    },
    書き出し::{診断, 診断種},
    結果,
};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct 入力片 {
    pub トークン: トークン,
    pub 展開元: Option<usize>,
}
impl 入力片 {
    pub fn 位置(&self) -> usize {
        self.トークン.位置
    }
    fn 群開始(&self) -> bool {
        matches!(self.トークン.種別, 種別::文字(_, 文字分類::群開始))
    }
    fn 群終了(&self) -> bool {
        matches!(self.トークン.種別, 種別::文字(_, 文字分類::群終了))
    }
    fn 引数印(&self) -> bool {
        matches!(self.トークン.種別, 種別::文字(_, 文字分類::引数印))
    }
    fn 引数番号(&self) -> Option<usize> {
        match self.トークン.種別 {
            種別::文字(文字 @ '1'..='9', 文字分類::その他) => {
                Some(文字 as usize - '0' as usize)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum 置換要素 {
    そのまま(入力片),
    引数(usize),
}

/// tex.web のマクロ定義における parameter text の一要素。
/// 列の末尾の end_match は暗黙で、`引数` が match トークンに当たる。
#[derive(Debug, Clone)]
pub enum 区切り要素 {
    トークン(入力片),
    引数(usize),
}

impl 区切り要素 {
    fn トークン片(&self) -> 入力片 {
        match self {
            区切り要素::トークン(片) => 片.clone(),
            _ => unreachable!("引数印より前の区切り列はトークンだけです"),
        }
    }
    fn トークン種別(&self) -> &種別 {
        match self {
            区切り要素::トークン(片) => &片.トークン.種別,
            _ => unreachable!("引数印より前の区切り列はトークンだけです"),
        }
    }
}

#[derive(Debug)]
pub struct マクロ定義 {
    pub 番号: usize,
    pub 名前: String,
    pub 定義位置: 入力片,
    pub 引数数: usize,
    pub 長い: bool,
    /// tex.web の outer_call。外側の制御綴として扱うマクロ。
    pub 外側: bool,
    /// tex.web の parameter text。引数の前後に付く区切りトークンを保つ。
    pub 引数区切り: Vec<区切り要素>,
    pub 本文: Vec<置換要素>,
}

#[derive(Debug)]
pub struct 展開記録 {
    pub 定義番号: usize,
    pub 呼出し: 入力片,
    /// 代入前の由来を保持。代入後の各トークンはこの展開番号を指す。
    pub 実引数: Vec<Vec<入力片>>,
}

pub struct 実行片 {
    pub 入力: 入力片,
    pub 意味: 意味,
}
struct 入力枠 {
    列: Rc<[入力片]>,
    次: usize,
}

/// tex.web の cur_val_level。内部値の種類を原典の順で表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum 内部値水準 {
    整数,
    寸法,
    グルー,
    数式グルー,
    識別,
    トークン,
}

/// tex.web の cur_val。scan_something_internal が返す内部値。
#[derive(Debug, Clone)]
pub enum 内部値 {
    整数(i64),
    寸法(i32),
    グルー { 仕様: グルー仕様, mu: bool },
    /// tex.web の ident_val。凍結字体識別子が指す字体（空字体は None）。
    識別(Option<usize>),
    トークン(Option<Rc<Vec<入力片>>>),
}

impl 内部値 {
    fn 水準(&self) -> 内部値水準 {
        match self {
            内部値::整数(_) => 内部値水準::整数,
            内部値::寸法(_) => 内部値水準::寸法,
            内部値::グルー { mu: false, .. } => 内部値水準::グルー,
            内部値::グルー { mu: true, .. } => 内部値水準::数式グルー,
            内部値::識別(_) => 内部値水準::識別,
            内部値::トークン(_) => 内部値水準::トークン,
        }
    }
}

/// tex.web の the_toks の `<Copy the token list>`。ident_val は凍結字体識別子の
/// 制御綴トークン一つになる。
fn 識別のトークン(表: &状態, 字体: Option<usize>, 位置: usize) -> 入力片 {
    入力片 {
        トークン: トークン {
            種別: 種別::制御綴(表.字体識別名(字体).to_owned()),
            位置,
        },
        展開元: None,
    }
}

/// tex.web の scanner_status。外側の制御綴を許さない走査の文脈を表す。
/// 原典の normal < skipping < defining < matching < aligning < absorbing の
/// うち、移植済みの文脈だけを持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum 走査状態 {
    通常,
    /// 条件分岐の飛ばし読み（pass_text）。
    飛ばし中,
    /// マクロ定義の parameter text と本文（scan_toks）。
    定義中,
    /// マクロ引数の照合（macro_call）。
    引数照合中,
}

pub struct 展開器 {
    字句: 字句器,
    入力列: Vec<入力枠>,
    終端: usize,
    読取回数: usize,
    保存量: usize,
    /// tex.web の scanner_status。
    走査状態: 走査状態,
    /// 展開の入れ子（\expandafter や \csname）の深さ。Rust の再帰を守る。
    展開深さ: usize,
    /// tex.web の cond_ptr。保存スタックとは独立な条件の入れ子。
    条件列: Vec<条件枠>,
    /// em・ex 単位に使う字体の全角幅と x 高さ。字体の読込み時に処理器が登録する。
    字体寸法: Vec<(i64, i64)>,
    /// 列を展開して読むの境界。この深さより外側の入力は読まない。
    列境界: Vec<usize>,
    /// tex.web の read_open。番号0〜15の読み込み流れが開いているか。
    /// 原典は初期状態をすべて closed にする。\openin と \closein はまだ
    /// 移植していないので、ここを開く経路は今はない。
    読み込み流れ: [bool; 16],
    pub 定義記録: Vec<Rc<マクロ定義>>,
    pub 展開記録: Vec<展開記録>,
    /// 走査中の誤り回復（tex.web の error・back_error）で出した診断。
    /// 実行の終わりに処理器の診断へまとめる。
    pub 診断: Vec<診断>,
}

/// tex.web の if_limit。現在の条件で次に許される fi_or_else の上限。
/// 原典の normal < if_code < fi_code < else_code < or_code の順を Ord で表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum 条件限界 {
    通常,
    条件中,
    Fi可,
    Else可,
    Or可,
}

/// tex.web の条件スタックの一項目（if_node_size の二語）。
#[derive(Debug, Clone, Copy)]
struct 条件枠 {
    限界: 条件限界,
    種類: 条件種,
    /// 条件を始めたトークンの入力位置。閉じ忘れの診断に使う。
    位置: usize,
}

/// 展開の入れ子の試作上限。トークン列の深さ上限とは別に、呼出しの再帰を抑える。
const 展開再帰上限: usize = 200;

impl 展開器 {
    pub fn 新規(入力: &str) -> Self {
        Self {
            字句: 字句器::新規(入力),
            入力列: Vec::new(),
            終端: 入力.len(),
            読取回数: 0,
            保存量: 0,
            走査状態: 走査状態::通常,
            展開深さ: 0,
            条件列: Vec::new(),
            字体寸法: Vec::new(),
            列境界: Vec::new(),
            読み込み流れ: [false; 16],
            定義記録: Vec::new(),
            展開記録: Vec::new(),
            診断: Vec::new(),
        }
    }
    /// 読込み済みの字体から em・ex 単位の寸法を引き継ぐ。
    pub fn 字体寸法を引き継ぐ(&mut self, 寸法群: impl IntoIterator<Item = (i32, i32)>) {
        self.字体寸法 = 寸法群
            .into_iter()
            .map(|(全角幅, x高さ)| (i64::from(全角幅), i64::from(x高さ)))
            .collect();
    }
    /// 新しく読み込んだ字体の寸法を登録する。番号は読込み順。
    pub fn 字体寸法を加える(&mut self, 全角幅: i32, x高さ: i32) {
        self.字体寸法.push((i64::from(全角幅), i64::from(x高さ)));
    }
    /// tex.web の read_open[n]:=just_open。\openin が流れを開いたとき呼ぶ。
    pub fn 読み込み流れを開く(&mut self, 番号: u8) {
        if let Some(開) = self.読み込み流れ.get_mut(usize::from(番号)) {
            *開 = true;
        }
    }
    /// tex.web の read_open[n]:=closed。\closein か読み終わりで閉じる。
    pub fn 読み込み流れを閉じる(&mut self, 番号: u8) {
        if let Some(開) = self.読み込み流れ.get_mut(usize::from(番号)) {
            *開 = false;
        }
    }
    /// tex.web の read_open[n]=closed の判定。\ifeof が使う。
    pub fn 読み込み流れは閉じている(&self, 番号: u8) -> bool {
        self.読み込み流れ
            .get(usize::from(番号))
            .is_none_or(|開| !*開)
    }
    /// 形式から読み込んだマクロ定義を引き継ぐ。定義番号は一覧の位置と一致する。
    pub fn 定義を引き継ぐ(&mut self, 定義群: &[Rc<マクロ定義>]) {
        self.定義記録.extend(定義群.iter().cloned());
    }
    pub fn 生を読む(&mut self, 表: &状態) -> 結果<Option<入力片>> {
        Ok(self.生を読む抑制付き(表)?.map(|(片, _)| 片))
    }
    /// tex.web の get_next。抑制印を読んだら次のトークンを返し、
    /// 展開してはならないことを二番目の値で伝える。
    fn 生を読む抑制付き(&mut self, 表: &状態) -> 結果<Option<(入力片, bool)>> {
        loop {
            let Some(片) = self.次の生(表)? else {
                return Ok(None);
            };
            if 片.トークン.種別 != 種別::抑制印 {
                return Ok(Some((片, false)));
            }
            let Some(次) = self.次の生(表)? else {
                return Err(
                    エラー::新規("\\noexpandの後にトークンがありません").位置付き(self.終端)
                );
            };
            // 抑制印が連続する場合は原典と同じく二つ目を relax として消費する。
            if 次.トークン.種別 == 種別::抑制印 {
                continue;
            }
            return Ok(Some((次, true)));
        }
    }
    fn 次の生(&mut self, 表: &状態) -> 結果<Option<入力片>> {
        let 片 = self.次の生の検査前(表)?;
        if let Some(片) = &片 {
            self.外側を検査(片, 表)?;
        }
        Ok(片)
    }
    /// tex.web の check_outer_validity。外側の制御綴を走査の途中で読んだら、
    /// 原典と同じ文脈（定義・引数照合・飛ばし読み）に応じて診断する。
    fn 外側を検査(&self, 片: &入力片, 表: &状態) -> 結果<()> {
        if self.走査状態 == 走査状態::通常 {
            return Ok(());
        }
        let 外側 = matches!(表.解決(&片.トークン.種別), 意味::マクロ(定義) if 定義.外側);
        if !外側 {
            return Ok(());
        }
        let 説明 = match self.走査状態 {
            走査状態::飛ばし中 => {
                "\\ifの飛ばし読み中に\\outerの制御綴が現れました（\\fiがありません）"
            }
            走査状態::定義中 => "定義の走査中に禁止された\\outerの制御綴が現れました",
            走査状態::引数照合中 => {
                "マクロ引数の照合中に禁止された\\outerの制御綴が現れました"
            }
            走査状態::通常 => unreachable!(),
        };
        Err(エラー::新規(説明).位置付き(片.位置()))
    }
    fn 次の生の検査前(&mut self, 表: &状態) -> 結果<Option<入力片>> {
        self.読取回数 += 1;
        if self.読取回数 > 1_000_000 {
            return Err(エラー::新規("トークン読取予算100万を超えました").位置付き(self.終端));
        }
        while let Some(枠) = self.入力列.last_mut() {
            if let Some(片) = 枠.列.get(枠.次) {
                枠.次 += 1;
                return Ok(Some(片.clone()));
            }
            // 列の境界では、外側の入力へ先読みしない。
            if self
                .列境界
                .last()
                .is_some_and(|&境界| self.入力列.len() <= 境界)
            {
                return Ok(None);
            }
            self.入力列.pop();
        }
        Ok(self
            .字句
            .次のトークン(表.文字分類表(), 表.整数(整数パラメタ::行末文字))?
            .map(|トークン| 入力片 {
                トークン,
                展開元: None,
            }))
    }
    pub fn 必ず生を読む(&mut self, 表: &状態) -> 結果<入力片> {
        self.生を読む(表)?
            .ok_or_else(|| エラー::新規("入力が途中で終了しました").位置付き(self.終端))
    }
    pub fn 戻す(&mut self, 片: 入力片) -> 結果<()> {
        self.列を積む(vec![片])
    }
    /// 読み掛けのトークン列をまとめて戻す。列の先頭から再び読まれる。
    pub fn 列を戻す(&mut self, 列: Vec<入力片>) -> 結果<()> {
        self.列を積む(列)
    }
    /// 書き出し本文などの保存済みトークン列を、列を使い切るまで展開して読む。
    /// 列から積んだ枠が尽きたら止まり、外側の入力は読まない。
    pub fn 列を展開して読む(
        &mut self,
        表: &mut 状態,
        列: Vec<入力片>,
    ) -> 結果<Vec<実行片>> {
        if 列.is_empty() {
            return Ok(Vec::new());
        }
        self.列を積む(列)?;
        let 深さ = self.入力列.len();
        self.列境界.push(深さ);
        let 結果 = self.境界まで展開する(表, 深さ);
        self.列境界.pop();
        結果
    }
    fn 境界まで展開する(
        &mut self, 表: &mut 状態, 深さ: usize
    ) -> 結果<Vec<実行片>> {
        let mut 結果 = Vec::new();
        loop {
            self.使い切った枠を片付ける();
            if self.入力列.len() < 深さ {
                return Ok(結果);
            }
            let Some((片, 抑制)) = self.生を読む抑制付き(&*表)? else {
                return Ok(結果);
            };
            if let Some(実行) = self.展開する片(表, 片, 抑制)? {
                結果.push(実行);
            }
        }
    }
    fn 使い切った枠を片付ける(&mut self) {
        while self.入力列.last().is_some_and(|枠| 枠.次 == 枠.列.len()) {
            self.入力列.pop();
        }
    }
    fn 列を積む(&mut self, 列: Vec<入力片>) -> 結果<()> {
        while self.入力列.last().is_some_and(|枠| 枠.次 == 枠.列.len()) {
            self.入力列.pop();
        }
        if 列.is_empty() {
            return Ok(());
        }
        if self.入力列.len() >= 256 {
            return Err(
                エラー::新規("展開入力の深さが試作上限256を超えました").位置付き(列[0].位置())
            );
        }
        self.入力列.push(入力枠 {
            列: 列.into(),
            次: 0,
        });
        Ok(())
    }
    pub fn 展開して読む(&mut self, 表: &mut 状態) -> 結果<Option<実行片>> {
        loop {
            let Some((片, 抑制)) = self.生を読む抑制付き(&*表)? else {
                return Ok(None);
            };
            if let Some(実行) = self.展開する片(表, 片, 抑制)? {
                return Ok(Some(実行));
            }
        }
    }
    pub fn 必ず展開して読む(&mut self, 表: &mut 状態) -> 結果<実行片> {
        self.展開して読む(表)?
            .ok_or_else(|| エラー::新規("入力が途中で終了しました").位置付き(self.終端))
    }
    /// tex.web の x_token。展開可能なトークンなら展開し、そうでなければ
    /// 実行片として返す。展開した場合は None を返し、呼び出し側が読み直す。
    fn 展開する片(
        &mut self,
        表: &mut 状態,
        片: 入力片,
        抑制: bool,
    ) -> 結果<Option<実行片>> {
        let 位置 = 片.位置();
        self.展開深さ += 1;
        if self.展開深さ > 展開再帰上限 {
            self.展開深さ -= 1;
            return Err(エラー::新規(
                format!("展開の再帰が試作上限{展開再帰上限}を超えました"),
            )
            .位置付き(位置));
        }
        let 結果 = self.展開する片の本体(表, 片, 抑制);
        self.展開深さ -= 1;
        結果
    }
    fn 展開する片の本体(
        &mut self,
        表: &mut 状態,
        片: 入力片,
        抑制: bool,
    ) -> 結果<Option<実行片>> {
        let 意味 = 表.解決(&片.トークン.種別);
        if 抑制 {
            let 意味 = if 展開可能(&意味) {
                意味::原始(原始命令::空操作)
            } else {
                意味
            };
            return Ok(Some(実行片 {
                入力: 片, 意味
            }));
        }
        match 意味 {
            意味::マクロ(定義) => {
                self.呼び出す(&*表, 片, &定義)?;
                Ok(None)
            }
            意味::原始(原始命令::展開後) => {
                self.展開後(表)?;
                Ok(None)
            }
            意味::原始(原始命令::展開抑制) => {
                self.展開を抑制(&*表)?;
                Ok(None)
            }
            意味::原始(原始命令::制綴名) => {
                self.制綴名を作る(表, 片.位置())?;
                Ok(None)
            }
            意味::原始(原始命令::展開値) => {
                self.展開値を積む(表, 片.位置())?;
                Ok(None)
            }
            意味::原始(原始命令::変換(種)) => {
                self.変換を積む(表, 種, 片.位置())?;
                Ok(None)
            }
            意味::原始(原始命令::条件(種)) => {
                self.条件を処理する(表, 種, 片.位置())?;
                Ok(None)
            }
            意味::原始(原始命令::条件区切り(種)) => {
                self.条件区切りを処理する(表, 種, 片)?;
                Ok(None)
            }
            _ => Ok(Some(実行片 {
                入力: 片, 意味
            })),
        }
    }
    /// tex.web の expand を一回分。展開後以外の場面でも使う。
    fn 一度展開する(&mut self, 表: &mut 状態, 片: 入力片) -> 結果<()> {
        if let Some(実行) = self.展開する片(表, 片, false)? {
            self.列を積む(vec![実行.入力])?;
        }
        Ok(())
    }
    /// tex.web の expand_after。次のトークンを先に展開し、その結果を
    /// 最初のトークンの後ろへ置く。
    fn 展開後(&mut self, 表: &mut 状態) -> 結果<()> {
        let 最初 = self.必ず生を読む(&*表)?;
        let 次 = self.必ず生を読む(&*表)?;
        self.一度展開する(表, 次)?;
        self.列を積む(vec![最初])
    }
    /// tex.web の no_expand。次の制御綴の前に抑制印を挿す。
    fn 展開を抑制(&mut self, 表: &状態) -> 結果<()> {
        let 片 = self.必ず生を読む(表)?;
        if matches!(片.トークン.種別, 種別::制御綴(_)) {
            let 印 = 入力片 {
                トークン: トークン {
                    種別: 種別::抑制印,
                    位置: 片.位置(),
                },
                展開元: 片.展開元,
            };
            self.列を積む(vec![印, 片])
        } else {
            self.列を積む(vec![片])
        }
    }
    /// tex.web の cs_name。\endcsname までを展開して名前を集め、
    /// 未定義なら relax として局所に定義し、制御綴トークンを戻す。
    fn 制綴名を作る(&mut self, 表: &mut 状態, 位置: usize) -> 結果<()> {
        let mut 名前 = String::new();
        loop {
            let Some(実行) = self.展開して読む(表)? else {
                return Err(
                    エラー::新規("\\csnameに対応する\\endcsnameがありません").位置付き(位置)
                );
            };
            let 位置_ = 実行.入力.位置();
            if matches!(実行.意味, 意味::未定義) {
                return Err(未定義エラー(&実行.入力));
            }
            match &実行.入力.トークン.種別 {
                _ if matches!(実行.意味, 意味::原始(原始命令::制綴名終)) => break,
                種別::制御綴(名前_) => {
                    return Err(エラー::新規(
                        format!("Missing \\endcsname inserted: \\{名前_}"),
                    )
                    .位置付き(位置_));
                }
                種別::文字(文字, _) => 名前.push(*文字),
                種別::空白 => 名前.push(' '),
                種別::抑制印 => unreachable!("抑制印は生の取得で消費されます"),
            }
        }
        if !表.定義表.contains_key(&名前) {
            表.定義する(名前.clone(), 意味::原始(原始命令::空操作), false);
        }
        self.列を積む(vec![入力片 {
            トークン: トークン {
                種別: 種別::制御綴(名前),
                位置,
            },
            展開元: None,
        }])
    }

    // ---- 条件分岐（tex.web §28 の conditional・pass_text）----

    /// tex.web の conditional。条件を評価し、偽なら対応する \else か \fi まで飛ばす。
    /// 真なら \else か \fi を待つ状態にする。
    fn 条件を処理する(
        &mut self, 表: &mut 状態, 種: 条件種, 位置: usize
    ) -> 結果<()> {
        // <Push the condition stack>
        self.条件列.push(条件枠 {
            限界: 条件限界::条件中,
            種類: 種,
            位置,
        });
        let 枠 = self.条件列.len() - 1;
        if 種 == 条件種::場合分け {
            return self.場合分けを選ぶ(表, 枠, 位置);
        }
        if self.条件を評価する(表, 種, 位置)? {
            self.条件限界を変える(枠, 条件限界::Else可)?;
            return Ok(());
        }
        // <Skip to \else or \fi, then goto common_ending>
        loop {
            let 区切り = self.本文を飛ばす(表)?;
            if self.条件列.len() == 枠 + 1 {
                if 区切り != 条件区切り種::Or {
                    return self.条件の共通終端(枠, 区切り);
                }
                return Err(エラー::新規("Extra \\or").位置付き(位置));
            } else if 区切り == 条件区切り種::Fi {
                self.条件列.pop();
            }
        }
    }

    /// tex.web の change_if_limit。条件スタックの枠の上限を変える。
    fn 条件限界を変える(&mut self, 枠: usize, 限界: 条件限界) -> 結果<()> {
        let 対象 = self
            .条件列
            .get_mut(枠)
            .ok_or_else(|| エラー::新規("対応する条件分岐がありません"))?;
        対象.限界 = 限界;
        Ok(())
    }

    /// tex.web の common_ending。\fi なら条件を閉じ、それ以外は \fi を待つ。
    fn 条件の共通終端(&mut self, 枠: usize, 区切り: 条件区切り種) -> 結果<()> {
        if 区切り == 条件区切り種::Fi {
            self.条件列.pop();
            Ok(())
        } else {
            self.条件限界を変える(枠, 条件限界::Fi可)
        }
    }

    /// 走査状態を変えて本体を実行し、終わったら元へ戻す。
    fn 走査状態を変えて<T>(
        &mut self,
        状態: 走査状態,
        f: impl FnOnce(&mut Self) -> 結果<T>,
    ) -> 結果<T> {
        let 前 = self.走査状態;
        self.走査状態 = 状態;
        let 結果 = f(self);
        self.走査状態 = 前;
        結果
    }

    /// tex.web の pass_text。現在の入れ子の次の \or・\else・\fi までを
    /// 展開せずに飛ばし、見つけた区切りを返す。
    fn 本文を飛ばす(&mut self, 表: &mut 状態) -> 結果<条件区切り種> {
        self.走査状態を変えて(走査状態::飛ばし中, |自分| 自分.本文を飛ばす本体(表))
    }

    fn 本文を飛ばす本体(&mut self, 表: &mut 状態) -> 結果<条件区切り種> {
        let mut 深さ = 0_usize;
        loop {
            let Some(片) = self.生を読む(&*表)? else {
                let (位置, 種類) = self
                    .条件列
                    .last()
                    .map(|枠| (枠.位置, 枠.種類))
                    .unwrap_or((self.終端, 条件種::真));
                return Err(エラー::新規(format!(
                    "\\{}が閉じられていません（\\fiがありません）",
                    条件の名前(種類)
                ))
                .位置付き(位置));
            };
            match 表.解決(&片.トークン.種別) {
                意味::原始(原始命令::条件区切り(区切り)) => {
                    if 深さ == 0 {
                        return Ok(区切り);
                    }
                    if 区切り == 条件区切り種::Fi {
                        深さ -= 1;
                    }
                }
                意味::原始(原始命令::条件(_)) => 深さ += 1,
                _ => {}
            }
        }
    }

    /// tex.web の \ifcase の処理。n 番目の枝の手前まで飛ばす。
    fn 場合分けを選ぶ(&mut self, 表: &mut 状態, 枠: usize, 位置: usize) -> 結果<()> {
        let mut n = self.条件の整数を読む(表, 位置)?;
        while n != 0 {
            let 区切り = self.本文を飛ばす(表)?;
            if self.条件列.len() == 枠 + 1 {
                if 区切り == 条件区切り種::Or {
                    n -= 1;
                } else {
                    return self.条件の共通終端(枠, 区切り);
                }
            } else if 区切り == 条件区切り種::Fi {
                self.条件列.pop();
            }
        }
        self.条件限界を変える(枠, 条件限界::Or可)
    }

    /// tex.web の expand が \fi・\or・\else を読んだときの処理。
    /// 対応する条件がなければ診断し、あれば \fi まで飛ばして閉じる。
    fn 条件区切りを処理する(
        &mut self,
        表: &mut 状態,
        区切り: 条件区切り種,
        片: 入力片,
    ) -> 結果<()> {
        let 限界 = self
            .条件列
            .last()
            .map(|枠| 枠.限界)
            .unwrap_or(条件限界::通常);
        let 要求 = match 区切り {
            条件区切り種::Fi => 条件限界::Fi可,
            条件区切り種::Else => 条件限界::Else可,
            条件区切り種::Or => 条件限界::Or可,
        };
        if 要求 > 限界 {
            if 限界 == 条件限界::条件中 {
                // insert_relax: 条件が未評価のまま \else 等が来たら、
                // relax を挟んでトークンを読み直させる。
                let 位置 = 片.位置();
                self.列を積む(vec![
                    入力片 {
                        トークン: トークン {
                            種別: 種別::制御綴("relax".into()),
                            位置,
                        },
                        展開元: None,
                    },
                    片,
                ])?;
                return Ok(());
            }
            let 名前 = match 区切り {
                条件区切り種::Fi => "fi",
                条件区切り種::Or => "or",
                条件区切り種::Else => "else",
            };
            return Err(エラー::新規(format!("Extra \\{名前}")).位置付き(片.位置()));
        }
        let mut 区切り = 区切り;
        while 区切り != 条件区切り種::Fi {
            区切り = self.本文を飛ばす(表)?;
        }
        self.条件列.pop();
        Ok(())
    }

    /// tex.web の条件判定。b の値を返す。\ifcase は場合分けを選ぶで扱う。
    fn 条件を評価する(
        &mut self, 表: &mut 状態, 種: 条件種, 位置: usize
    ) -> 結果<bool> {
        Ok(match 種 {
            条件種::真 => true,
            条件種::偽 => false,
            条件種::文字 | 条件種::分類 => {
                let 左 = self.文字か分類を取る(表)?;
                let 右 = self.文字か分類を取る(表)?;
                if 種 == 条件種::文字 {
                    左.1 == 右.1
                } else {
                    左.0 == 右.0
                }
            }
            条件種::整数 => {
                let 左 = self.条件の整数を読む(表, 位置)?;
                let 関係 = self.関係を読む(表)?;
                let 右 = self.条件の整数を読む(表, 位置)?;
                関係で比べる(左, 関係, 右)
            }
            条件種::寸法 => {
                let 左 = self.条件の寸法を読む(表)?;
                let 関係 = self.関係を読む(表)?;
                let 右 = self.条件の寸法を読む(表)?;
                関係で比べる(左, 関係, 右)
            }
            条件種::奇数 => self.条件の整数を読む(表, 位置)? % 2 != 0,
            条件種::縦モード => 表.モード().縦か(),
            条件種::横モード => 表.モード().横か(),
            条件種::数式モード => 表.モード().数式か(),
            条件種::内部 => 表.モード().内部か(),
            条件種::終端 => {
                // scan_four_bit_int の後、read_open[cur_val]=closed を調べる。
                let 番号 = self.四ビット整数を読む(表, 位置)?;
                self.読み込み流れは閉じている(番号)
            }
            条件種::同一 => self.同一判定(表)?,
            条件種::場合分け => unreachable!("場合分けは場合分けを選ぶで扱います"),
            条件種::空箱 | 条件種::横箱 | 条件種::縦箱 => {
                let 番号 = self.八ビット整数を読む(表, 位置)?;
                let 箱 = 表.箱(番号);
                match 種 {
                    条件種::空箱 => 箱.is_none(),
                    条件種::横箱 => 箱.is_some_and(|箱| 箱.種 == 箱種::横),
                    _ => 箱.is_some_and(|箱| 箱.種 == 箱種::縦),
                }
            }
        })
    }

    /// 条件の関係記号 <・=・> を読む（tex.web の non-blank non-call の後）。
    fn 関係を読む(&mut self, 表: &mut 状態) -> 結果<char> {
        let 片 = self.空白を飛ばす(表)?;
        match 片.意味 {
            意味::文字(記号 @ ('<' | '=' | '>'), 文字分類::その他) => Ok(記号),
            _ => Err(エラー::新規("条件の比較には <, =, > のいずれかが必要です")
                .位置付き(片.入力.位置())),
        }
    }

    /// tex.web の scan_int に続く空白の消費まで行う条件用の整数読み。
    fn 条件の整数を読む(&mut self, 表: &mut 状態, 位置: usize) -> 結果<i64> {
        let 値 = self.整数を読む(表, 位置)?;
        self.任意の空白を飛ばす(表)?;
        Ok(値)
    }

    /// tex.web の scan_normal_dimen に続く空白の消費まで行う条件用の寸法読み。
    fn 条件の寸法を読む(&mut self, 表: &mut 状態) -> 結果<i64> {
        let (値, _) = self.寸法を読む(表, false)?;
        self.任意の空白を飛ばす(表)?;
        Ok(i64::from(値))
    }

    /// scan_int・scan_dimen の末尾の「任意の空白一つ」を消費する。
    fn 任意の空白を飛ばす(&mut self, 表: &mut 状態) -> 結果<()> {
        if let Some(片) = self.展開して読む(表)?
            && !matches!(片.意味, 意味::空白)
        {
            self.戻す(片.入力)?;
        }
        Ok(())
    }

    /// tex.web の get_x_token_or_active_char を経た (cur_cmd, cur_chr) に相当する。
    /// 文字でないトークンは原典どおり (relax, 256) にまとめる。
    fn 文字か分類を取る(&mut self, 表: &mut 状態) -> 結果<(i32, i32)> {
        Ok(match self.必ず展開して読む(表)?.意味 {
            意味::文字(文字, 分類) => (i32::from(分類.番号()), 文字 as i32),
            意味::空白 => (i32::from(文字分類::空白.番号()), ' ' as i32),
            意味::原始(原始命令::空操作) => (0, 0),
            _ => (0, 256),
        })
    }

    /// tex.web の \ifx。両辺を未展開で読み、意味を比べる。
    fn 同一判定(&mut self, 表: &mut 状態) -> 結果<bool> {
        let 左 = self.必ず生を読む(&*表)?;
        let 右 = self.必ず生を読む(&*表)?;
        Ok(同じ意味か(
            &表.解決(&左.トークン.種別),
            &表.解決(&右.トークン.種別),
        ))
    }

    // ---- 数値・寸法の走査（tex.web の scan_int・scan_dimen）----

    /// tex.web の get_next を空白の間だけ進める。
    fn 空白を飛ばす(&mut self, 表: &mut 状態) -> 結果<実行片> {
        loop {
            let 片 = self.必ず展開して読む(表)?;
            if !matches!(片.意味, 意味::空白) {
                return Ok(片);
            }
        }
    }

    /// tex.web の scan_keyword。一致しなければ読んだトークンを戻す。
    /// 原典と同じく、大文字はキーワードの小文字に一致し、まだ何も
    /// 一致していない間の空白は読み捨てる。
    pub fn キーワード(&mut self, 表: &mut 状態, 語: &str) -> 結果<bool> {
        let mut 一致した: Vec<入力片> = Vec::new();
        for 期待 in 語.chars() {
            let 片 = loop {
                let Some(片) = self.展開して読む(表)? else {
                    if !一致した.is_empty() {
                        self.列を戻す(一致した)?;
                    }
                    return Ok(false);
                };
                if matches!(片.意味, 意味::空白) && 一致した.is_empty() {
                    continue;
                }
                break 片;
            };
            let 一致 = matches!(
                片.意味,
                意味::文字(文字, _)
                    if 文字 == 期待
                        || (期待.is_ascii_lowercase()
                            && 文字 == 期待.to_ascii_uppercase())
            );
            if 一致 {
                一致した.push(片.入力);
            } else {
                // 原典は不一致のトークンを戻してから、一致した前置きを戻す。
                self.戻す(片.入力)?;
                if !一致した.is_empty() {
                    self.列を戻す(一致した)?;
                }
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// tex.web の scan_int の部分集合。符号・10進・8進（`'`）・16進（`"`）・
    /// `\x` の文字定数・内部値。
    pub fn 整数を読む(&mut self, 表: &mut 状態, _位置: usize) -> 結果<i64> {
        let mut 片 = self.空白を飛ばす(表)?;
        let mut 負 = false;
        loop {
            match 片.意味 {
                意味::文字('+', 文字分類::その他) => {}
                意味::文字('-', 文字分類::その他) => 負 = !負,
                _ => break,
            }
            片 = self.空白を飛ばす(表)?;
        }
        if matches!(片.意味, 意味::文字('`', 文字分類::その他)) {
            return self.文字定数を読む(表, 負);
        }
        let mut 値 = if 内部の意味か(&片.意味) {
            match self.内部値を読む(表, 内部値水準::整数, 片)? {
                内部値::整数(値) => 値,
                _ => unreachable!("整数水準へ変換済みです"),
            }
        } else {
            // tex.web の <Scan a numeric constant>: `'` は8進、`"` は16進。
            let mut 基数 = 10_u32;
            if matches!(片.意味, 意味::文字('\'', 文字分類::その他)) {
                基数 = 8;
            } else if matches!(片.意味, 意味::文字('"', 文字分類::その他)) {
                基数 = 16;
            }
            if 基数 != 10 {
                // 原典は基数の印を読んだ後に次のトークンを読む。
                if let Some(次) = self.展開して読む(表)? {
                    片 = 次;
                }
            }
            let mut 桁数 = 0;
            let mut 値 = 0_i64;
            loop {
                let 数字 = match 片.意味 {
                    意味::文字(文字, 文字分類::その他) if 文字.is_ascii_digit() => {
                        Some(u32::from(文字 as u8 - b'0'))
                    }
                    // 16進の A〜F は英字でもその他の文字でもよい（tex.web の
                    // A_token と other_A_token）。小文字は数字に数えない。
                    意味::文字(文字, 文字分類::英字 | 文字分類::その他)
                        if 基数 == 16 && ('A'..='F').contains(&文字) =>
                    {
                        Some(文字 as u32 - 'A' as u32 + 10)
                    }
                    _ => None,
                };
                let Some(数字) = 数字.filter(|数字| *数字 < 基数) else {
                    // 原典は数字が続く間だけ読み、非数字は戻す（空白は読み捨てる）。
                    // ただし数が一つも無かったときは back_error が空白も戻す。
                    if 桁数 == 0 || !matches!(片.意味, 意味::空白) {
                        self.戻す(片.入力)?;
                    }
                    break;
                };
                値 = 値
                    .saturating_mul(i64::from(基数))
                    .saturating_add(i64::from(数字));
                桁数 += 1;
                let Some(次) = self.展開して読む(表)? else {
                    break;
                };
                片 = 次;
            }
            if 桁数 == 0 {
                // tex.web の <Express astonishment that no number was here>。
                // 原典は「Missing number, treated as zero」を出し、読み過ぎた
                // トークンを戻して 0 で続行する（back_error）。
                self.診断.push(診断 {
                    種: 診断種::誤り,
                    内容: "Missing number, treated as zero（数値が無いので0を挿入します）"
                        .to_owned(),
                    改行: true,
                });
                return Ok(0);
            }
            値
        };
        if 負 {
            値 = -値;
        }
        Ok(値)
    }

    /// tex.web の scan_eight_bit_int。レジスタ番号などを読む。
    /// 範囲外は「Bad register code」を出して0に直し、続行する。
    pub fn 八ビット整数を読む(&mut self, 表: &mut 状態, 位置: usize) -> 結果<u8> {
        let 値 = self.整数を読む(表, 位置)?;
        if !(0..=255).contains(&値) {
            self.診断.push(診断 {
                種: 診断種::誤り,
                内容: format!(
                    "Bad register code（レジスタ番号は0から255までです: {値}。0に直します）"
                ),
                改行: true,
            });
            return Ok(0);
        }
        Ok(値 as u8)
    }

    /// tex.web の scan_four_bit_int。\ifeof の流れ番号などを読む。
    pub fn 四ビット整数を読む(&mut self, 表: &mut 状態, 位置: usize) -> 結果<u8> {
        let 値 = self.整数を読む(表, 位置)?;
        if !(0..=15).contains(&値) {
            return Err(エラー::新規(format!("0から15までの番号が必要です: {値}")).位置付き(位置));
        }
        Ok(値 as u8)
    }

    /// tex.web の scan_something_internal の部分集合。内部値の種類を
    /// `最大` までに落として返す。
    pub fn 内部値を読む(
        &mut self,
        表: &mut 状態,
        最大: 内部値水準,
        片: 実行片,
    ) -> 結果<内部値> {
        let 位置 = 片.入力.位置();
        // tex.web の <Fetch a token list or font identifier, provided that
        // level=tok_val>。字体関連の命令は \the の水準が tok_val のときだけ
        // 凍結字体識別子（ident_val）になる。
        if 最大 == 内部値水準::トークン
            && matches!(
                &片.意味,
                意味::原始(
                    原始命令::字体定義 | 原始命令::空字体選択 | 原始命令::数式フォント代入(_)
                )
            )
        {
            return Ok(match 片.意味 {
                意味::原始(原始命令::字体定義) => 内部値::識別(表.字体()),
                意味::原始(原始命令::空字体選択) => 内部値::識別(None),
                意味::原始(原始命令::数式フォント代入(大きさ種)) => {
                    // def_family: scan_four_bit_int; f:=equiv(m+cur_val)。
                    let 族 = self.四ビット整数を読む(表, 位置)?;
                    内部値::識別(表.数式フォント(族, 大きさ種.番号()))
                }
                _ => unreachable!("字体関連の命令だけを扱います"),
            });
        }
        let mut 値 = match 片.意味 {
            意味::原始(原始命令::整数代入(パラメタ)) => {
                内部値::整数(i64::from(表.整数(パラメタ)))
            }
            意味::原始(原始命令::寸法代入(パラメタ)) => {
                内部値::寸法(表.寸法(パラメタ))
            }
            意味::原始(原始命令::グルー代入(パラメタ)) => 内部値::グルー {
                仕様: 表.グルー(パラメタ),
                mu: false,
            },
            意味::原始(原始命令::数式グルー代入(パラメタ)) => {
                内部値::グルー {
                    仕様: 表.グルー(パラメタ),
                    mu: true,
                }
            }
            意味::原始(原始命令::レジスタ(種)) => {
                let 番号 = self.八ビット整数を読む(表, 位置)?;
                self.レジスタの内部値(表, 種, 番号, 最大, 位置)?
            }
            意味::原始(原始命令::トークン列表代入(パラメタ)) => {
                if 最大 != 内部値水準::トークン {
                    return Err(エラー::新規(
                        "トークン列表パラメータは\\theの後でのみ使えます",
                    )
                    .位置付き(位置));
                }
                内部値::トークン(表.トークン列表(パラメタ))
            }
            意味::原始(原始命令::レジスタ代入(種, 番号)) => {
                self.レジスタの内部値(表, 種, 番号, 最大, 位置)?
            }
            意味::原始(原始命令::箱寸法(種)) => {
                let 番号 = self.八ビット整数を読む(表, 位置)?;
                内部値::寸法(表.箱寸法(番号, 種))
            }
            // tex.web の <Fetch a character code from some table>。
            意味::原始(原始命令::文字分類代入) => {
                let 文字 = self.八ビット整数を読む(表, 位置)?;
                内部値::整数(i64::from(
                    表.文字分類(char::from(文字)).番号(),
                ))
            }
            意味::原始(原始命令::数式コード代入) => {
                let 文字 = self.八ビット整数を読む(表, 位置)?;
                内部値::整数(i64::from(表.数式コード(文字)))
            }
            意味::原始(原始命令::区切りコード代入) => {
                let 文字 = self.八ビット整数を読む(表, 位置)?;
                内部値::整数(i64::from(表.区切りコード(文字)))
            }
            意味::原始(原始命令::小文字コード代入) => {
                let 文字 = self.八ビット整数を読む(表, 位置)?;
                内部値::整数(i64::from(表.小文字コード(文字)))
            }
            // tex.web の char_given・math_given: scanned_result(cur_chr)(int_val)。
            意味::原始(原始命令::数式文字指定(コード)) => {
                内部値::整数(i64::from(コード))
            }
            意味::原始(原始命令::文字指定(コード)) => 内部値::整数(i64::from(コード)),
            // tex.web の <Fetch an item in the current node, if appropriate> のうち、
            // 現在のリストの末尾を要しないもの。
            意味::原始(原始命令::最終項目(最終項目種::不満度)) => {
                内部値::整数(i64::from(表.最終不満度()))
            }
            意味::原始(原始命令::最終項目(最終項目種::入力行番号)) => {
                内部値::整数(self.字句.現在行())
            }
            // tex.web の <Fetch something on the page_so_far>。
            意味::原始(原始命令::ページ寸法(番号)) => 内部値::寸法(表.ページ値を読む(番号)),
            _ => return Err(エラー::新規("数値が必要です").位置付き(位置)),
        };
        while 値.水準() > 最大 {
            match 値 {
                内部値::グルー { 仕様, mu } => {
                    if mu {
                        return Err(エラー::新規(
                            "非互換のグルー単位です（mu と pt を混ぜました）",
                        )
                        .位置付き(位置));
                    }
                    値 = 内部値::寸法(仕様.幅);
                }
                内部値::寸法(v) => 値 = 内部値::整数(i64::from(v)),
                _ => unreachable!("下位水準への変換はグルーと寸法だけです"),
            }
        }
        Ok(値)
    }

    /// レジスタ番号から内部値を取る。トークン列は `\the` の文脈だけ。
    fn レジスタの内部値(
        &self,
        表: &状態,
        種: レジスタ種,
        番号: u8,
        最大: 内部値水準,
        位置: usize,
    ) -> 結果<内部値> {
        Ok(match 表.レジスタ(種, 番号) {
            レジスタ値::整数(v) => 内部値::整数(i64::from(v)),
            レジスタ値::寸法(v) => 内部値::寸法(v),
            レジスタ値::グルー(v) => 内部値::グルー {
                仕様: v,
                mu: 種 == レジスタ種::数式グルー,
            },
            レジスタ値::トークン(v) => {
                if 最大 != 内部値水準::トークン {
                    return Err(エラー::新規("トークンレジスタは\\theの後でのみ使えます")
                        .位置付き(位置));
                }
                内部値::トークン(v)
            }
            レジスタ値::箱(_) => {
                return Err(エラー::新規("箱レジスタは数値として使えません").位置付き(位置));
            }
        })
    }

    /// tex.web の the_toks。`\the` の後の内部値をトークン列へ変えて積む。
    fn 展開値を積む(&mut self, 表: &mut 状態, 位置: usize) -> 結果<()> {
        let 片 = self.空白を飛ばす(表)?;
        let 内部位置 = 片.入力.位置();
        let 値 = self.内部値を読む(表, 内部値水準::トークン, 片)?;
        match 値 {
            内部値::トークン(None) => Ok(()),
            内部値::トークン(Some(列)) => self.列を積む(列.as_ref().clone()),
            内部値::整数(v) => {
                let 文 = v.to_string();
                self.文字列を積む(&文, 内部位置)
            }
            内部値::寸法(v) => {
                let 文 = format!("{}pt", 印刷寸法(v));
                self.文字列を積む(&文, 内部位置)
            }
            内部値::グルー { 仕様, mu } => {
                let 単位 = if mu { "mu" } else { "pt" };
                let 文 = 印刷グルー(仕様, 単位);
                self.文字列を積む(&文, 内部位置)
            }
            内部値::識別(字体) => {
                let 片 = 識別のトークン(表, 字体, 内部位置);
                self.列を積む(vec![片])
            }
        }
        .map_err(|失敗| 失敗.位置付き(位置))
    }

    /// tex.web の conv_toks のうち \string。次のトークンを展開せずに読み、
    /// 制御綴は sprint_cs（退避文字と名前。空名は \csname\endcsname）、
    /// 文字は print_char の形で文字列にする。原典は scanner_status を
    /// 一時的に normal にするので、\outer の制御綴も読める。
    fn 変換を積む(&mut self, 表: &mut 状態, 種: 変換種, 位置: usize) -> 結果<()> {
        match 種 {
            変換種::文字列 => {
                let 保存 = self.走査状態;
                self.走査状態 = 走査状態::通常;
                let 片 = self.必ず生を読む(&*表);
                self.走査状態 = 保存;
                let 片 = 片?;
                let 退避 = 表.整数(整数パラメタ::退避文字);
                // conv_toks は selector=new_string で組むので、print_char は
                // newlinechar を改行に変えない。文字はそのまま入れる。
                let mut 文 = String::new();
                let 制御綴を足す = |文: &mut String, 名前: &str| {
                    if (0..=255).contains(&退避) {
                        文.push(char::from(退避 as u8));
                    }
                    文.push_str(名前);
                };
                match &片.トークン.種別 {
                    種別::制御綴(名前) if 名前.is_empty() => {
                        制御綴を足す(&mut 文, "csname");
                        制御綴を足す(&mut 文, "endcsname");
                    }
                    種別::制御綴(名前) => 制御綴を足す(&mut 文, 名前),
                    種別::文字(文字, _) => 文.push(*文字),
                    種別::空白 => 文.push(' '),
                    種別::抑制印 => unreachable!("抑制印は生の取得で消費されます"),
                }
                self.文字列を積む(&文, 片.位置())
                    .map_err(|失敗| 失敗.位置付き(位置))
            }
        }
    }

    /// tex.web の the_toks が作る表示文字列。\showthe 用に、内部値を
    /// 原典の print_int・print_scaled・print_spec・token_show と同じ形にする。
    pub fn 表示用内部値を読む(&mut self, 表: &mut 状態) -> 結果<String> {
        let 片 = self.空白を飛ばす(表)?;
        let 内部位置 = 片.入力.位置();
        let 値 = self.内部値を読む(表, 内部値水準::トークン, 片)?;
        Ok(match 値 {
            内部値::トークン(None) => String::new(),
            内部値::トークン(Some(列)) => トークン列を文字列へ(表, &列),
            内部値::整数(v) => v.to_string(),
            内部値::寸法(v) => format!("{}pt", 印刷寸法(v)),
            内部値::グルー { 仕様, mu } => {
                印刷グルー(仕様, if mu { "mu" } else { "pt" })
            }
            内部値::識別(字体) => {
                let 片 = 識別のトークン(表, 字体, 内部位置);
                トークン列を文字列へ(表, std::slice::from_ref(&片))
            }
        })
    }

    /// 原典の str_toks。文字列を「空白は spacer、他は other_char」の
    /// トークン列にして入力へ積む。
    fn 文字列を積む(&mut self, 文: &str, 位置: usize) -> 結果<()> {
        let 列 = 文
            .chars()
            .map(|文字| 入力片 {
                トークン: トークン {
                    種別: if 文字 == ' ' {
                        種別::空白
                    } else {
                        種別::文字(文字, 文字分類::その他)
                    },
                    位置,
                },
                展開元: None,
            })
            .collect();
        self.列を積む(列)
    }

    /// 原典の scan_int の alphabetic constant（`` `\x ``）を読む。
    fn 文字定数を読む(&mut self, 表: &mut 状態, 負: bool) -> 結果<i64> {
        let 片 = self.必ず生を読む(&*表)?;
        let 値 = match &片.トークン.種別 {
            種別::文字(文字, _) => *文字 as u32,
            種別::空白 => ' ' as u32,
            種別::制御綴(名前) => {
                let mut 文字 = 名前.chars();
                match (文字.next(), 文字.next()) {
                    (Some(文字), None) => 文字 as u32,
                    _ => {
                        return Err(エラー::新規("`の後には1文字の制御綴か文字が必要です")
                            .位置付き(片.位置()));
                    }
                }
            }
            種別::抑制印 => unreachable!("抑制印は生の取得で消費されます"),
        };
        if let Some(次) = self.展開して読む(表)?
            && !matches!(次.意味, 意味::空白)
        {
            self.戻す(次.入力)?;
        }
        let 値 = i64::from(値);
        Ok(if 負 { -値 } else { 値 })
    }

    /// tex.web の scan_dimen。単位まで読み、scaled 値と無限次数を返す。
    pub fn 寸法を読む(&mut self, 表: &mut 状態, 無限: bool) -> 結果<(i32, 次数)> {
        self.寸法を読む種(表, 無限, false)
    }

    /// mu 単位を許す scan_dimen。
    pub fn 寸法を読む種(
        &mut self,
        表: &mut 状態,
        無限: bool,
        mu: bool,
    ) -> 結果<(i32, 次数)> {
        let mut 負 = false;
        let 先頭 = loop {
            let 片 = self.空白を飛ばす(表)?;
            match 片.意味 {
                意味::文字('+', _) => {}
                意味::文字('-', _) => 負 = !負,
                _ => break 片,
            }
        };
        let (整数, 小数) = if 内部の意味か(&先頭.意味) {
            let 最大 = if mu {
                内部値水準::数式グルー
            } else {
                内部値水準::寸法
            };
            match self.内部値を読む(表, 最大, 先頭)? {
                内部値::寸法(値) => {
                    return Ok((if 負 { -値 } else { 値 }, 次数::通常));
                }
                内部値::整数(値) => (値, 0),
                内部値::グルー { .. } => unreachable!("寸法水準へ変換済みです"),
                内部値::トークン(_) => unreachable!("トークンは寸法水準へ変換できません"),
                内部値::識別(_) => unreachable!("識別はトークン水準でだけ返ります"),
            }
        } else {
            self.戻す(先頭.入力)?;
            let (整数, 桁数, 十進) = self.整数部を読む(表)?;
            let mut 小数 = 0;
            if 十進 {
                let 片 = self.展開して読む(表)?;
                match 片 {
                    // tex.web の scan_dimen は大陸式の小数点 `,` も `.` として読む。
                    Some(片) if matches!(片.意味, 意味::文字('.' | ',', _)) => {
                        小数 = self.小数部を読む(表)?
                    }
                    Some(片) => {
                        if 桁数 == 0 {
                            return Err(エラー::新規("数値が必要です"));
                        }
                        self.戻す(片.入力)?;
                    }
                    None if 桁数 == 0 => return Err(エラー::新規("数値が必要です")),
                    None => {}
                }
            }
            (整数, 小数)
        };
        let (値, 次数) = self.単位を読む(表, 整数, 小数, 無限, mu)?;
        Ok((if 負 { -値 } else { 値 }, 次数))
    }

    /// tex.web の scan_glue。mu のときは mu 単位のグルーを読む。
    pub fn グルーを読む(&mut self, 表: &mut 状態, mu: bool) -> 結果<グルー仕様> {
        let mut 片 = self.空白を飛ばす(表)?;
        let mut 負 = false;
        loop {
            match 片.意味 {
                意味::文字('+', _) => {}
                意味::文字('-', _) => 負 = !負,
                _ => break,
            }
            片 = self.空白を飛ばす(表)?;
        }
        let mut 仕様 = if 内部の意味か(&片.意味) {
            let 最大 = if mu {
                内部値水準::数式グルー
            } else {
                内部値水準::グルー
            };
            match self.内部値を読む(表, 最大, 片)? {
                内部値::グルー { 仕様, .. } => {
                    if 負 {
                        return Ok(グルー仕様 {
                            幅: -仕様.幅,
                            伸び: -仕様.伸び,
                            縮み: -仕様.縮み,
                            ..仕様
                        });
                    }
                    return Ok(仕様);
                }
                内部値::寸法(値) => 単純グルー(if 負 { -値 } else { 値 }),
                内部値::整数(値) => {
                    // tex.web の scan_glue は整数の内部値なら
                    // scan_dimen(mu,false,true) で単位を読む。scan_dimen は
                    // 負の値を正にして単位を掛け、最後に符号を戻す。
                    let 負号 = 負 != (値 < 0);
                    let 絶対値 = if 値 < 0 { -値 } else { 値 };
                    let (単位付き, _) = self.単位を読む(表, 絶対値, 0, false, mu)?;
                    単純グルー(if 負号 { -単位付き } else { 単位付き })
                }
                内部値::トークン(_) => unreachable!("トークンはグルー水準へ変換できません"),
                内部値::識別(_) => unreachable!("識別はトークン水準でだけ返ります"),
            }
        } else {
            self.戻す(片.入力)?;
            let (幅, _) = self.寸法を読む種(表, false, mu)?;
            let 幅 = if 負 { -幅 } else { 幅 };
            単純グルー(幅)
        };
        if self.キーワード(表, "plus")? {
            let (値, 次数) = self.寸法を読む種(表, true, mu)?;
            仕様.伸び = 値;
            仕様.伸び次数 = 次数;
        }
        if self.キーワード(表, "minus")? {
            let (値, 次数) = self.寸法を読む種(表, true, mu)?;
            仕様.縮み = 値;
            仕様.縮み次数 = 次数;
        }
        Ok(仕様)
    }

    /// 数値の整数部。(値, 桁数, 十進か)。`` `\x `` は原典の alphabetic constant。
    fn 整数部を読む(&mut self, 表: &mut 状態) -> 結果<(i64, usize, bool)> {
        let 先頭 = self.空白を飛ばす(表)?;
        if matches!(先頭.意味, 意味::文字('`', _)) {
            return Ok((self.文字定数を読む(表, false)?, 1, false));
        }
        self.戻す(先頭.入力)?;
        let mut 値 = 0_i64;
        let mut 桁数 = 0;
        while let Some(片) = self.展開して読む(表)? {
            match 片.意味 {
                意味::文字(文字, _) if 文字.is_ascii_digit() => {
                    値 = 値
                        .saturating_mul(10)
                        .saturating_add(i64::from(文字 as u8 - b'0'));
                    桁数 += 1;
                }
                _ => {
                    if !matches!(片.意味, 意味::空白) {
                        self.戻す(片.入力)?;
                    }
                    break;
                }
            }
        }
        Ok((値, 桁数, true))
    }

    /// 小数点以下の桁を16ビットの端数へ丸める。原典の round_decimals。
    fn 小数部を読む(&mut self, 表: &mut 状態) -> 結果<i32> {
        let mut 桁 = Vec::new();
        while let Some(片) = self.展開して読む(表)? {
            match 片.意味 {
                意味::文字(文字, _) if 文字.is_ascii_digit() => {
                    if 桁.len() < 17 {
                        桁.push(文字 as u8 - b'0');
                    }
                }
                _ => {
                    self.戻す(片.入力)?;
                    break;
                }
            }
        }
        Ok(丸めた小数(&桁))
    }

    /// em・ex に使う現在の字体の寸法。字体がなければ0（原典の nullfont）。
    fn 現在の字体寸法(&self, 表: &状態, 取る: impl Fn(i64, i64) -> i64) -> i64 {
        表.字体()
            .and_then(|字体| self.字体寸法.get(字体).copied())
            .map(|(全角幅, x高さ)| 取る(全角幅, x高さ))
            .unwrap_or(0)
    }

    /// tex.web の scan_dimen の単位処理。
    fn 単位を読む(
        &mut self,
        表: &mut 状態,
        mut 整数: i64,
        mut 小数: i32,
        無限: bool,
        mu: bool,
    ) -> 結果<(i32, 次数)> {
        if 無限 && self.キーワード(表, "fil")? {
            let mut 次数 = 次数::fil;
            while self.キーワード(表, "l")? {
                // tex.web は filll より上を診断して filll のまま続行する。
                if 次数 == 次数::filll {
                    self.診断.push(診断 {
                        種: 診断種::誤り,
                        内容: "Illegal unit of measure (replaced by filll)（filllより上の無限次数は使えません）"
                            .to_owned(),
                        改行: true,
                    });
                } else {
                    次数 = match 次数 {
                        次数::fil => 次数::fill,
                        _ => 次数::filll,
                    };
                }
            }
            let 値 = 整数
                .checked_mul(i64::from(UNITY))
                .and_then(|値| 値.checked_add(i64::from(小数)))
                .ok_or_else(|| エラー::新規("寸法が大きすぎます"))?;
            return Ok((範囲を検査(値)?, 次数));
        }
        // tex.web: 単位の位置に内部値があれば、それを単位とする。
        if let Some(片) = self.展開して読む(表)? {
            if 内部の意味か(&片.意味) {
                let 最大 = if mu {
                    内部値水準::数式グルー
                } else {
                    内部値水準::寸法
                };
                let v = match self.内部値を読む(表, 最大, 片)? {
                    内部値::寸法(v) => v,
                    内部値::整数(v) => {
                        i32::try_from(v).map_err(|_| エラー::新規("寸法が大きすぎます"))?
                    }
                    内部値::グルー { 仕様, .. } => 仕様.幅,
                    内部値::トークン(_) => {
                        unreachable!("トークンは寸法水準へ変換できません")
                    }
                    内部値::識別(_) => unreachable!("識別はトークン水準でだけ返ります"),
                };
                // 原典の xn_over_d(v,f,2^16) は 64 ビットの中間値なら切り捨てと同じ。
                let 端数 = i64::from(v) * i64::from(小数) / 65536;
                let 値 = 整数
                    .checked_mul(i64::from(v))
                    .and_then(|値| 値.checked_add(端数))
                    .ok_or_else(|| エラー::新規("寸法が大きすぎます"))?;
                return Ok((範囲を検査(値)?, 次数::通常));
            }
            self.戻す(片.入力)?;
        }
        if mu {
            if !self.キーワード(表, "mu")? {
                return Err(エラー::新規("数式の寸法にはmu単位が必要です"));
            }
            let 値 = 整数
                .checked_mul(i64::from(UNITY))
                .and_then(|値| 値.checked_add(i64::from(小数)))
                .ok_or_else(|| エラー::新規("寸法が大きすぎます"))?;
            return Ok((範囲を検査(値)?, 次数::通常));
        }
        if self.キーワード(表, "em")? {
            let 全角 = self.現在の字体寸法(表, |全角, _| 全角);
            return Ok((
                範囲を検査(整数 * 全角 + 全角 * i64::from(小数) / 65536)?,
                次数::通常,
            ));
        }
        if self.キーワード(表, "ex")? {
            let x高さ = self.現在の字体寸法(表, |_, x| x);
            return Ok((
                範囲を検査(整数 * x高さ + x高さ * i64::from(小数) / 65536)?,
                次数::通常,
            ));
        }
        if self.キーワード(表, "true")? {
            // tex.web の prepare_mag。最初に使った倍率を固定し、範囲外は1000に直す。
            let mut mag = 表.整数(整数パラメタ::倍率);
            if 表.倍率固定 > 0 && mag != 表.倍率固定 {
                self.診断.push(診断 {
                    種: 診断種::誤り,
                    内容: format!(
                        "Incompatible magnification ({mag})（以前の値 {} を保ちます）",
                        表.倍率固定
                    ),
                    改行: true,
                });
                mag = 表.倍率固定;
                表.整数を設定(整数パラメタ::倍率, mag, true);
            }
            if mag <= 0 || mag > 32768 {
                self.診断.push(診断 {
                    種: 診断種::誤り,
                    内容: format!(
                        "Illegal magnification has been changed to 1000（与えた倍率: {mag}）"
                    ),
                    改行: true,
                });
                mag = 1000;
                表.整数を設定(整数パラメタ::倍率, mag, true);
            }
            表.倍率固定 = mag;
            if mag != 1000 {
                // 原典の <Adjust f for the magnification ratio>。
                let 負 = 整数 < 0;
                let 倍率 = i128::from(mag);
                let 積 = i128::from(整数.unsigned_abs()) * 1000;
                let mut 新整数 = 積 / 倍率;
                let 余 = 積 % 倍率;
                let mut 新小数 =
                    (1000 * i128::from(小数) + 65536 * 余) / 倍率;
                新整数 += 新小数 / 65536;
                新小数 %= 65536;
                let 新整数 =
                    i64::try_from(新整数).map_err(|_| エラー::新規("寸法が大きすぎます"))?;
                整数 = if 負 { -新整数 } else { 新整数 };
                小数 = 新小数 as i32;
            }
        }
        if self.キーワード(表, "pt")? {
            if 整数 >= 40_000 {
                return Err(エラー::新規("寸法が大きすぎます"));
            }
            return Ok((
                範囲を検査(整数 * i64::from(UNITY) + i64::from(小数))?,
                次数::通常,
            ));
        }
        let (分子, 分母) = if self.キーワード(表, "in")? {
            (7227, 100)
        } else if self.キーワード(表, "pc")? {
            (12, 1)
        } else if self.キーワード(表, "cm")? {
            (7227, 254)
        } else if self.キーワード(表, "mm")? {
            (7227, 2540)
        } else if self.キーワード(表, "bp")? {
            (7227, 7200)
        } else if self.キーワード(表, "dd")? {
            (1238, 1157)
        } else if self.キーワード(表, "cc")? {
            (14856, 1157)
        } else if self.キーワード(表, "sp")? {
            // 原典はspの場合、端数を捨てる。
            return Ok((範囲を検査(整数)?, 次数::通常));
        } else {
            return Err(エラー::新規("寸法の単位が必要です"));
        };
        let 積 = 整数 * 分子;
        let mut 値 = 積 / 分母;
        let 余り = 積 % 分母;
        let mut 端数 = (分子 * i64::from(小数) + i64::from(UNITY) * 余り) / 分母;
        値 += 端数 / i64::from(UNITY);
        端数 %= i64::from(UNITY);
        Ok((範囲を検査(値 * i64::from(UNITY) + 端数)?, 次数::通常))
    }
    pub fn 定義を読む(
        &mut self,
        表: &mut 状態,
        名前: String,
        定義位置: 入力片,
        長い: bool,
        外側: bool,
        xpand: bool,
    ) -> 結果<Rc<マクロ定義>> {
        self.走査状態を変えて(走査状態::定義中, |自分| {
            自分.定義を読む本体(表, 名前, 定義位置, 長い, 外側, xpand)
        })
    }

    fn 定義を読む本体(
        &mut self,
        表: &mut 状態,
        名前: String,
        定義位置: 入力片,
        長い: bool,
        外側: bool,
        xpand: bool,
    ) -> 結果<Rc<マクロ定義>> {
        let mut 引数数 = 0;
        let mut 引数区切り = Vec::new();
        loop {
            let 片 = self.必ず生を読む(&*表)?;
            if 片.群開始() {
                break;
            }
            if 片.群終了() {
                return Err(エラー::新規("マクロ定義の本文には{が必要です").位置付き(片.位置()));
            }
            if !片.引数印() {
                引数区切り.push(区切り要素::トークン(片));
                continue;
            }
            let 数字 = self.必ず生を読む(&*表)?;
            let Some(番号) = 数字.引数番号() else {
                return Err(エラー::新規(
                    "引数番号が不正です。文字としての#は##と記述し、#{はまだ未対応です",
                )
                .位置付き(数字.位置()));
            };
            if 引数数 == 9 {
                return Err(エラー::新規("引数は9個までです").位置付き(数字.位置()));
            }
            if 番号 != 引数数 + 1 {
                return Err(エラー::新規("引数は#1から#9まで連続して指定してください")
                    .位置付き(数字.位置()));
            }
            引数数 += 1;
            引数区切り.push(区切り要素::引数(引数数 - 1));
        }
        let mut 本文 = Vec::new();
        let mut 深さ = 1;
        loop {
            // tex.web の scan_toks。xpand のときは本文を get_x_token で
            // 展開しながら読む（\the の特別扱いは未対応）。
            let 片 = if xpand {
                let 実行 = self.展開して読む(表)?.ok_or_else(|| {
                    エラー::新規("入力が途中で終了しました").位置付き(self.終端)
                })?;
                if matches!(実行.意味, 意味::未定義) {
                    return Err(未定義エラー(&実行.入力));
                }
                実行.入力
            } else {
                self.必ず生を読む(&*表)?
            };
            if 片.群開始() {
                深さ += 1;
            }
            if 片.群終了() {
                深さ -= 1;
                if 深さ == 0 {
                    break;
                }
            }
            if 片.引数印() {
                let 次 = if xpand {
                    let 実行 = self.展開して読む(表)?.ok_or_else(|| {
                        エラー::新規("入力が途中で終了しました").位置付き(self.終端)
                    })?;
                    if matches!(実行.意味, 意味::未定義) {
                        return Err(未定義エラー(&実行.入力));
                    }
                    実行.入力
                } else {
                    self.必ず生を読む(&*表)?
                };
                if 次.引数印() {
                    本文.push(置換要素::そのまま(片));
                } else if let Some(番号) = 次.引数番号().filter(|番号| *番号 <= 引数数)
                {
                    本文.push(置換要素::引数(番号 - 1));
                } else {
                    return Err(エラー::新規(
                        "本文の引数番号が不正です。文字としての#は##と記述します",
                    )
                    .位置付き(次.位置()));
                }
            } else {
                本文.push(置換要素::そのまま(片));
            }
        }
        self.保存予算を使う(本文.len(), 定義位置.位置())?;
        let 定義 = Rc::new(マクロ定義 {
            番号: self.定義記録.len(),
            名前,
            定義位置,
            引数数,
            長い,
            外側,
            引数区切り,
            本文,
        });
        self.定義記録.push(定義.clone());
        Ok(定義)
    }
    fn 段落を検査(&self, 片: &入力片, 定義: &マクロ定義) -> 結果<()> {
        if !定義.長い && 片.トークン.種別 == 種別::制御綴("par".into()) {
            return Err(エラー::新規(format!(
                "\\{}の引数が段落で終了しました（\\longではありません）",
                定義.名前
            ))
            .位置付き(片.位置()));
        }
        Ok(())
    }
    /// tex.web の macro_call の引数照合。parameter text の区切り列に沿って
    /// 未展開の実引数を読み、区切り文字は消費する。
    fn 引数群を読む(&mut self, 表: &状態, 定義: &マクロ定義) -> 結果<Vec<Vec<入力片>>> {
        let 区切り = &定義.引数区切り;
        if 区切り.is_empty() {
            return Ok(Vec::new());
        }
        let mut 引数群 = Vec::new();
        let mut r = 0_usize;
        loop {
            // match トークンなら、その直後から区切り文字列の照合を始める。
            // s は照合中の区切り列の開始位置（tex.web の s。None は null）。
            let s = if matches!(区切り.get(r), Some(区切り要素::引数(_))) {
                r += 1;
                Some(r)
            } else {
                None
            };
            let mut p: Vec<入力片> = Vec::new();
            let mut m = 0_usize;
            '走査: loop {
                let 片 = self.必ず生を読む(表)?;
                if let Some(区切り要素::トークン(期待)) = 区切り.get(r)
                    && 期待.トークン.種別 == 片.トークン.種別
                {
                    r += 1;
                    if !matches!(区切り.get(r), Some(区切り要素::トークン(_))) {
                        break '走査;
                    }
                    continue '走査;
                }
                // 直前に一致した区切り接頭辞を実引数へ移す（tex.web の backup recovery）。
                if s != Some(r) {
                    let Some(開始) = s else {
                        return Err(エラー::新規(format!(
                            "\\{}の使い方が定義と一致しません",
                            定義.名前
                        ))
                        .位置付き(片.位置()));
                    };
                    let mut t = 開始;
                    loop {
                        p.push(区切り[t].トークン片());
                        m += 1;
                        let mut u = t + 1;
                        let mut v = 開始;
                        let mut 部分一致 = false;
                        loop {
                            if u == r {
                                if 片.トークン.種別 == *区切り[v].トークン種別() {
                                    r = v + 1;
                                    部分一致 = true;
                                }
                                break;
                            }
                            if 区切り[u].トークン種別() != 区切り[v].トークン種別() {
                                break;
                            }
                            u += 1;
                            v += 1;
                        }
                        if 部分一致 {
                            continue '走査;
                        }
                        t += 1;
                        if t == r {
                            break;
                        }
                    }
                    r = 開始;
                }
                self.段落を検査(&片, 定義)?;
                if 片.群終了() {
                    return Err(エラー::新規("マクロ引数に余分な}があります")
                        .位置付き(片.位置()));
                }
                if 片.群開始() {
                    // 釣合った一組を丸ごと取り込み、外側の括弧は後で外す。
                    p.push(片);
                    let mut 深さ = 1;
                    while 深さ > 0 {
                        let 内 = self.必ず生を読む(表)?;
                        self.段落を検査(&内, 定義)?;
                        if 内.群開始() {
                            深さ += 1;
                        }
                        if 内.群終了() {
                            深さ -= 1;
                        }
                        p.push(内);
                    }
                    m += 1;
                } else if 片.トークン.種別 == 種別::空白
                    && matches!(区切り.get(r), Some(区切り要素::引数(_)) | None)
                {
                    // 区切りなし引数の先頭の空白は読み飛ばす。
                    continue '走査;
                } else {
                    p.push(片);
                    m += 1;
                }
                if r < 区切り.len() && matches!(区切り[r], 区切り要素::トークン(_)) {
                    continue '走査;
                }
                break '走査;
            }
            if s.is_some() {
                // 一組だけなら外側の括弧を外す（tex.web の rbrace_ptr の処理）。
                if m == 1 && p.last().is_some_and(入力片::群終了) {
                    p.remove(0);
                    p.pop();
                }
                引数群.push(p);
            }
            if r >= 区切り.len() {
                break;
            }
        }
        Ok(引数群)
    }
    fn 保存予算を使う(&mut self, 数: usize, 位置: usize) -> 結果<()> {
        self.保存量 = self.保存量.saturating_add(数);
        if self.保存量 > 1_000_000 {
            return Err(
                エラー::新規("定義・展開の保存トークン予算100万を超えました").位置付き(位置),
            );
        }
        Ok(())
    }
    fn 呼び出す(&mut self, 表: &状態, 呼出し: 入力片, 定義: &マクロ定義) -> 結果<()> {
        if self.展開記録.len() >= 10_000 {
            return Err(
                エラー::新規("マクロ呼出し予算1万を超えました（再帰の可能性）")
                    .位置付き(呼出し.位置()),
            );
        }
        let 実引数 = self
            .走査状態を変えて(走査状態::引数照合中, |自分| 自分.引数群を読む(表, 定義))?;
        debug_assert_eq!(実引数.len(), 定義.引数数);
        let 出力量 = 定義.本文.iter().fold(0_usize, |合計, 要素| {
            合計.saturating_add(match 要素 {
                置換要素::そのまま(_) => 1,
                置換要素::引数(番号) => 実引数[*番号].len(),
            })
        });
        let 記録量: usize = 実引数.iter().map(Vec::len).sum();
        self.保存予算を使う(出力量.saturating_add(記録量), 呼出し.位置())?;
        let 番号 = self.展開記録.len();
        let mut 列 = Vec::with_capacity(出力量);
        for 要素 in &定義.本文 {
            match 要素 {
                置換要素::そのまま(片) => {
                    let mut 片 = 片.clone();
                    片.展開元 = Some(番号);
                    列.push(片);
                }
                置換要素::引数(引数) => {
                    for 片 in &実引数[*引数] {
                        let mut 片 = 片.clone();
                        片.展開元 = Some(番号);
                        列.push(片);
                    }
                }
            }
        }
        self.展開記録.push(展開記録 {
            定義番号: 定義.番号,
            呼出し,
            実引数,
        });
        self.列を積む(列)
    }
}

/// tex.web で command code が max_command を超える、展開可能な意味。
fn 展開可能(意味: &意味) -> bool {
    matches!(
        意味,
        意味::マクロ(_)
            | 意味::未定義
            | 意味::原始(
                原始命令::展開後
                    | 原始命令::展開抑制
                    | 原始命令::制綴名
                    | 原始命令::展開値
                    | 原始命令::変換(_)
                    | 原始命令::条件(_)
                    | 原始命令::条件区切り(_)
            )
    )
}

/// 診断に使う条件の名前。
fn 条件の名前(種: 条件種) -> &'static str {
    match 種 {
        条件種::文字 => "if",
        条件種::分類 => "ifcat",
        条件種::整数 => "ifnum",
        条件種::寸法 => "ifdim",
        条件種::奇数 => "ifodd",
        条件種::縦モード => "ifvmode",
        条件種::横モード => "ifhmode",
        条件種::数式モード => "ifmmode",
        条件種::内部 => "ifinner",
        条件種::同一 => "ifx",
        条件種::終端 => "ifeof",
        条件種::真 => "iftrue",
        条件種::偽 => "iffalse",
        条件種::場合分け => "ifcase",
        条件種::空箱 => "ifvoid",
        条件種::横箱 => "ifhbox",
        条件種::縦箱 => "ifvbox",
    }
}

/// 関係記号による整数・寸法の比較。
fn 関係で比べる(左: i64, 関係: char, 右: i64) -> bool {
    match 関係 {
        '<' => 左 < 右,
        '=' => 左 == 右,
        _ => 左 > 右,
    }
}

/// tex.web の \ifx が比べる意味の同一性。
/// マクロは原典どおり本文（parameter text を含む）と \long・\outer の別で比べる。
fn 同じ意味か(左: &意味, 右: &意味) -> bool {
    match (左, 右) {
        (意味::マクロ(左), 意味::マクロ(右)) => マクロが同じ(左, 右),
        (意味::マクロ(_), _) | (_, 意味::マクロ(_)) => false,
        (意味::未定義, 意味::未定義) => true,
        (意味::原始(左), 意味::原始(右)) => 左 == 右,
        (意味::字体(左), 意味::字体(右)) => 左 == 右,
        (意味::文字(左, 左分類), 意味::文字(右, 右分類)) => {
            左 == 右 && 左分類 == 右分類
        }
        (意味::空白, 意味::空白) => true,
        _ => false,
    }
}

/// マクロ定義の本文が同じか。原典はトークン列を先頭から比べる。
/// 名前・番号・定義位置は意味に含めない。
fn マクロが同じ(左: &マクロ定義, 右: &マクロ定義) -> bool {
    if 左.長い != 右.長い
        || 左.外側 != 右.外側
        || 左.引数区切り.len() != 右.引数区切り.len()
        || 左.本文.len() != 右.本文.len()
    {
        return false;
    }
    let 区切りが同じ = 左
        .引数区切り
        .iter()
        .zip(&右.引数区切り)
        .all(|(左, 右)| match (左, 右) {
            (区切り要素::トークン(左), 区切り要素::トークン(右)) => {
                左.トークン.種別 == 右.トークン.種別
            }
            (区切り要素::引数(左), 区切り要素::引数(右)) => 左 == 右,
            _ => false,
        });
    区切りが同じ
        && 左.本文.iter().zip(&右.本文).all(|(左, 右)| match (左, 右) {
            (置換要素::そのまま(左), 置換要素::そのまま(右)) => {
                左.トークン.種別 == 右.トークン.種別
            }
            (置換要素::引数(左), 置換要素::引数(右)) => 左 == 右,
            _ => false,
        })
}

/// 数値・寸法・グルーの走査で読める内部値か（tex.web の min_internal..max_internal）。
fn 内部の意味か(意味: &意味) -> bool {
    matches!(
        意味,
        意味::原始(
            原始命令::整数代入(_)
                | 原始命令::寸法代入(_)
                | 原始命令::グルー代入(_)
                | 原始命令::数式グルー代入(_)
                | 原始命令::レジスタ(_)
                | 原始命令::レジスタ代入(_, _)
                | 原始命令::箱寸法(_)
                | 原始命令::文字分類代入
                | 原始命令::数式コード代入
                | 原始命令::区切りコード代入
                | 原始命令::小文字コード代入
                | 原始命令::数式文字指定(_)
                | 原始命令::最終項目(_)
        )
    )
}

fn 単純グルー(幅: i32) -> グルー仕様 {
    グルー仕様 {
        幅,
        伸び: 0,
        縮み: 0,
        伸び次数: 次数::通常,
        縮み次数: 次数::通常,
    }
}

/// tex.web の show_token_list の部分集合。トークン列を表示用の文字列にする。
/// 制御綴は print_cs（退避文字と、英字名の後の空白）、文字は print_char
/// （改行文字の置換）に従う。
pub fn トークン列を文字列へ(表: &状態, 列: &[入力片]) -> String {
    let 改行 = 表.整数(整数パラメタ::改行文字);
    トークン列を並べる(表, 列, Some(改行))
}

/// tex.web の special_out が show_token_list で作る文字列をバイト列で返す。
/// selector=new_string は pseudo より大きいので、print_char は改行文字を
/// 改行へ変えない（文字コードをそのまま並べる）。
pub fn トークン列をバイト列へ(表: &状態, 列: &[入力片]) -> 結果<Vec<u8>> {
    let mut バイト列 = Vec::new();
    for 文字 in トークン列を並べる(表, 列, None).chars() {
        let コード = u32::from(文字);
        if コード > 255 {
            return Err(エラー::新規(
                "special の内容に U+00FF を超える文字があります（D-05 の判断待ちです）",
            ));
        }
        バイト列.push(コード as u8);
    }
    Ok(バイト列)
}

/// トークン列を原典の show_token_list の範囲で並べる。`改行` が Some なら
/// print_char の改行文字の置換を行う（pseudo より前の選択子のとき）。
fn トークン列を並べる(表: &状態, 列: &[入力片], 改行: Option<i32>) -> String {
    let 退避 = 表.整数(整数パラメタ::退避文字);
    let mut 文 = String::new();
    for 片 in 列 {
        match &片.トークン.種別 {
            種別::制御綴(名前) => {
                // print_cs: 有効文字は退避文字を付けずにその文字を出す。
                let 一文字 = match 名前.chars().collect::<Vec<_>>().as_slice() {
                    [文字] => Some(*文字),
                    _ => None,
                };
                if let Some(文字) = 一文字
                    && 表.文字分類(文字) == 文字分類::有効文字
                {
                    文.push(文字);
                } else {
                    if (0..=255).contains(&退避) {
                        文.push(char::from(退避 as u8));
                    }
                    for 文字 in 名前.chars() {
                        文.push(文字);
                    }
                    // print_cs: 複数文字の制御綴と英字1文字の後には空白を置く。
                    let 英字 = match 一文字 {
                        Some(文字) => 表.文字分類(文字) == 文字分類::英字,
                        None => !名前.is_empty(),
                    };
                    if 英字 {
                        文.push(' ');
                    }
                }
            }
            種別::文字(文字, 文字分類::引数印) => {
                // mac_param は二度出す。
                文.push(*文字);
                文.push(*文字);
            }
            種別::文字(文字, _) => 文.push(match 改行 {
                Some(改行) => 表示用の文字(*文字, 改行),
                None => *文字,
            }),
            種別::空白 => 文.push(match 改行 {
                Some(改行) => 表示用の文字(' ', 改行),
                None => ' ',
            }),
            種別::抑制印 => {}
        }
    }
    文
}

/// tex.web の print_char の newlinechar の扱い。
fn 表示用の文字(文字: char, 改行: i32) -> char {
    if (0..=255).contains(&改行) && 文字 == char::from(改行 as u8) {
        '\n'
    } else {
        文字
    }
}

/// tex.web の print_scaled。1sp 未満を5桁まで丸めて10進で表す。
pub fn 印刷寸法(s: i32) -> String {
    let mut 文 = String::new();
    let unity = i64::from(UNITY);
    let mut s = i64::from(s);
    if s < 0 {
        文.push('-');
        s = -s;
    }
    文.push_str(&(s / unity).to_string());
    文.push('.');
    s = 10 * (s % unity) + 5;
    let mut delta = 10_i64;
    loop {
        if delta > unity {
            // 原典の s:=s+@'100000-50000 は 32768-50000（50000 は十進）。
            s += 32_768 - 50_000;
        }
        文.push(char::from(b'0' + (s / unity) as u8));
        s = 10 * (s % unity);
        delta *= 10;
        if s <= delta {
            break;
        }
    }
    文
}

/// tex.web の print_glue。次数が通常より高ければ fil を付ける。
fn 印刷グルー成分(値: i32, 次数: 次数, 単位: &str) -> String {
    let mut 文 = 印刷寸法(値);
    match 次数 {
        次数::通常 => {
            if !単位.is_empty() {
                文.push_str(単位);
            }
        }
        次数::fil => 文.push_str("fil"),
        次数::fill => 文.push_str("fill"),
        次数::filll => 文.push_str("filll"),
    }
    文
}

/// tex.web の print_spec。グルー全体を書き出す。
fn 印刷グルー(仕様: グルー仕様, 単位: &str) -> String {
    let mut 文 = 印刷グルー成分(仕様.幅, 次数::通常, 単位);
    if 仕様.伸び != 0 {
        文.push_str(" plus ");
        文.push_str(&印刷グルー成分(仕様.伸び, 仕様.伸び次数, 単位));
    }
    if 仕様.縮み != 0 {
        文.push_str(" minus ");
        文.push_str(&印刷グルー成分(仕様.縮み, 仕様.縮み次数, 単位));
    }
    文
}

/// 寸法が max_dimen の範囲に収まることを確かめる。
fn 範囲を検査(値: i64) -> 結果<i32> {
    if !(-i64::from(MAX_DIMEN)..=i64::from(MAX_DIMEN)).contains(&値) {
        return Err(エラー::新規("寸法がmax_dimenを超えました"));
    }
    Ok(値 as i32)
}

/// tex.web の round_decimals。桁は小数点以下を順に並べたもの。
fn 丸めた小数(桁: &[u8]) -> i32 {
    let mut a = 0_i32;
    for &d in 桁.iter().rev() {
        a = (a + i32::from(d) * 131072) / 10;
    }
    (a + 1) / 2
}

fn 未定義エラー(片: &入力片) -> エラー {
    エラー::新規(format!(
        "未定義または未対応の制御綴です: {:?}",
        片.トークン.種別
    ))
    .位置付き(片.位置())
}
