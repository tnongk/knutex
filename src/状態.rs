//! tex.web: eqtb、eq_define / geq_define、save_stack / unsave の部分集合。
use crate::{
    エラー,
    処理::{グルー仕様, 次数, 箱},
    字句::{文字分類, 文字分類表, 種別},
    展開::{マクロ定義, 入力片},
    結果,
};
use std::{collections::HashMap, rc::Rc};

/// tex.web の整数パラメータのうち、段落分割が参照するもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum 整数パラメタ {
    予備許容度,
    許容度,
    行罰,
    ハイフン罰,
    明示ハイフン罰,
    隣接不満度,
    二重ハイフン不満度,
    最終ハイフン不満度,
    緩さ,
    孤児罰,
    寡婦罰,
    行間罰,
    破断罰,
    表示寡婦罰,
    /// cur_fam。数式の現在の族で、-1 は「族の指定なし」。
    現在族,
    /// binoppenalty。
    二項罰,
    /// relpenalty。
    関係罰,
    /// predisplaypenalty。
    表示前罰,
    /// postdisplaypenalty。
    表示後罰,
    /// delimiterfactor。可変区切りの大きさを決める比率（1000分の1）。
    区切り因子,
    /// endlinechar。入力行の末尾へ付ける文字。0〜255の外は付けない。
    行末文字,
    /// escapechar。制御綴を表示するとき前置きする文字。
    退避文字,
    /// newlinechar。表示のときに改行へ変える文字。
    改行文字,
    /// defaulthyphenchar。字体を読み込むときの \hyphenchar の初期値。
    既定ハイフン文字,
    /// defaultskewchar。字体を読み込むときの \skewchar の初期値。
    既定スキュー文字,
    /// floatingpenalty。分割で持ち越した挿入に付ける罰金。
    浮動罰,
    /// holdinginserts。\box255 から挿入を取り除かないか。
    保持挿入,
    /// mag。全体に掛ける拡大率（1000分の1）。
    倍率,
    /// lefthyphenmin。語の左に残す最小の断片。
    左ハイフン最小,
    /// righthyphenmin。語の右に残す最小の断片。
    右ハイフン最小,
    /// showboxbreadth。\showbox で1段に並べる箱の最大数。
    箱表示幅,
    /// showboxdepth。\showbox で降りる最大の深さ。
    箱表示深さ,
    /// tracingstats。終了時の統計表示。
    追跡統計,
    /// tracinglostchars。存在しない文字の表示。
    追跡失字,
    /// tracingparagraphs。段落分割の追跡。
    追跡段落,
    /// tracingpages。ページ組立の追跡。
    追跡ページ,
    /// time。現在時刻（分）。
    時刻,
    /// day。日。
    日,
    /// month。月。
    月,
    /// year。年。
    年,
    /// language。ハイフネーションの言語。
    言語,
}

impl 整数パラメタ {
    /// INITEX の初期値（tex.web §232 の eqtb 初期化）。
    pub fn 既定値(self) -> i32 {
        match self {
            整数パラメタ::許容度 => 10000,
            // delimiter_factor の初期値は 901。
            整数パラメタ::区切り因子 => 901,
            // escape_char:="\"; end_line_char:=carriage_return。
            整数パラメタ::行末文字 => 13,
            整数パラメタ::退避文字 => i32::from(b'\\'),
            // mag の初期値は 1000（tex.web §232）。
            整数パラメタ::倍率 => 1000,
            // new_line_char は eqtb の一括初期化のまま0。
            _ => 0,
        }
    }
}

/// tex.web の寸法パラメータのうち、段落分割・ページ組立が参照するもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum 寸法パラメタ {
    行幅,
    段落字下げ,
    行送り制限,
    緊急伸び,
    ページ高さ,
    最大深さ,
    /// splitmaxdepth。分割ページの箱の最大深さ。
    分割最大深さ,
    /// boxmaxdepth。明示的な縦箱の最大深さ。
    箱最大深さ,
    /// mathsurround。
    数式周囲,
    /// scriptspace。上付き・下付きの後の余白。
    スクリプト間隔,
    /// delimitershortfall。可変区切りの不足を許す最大量。
    区切り不足,
}

impl 寸法パラメタ {
    /// INITEX の初期値（tex.web §232 の eqtb 初期化）。
    pub fn 既定値(self) -> i32 {
        match self {
            // delimiter_shortfall の初期値は 5pt。
            寸法パラメタ::区切り不足 => 5 * 65536,
            _ => 0,
        }
    }
}

/// tex.web のグルーパラメータのうち、段落分割・ページ組立が参照するもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum グルーパラメタ {
    段落前,
    行間,
    行スキップ,
    左余白,
    右余白,
    段落末,
    トップスキップ,
    /// splittopskip。分割ページの先頭のグルー。
    分割トップスキップ,
    /// thinmuskip。数式の細い間隔。
    数式細間隔,
    /// medmuskip。数式の中くらいの間隔。
    数式中間隔,
    /// thickmuskip。数式の太い間隔。
    数式太間隔,
    /// abovedisplayskip。
    表示上前,
    /// belowdisplayskip。
    表示下前,
    /// abovedisplayshortskip。
    表示上短,
    /// belowdisplayshortskip。
    表示下短,
}

/// tex.web のトークン列表パラメータ（assign_toks の chr_code）。
/// 原典の local_base から続く領域で、\toks レジスタとは別に eqtb へ入る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum トークン列表パラメタ {
    /// output_routine_loc。\output。
    出力,
    /// every_par_loc。\everypar。
    毎段落,
    /// every_math_loc。\everymath。
    毎数式,
    /// every_display_loc。\everydisplay。
    毎表示,
    /// every_hbox_loc。\everyhbox。
    毎横箱,
    /// every_vbox_loc。\everyvbox。
    毎縦箱,
    /// every_job_loc。\everyjob。
    毎仕事,
    /// every_cr_loc。\everycr。
    毎改行,
    /// err_help_loc。\errhelp。
    誤り助言,
}

/// tex.web の textfont / scriptfont / scriptscriptfont が選ぶ大きさ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum 数式字体種 {
    本文,
    スクリプト,
    スクリプトスクリプト,
}

impl 数式字体種 {
    pub fn 番号(self) -> usize {
        self as usize
    }
}

/// tex.web の noad の分類（ord_noad〜inner_noad）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum 数式原子種 {
    通常,
    演算子,
    二項,
    関係,
    開き,
    閉じ,
    句読点,
    内部,
}

impl 数式原子種 {
    pub fn 番号(self) -> usize {
        self as usize
    }
}

/// tex.web の limits / nolimits / displaylimits。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 数式限界種 {
    通常,
    上下,
    横,
}

/// \over・\atop・\above の別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 分数種 {
    上,
    重ね,
    幅指定,
}

/// グルーパラメータの既定値。原典の zero_glue。
pub fn ゼログルー() -> グルー仕様 {
    グルー仕様 {
        幅: 0,
        伸び: 0,
        縮み: 0,
        伸び次数: 次数::通常,
        縮み次数: 次数::通常,
    }
}

/// tex.web の register の種類。int_val・dimen_val・glue_val・mu_val に
/// toks と box を加えたもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum レジスタ種 {
    整数,
    寸法,
    グルー,
    数式グルー,
    トークン,
    箱,
}

/// レジスタの値。グループ復元と形式の保存で種類ごとに扱う。
#[derive(Debug, Clone)]
pub enum レジスタ値 {
    整数(i32),
    寸法(i32),
    グルー(グルー仕様),
    トークン(Option<Rc<Vec<入力片>>>),
    箱(Option<箱>),
}

/// tex.web の advance・multiply・divide。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum レジスタ演算種 {
    加算,
    乗算,
    除算,
}

/// tex.web の set_box_dimen の chr_code。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 箱寸法種 {
    幅,
    高さ,
    深さ,
}

/// tex.web の if_test の chr_code。条件判定の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 条件種 {
    /// \if。文字コードを比べる。
    文字,
    /// \ifcat。文字分類を比べる。
    分類,
    /// \ifnum。
    整数,
    /// \ifdim。
    寸法,
    /// \ifodd。
    奇数,
    /// \ifvmode。abs(mode)=vmode。
    縦モード,
    /// \ifhmode。abs(mode)=hmode。
    横モード,
    /// \ifmmode。abs(mode)=mmode。
    数式モード,
    /// \ifinner。mode<0。
    内部,
    /// \ifx。トークンの意味を比べる。
    同一,
    /// \ifeof。番号の読み込み流れが閉じているか。
    終端,
    /// \iftrue。
    真,
    /// \iffalse。
    偽,
    /// \ifcase。\or で枝を区切る。
    場合分け,
    /// \ifvoid。箱レジスタが空か。
    空箱,
    /// \ifhbox。箱レジスタが横箱か。
    横箱,
    /// \ifvbox。箱レジスタが縦箱か。
    縦箱,
}

/// tex.web の mode の種類。vmode・hmode・mmode の絶対値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum モード種 {
    /// mode=0。\write の本文を展開する間の一時的な値。
    なし,
    /// vmode。垂直モード（ページ組立）。
    縦,
    /// hmode。水平モード（段落・横リスト）。
    横,
    /// mmode。数式モード。
    数式,
}

/// tex.web の mode。`内部` は mode<0 に対応し、\vbox・\hbox・
/// 行内数式のような「中断された入れ子」を表す（\ifinner）。
/// 原典と同じく eqtb ではなく意味の入れ子（cur_list）に属するので、
/// グループ復元や形式の保存の対象にしない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct モード {
    pub 種: モード種,
    pub 内部: bool,
}

impl モード {
    /// 主垂直リストの vmode。
    pub fn 縦() -> Self {
        Self {
            種: モード種::縦,
            内部: false,
        }
    }
    /// \vbox の中の -vmode。
    pub fn 内部縦() -> Self {
        Self {
            種: モード種::縦,
            内部: true,
        }
    }
    /// 段落の hmode。
    pub fn 横() -> Self {
        Self {
            種: モード種::横,
            内部: false,
        }
    }
    /// \hbox の中の -hmode。
    pub fn 内部横() -> Self {
        Self {
            種: モード種::横,
            内部: true,
        }
    }
    /// 表示数式の mmode。
    pub fn 数式() -> Self {
        Self {
            種: モード種::数式,
            内部: false,
        }
    }
    /// 行内数式の -mmode。
    pub fn 内部数式() -> Self {
        Self {
            種: モード種::数式,
            内部: true,
        }
    }
    /// mode=0。\write の本文を展開する間の一時的な値で、
    /// \ifvmode・\ifhmode・\ifmmode・\ifinner はすべて偽になる。
    pub fn なし() -> Self {
        Self {
            種: モード種::なし,
            内部: false,
        }
    }
    /// \ifvmode の判定。
    pub fn 縦か(self) -> bool {
        self.種 == モード種::縦
    }
    /// \ifhmode の判定。
    pub fn 横か(self) -> bool {
        self.種 == モード種::横
    }
    /// \ifmmode の判定。
    pub fn 数式か(self) -> bool {
        self.種 == モード種::数式
    }
    /// \ifinner の判定。
    pub fn 内部か(self) -> bool {
        self.内部
    }
}

/// tex.web のページ組立の大域変数（page_so_far・page_max_depth・page_contents）。
/// \pagegoal などの内部値が読み書きする。値は原典の scaled（i32）だが、
/// 組立中の計算を溢れさせないため i64 で持つ。
#[derive(Debug, Clone, Default)]
pub struct ページ状態 {
    /// page_so_far[0..7]。目標・合計・伸び4種・縮み・深さ。
    pub(crate) 寸法: [i64; 8],
    /// page_max_depth。
    pub(crate) 最大深さ: i64,
    /// page_contents が empty（空）でない。
    pub(crate) 内容あり: bool,
}

impl ページ状態 {
    /// tex.web の set_page_dimen の読み。空のページの page_goal は max_dimen。
    pub fn 値を読む(&self, 番号: usize) -> i32 {
        let 値 = if !self.内容あり && 番号 == 0 {
            i64::from(crate::処理::MAX_DIMEN)
        } else {
            self.寸法[番号]
        };
        値.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}

/// tex.web の interaction。値を大きくするほど対話が増える。
/// 原典と同じく eqtb ではなく大域変数なので、グループ復元の対象にしない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 対話程度 {
    /// batch_mode。すべての停止と端末出力を省く。
    バッチ,
    /// nonstop_mode。すべての停止を省く。
    非停止,
    /// scroll_mode。誤りごとの停止を省く。
    巻取り,
    /// error_stop_mode。誤りのたびに停止する。
    エラー停止,
}

impl 対話程度 {
    /// 原典の数値（batch_mode=0..error_stop_mode=3）と形式の保存用。
    pub fn 番号(self) -> i32 {
        match self {
            Self::バッチ => 0,
            Self::非停止 => 1,
            Self::巻取り => 2,
            Self::エラー停止 => 3,
        }
    }
    /// 原典の範囲検査（batch_mode..error_stop_mode）。
    pub fn 番号から(番号: i32) -> Option<Self> {
        match 番号 {
            0 => Some(Self::バッチ),
            1 => Some(Self::非停止),
            2 => Some(Self::巻取り),
            3 => Some(Self::エラー停止),
            _ => None,
        }
    }
}

/// tex.web の last_item の chr_code。直近の項目を内部値として読む。
/// 原典の int_val（\lastpenalty）・dimen_val（\lastkern）・glue_val
/// （\lastskip）は、現在のリストの末尾を走査器へ渡す仕組みがまだないため
/// 未対応。ここでは \inputlineno と \badness を持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 最終項目種 {
    /// input_line_no_code。現在の入力行番号。
    入力行番号,
    /// badness_code。最後に詰めた箱の不満度（last_badness）。
    不満度,
}

/// tex.web の fi_or_else の chr_code。条件の区切り。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 条件区切り種 {
    /// \fi。
    Fi,
    /// \or。\ifcase の枝を進める。
    Or,
    /// \else。
    Else,
}

/// tex.web の convert の chr_code。\number などの変換命令の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 変換種 {
    /// string_code=2。次のトークンを展開せずに読み、その表記を文字にする。
    文字列,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 原始命令 {
    字体定義,
    /// \nullfont。文字を持たない字体を選ぶ。
    空字体選択,
    /// \fontdimen。字体のパラメータを読む・書く。
    字体寸法代入,
    箱出力,
    横箱,
    縦箱,
    /// \raise と \lower。真なら \raise（上へ）。
    上下移動(bool),
    /// \moveleft と \moveright。真なら \moveleft（左へ）。
    左右移動(bool),
    横跳び,
    縦跳び,
    横fil,
    横fill,
    横ss,
    縦fil,
    縦fill,
    縦ss,
    カーン,
    横罫,
    縦罫,
    終了,
    空操作,
    境界抑制,
    段落,
    定義,
    大域定義,
    意味複写,
    大域指定,
    長引数指定,
    /// \outer。外側の制御綴としてマクロ定義を修飾する。
    外側指定,
    即時,
    /// \batchmode・\nonstopmode・\scrollmode・\errorstopmode。
    対話設定(対話程度),
    開出力,
    書出力,
    閉出力,
    /// \special。DVI の xxx 命令として出す内容を読む。
    特別,
    文字分類代入,
    整数代入(整数パラメタ),
    寸法代入(寸法パラメタ),
    グルー代入(グルーパラメタ),
    /// \output・\everypar などのトークン列表パラメタへの代入。
    トークン列表代入(トークン列表パラメタ),
    罰金,
    /// textfont / scriptfont / scriptscriptfont。
    数式フォント代入(数式字体種),
    /// \mathcode。
    数式コード代入,
    /// \lccode。小文字への対応表。
    小文字コード代入,
    /// \mathchar。
    数式文字,
    /// \mathchardef。制御綴に数式文字を結び付ける。
    数式文字定義,
    /// \mathchardef で作った数式文字。tex.web の math_given で、chr に値を持つ。
    数式文字指定(i32),
    /// \chardef。制御綴に文字コードを結び付ける。
    文字定義,
    /// \chardef で作った文字。tex.web の char_given で、chr に値を持つ。
    文字指定(i32),
    /// \mathord などの分類付き原子。
    数式原子(数式原子種),
    /// \over・\atop・\above。
    分数(分数種),
    /// \overwithdelims・\atopwithdelims・\abovewithdelims。
    区切り分数(分数種),
    /// \mathchoice。四つの mlist を様式に応じて選ぶ。
    数式選択,
    /// \eqno と \leqno。真なら \leqno。
    式番号(bool),
    /// \displaystyle などの様式指定。
    数式様式(i32),
    /// \mkern。
    数式カーン,
    /// \mskip。
    数式グルー,
    /// \thinmuskip などの mu 付きグルー代入。
    数式グルー代入(グルーパラメタ),
    /// \nonscript。
    非スクリプト,
    /// \limits・\nolimits・\displaylimits。
    限界指定(数式限界種),
    /// \overline。
    上線,
    /// \underline。
    下線,
    /// \left と \right。真なら \left。
    左右区切り(bool),
    /// \radical。根号の区切りと被開方を読む。
    根号,
    /// \mathaccent。
    数式アクセント,
    /// \vcenter。
    中央揃え,
    /// \delimiter。27ビットの区切りコードを読む。
    区切り文字,
    /// \delcode。
    区切りコード代入,
    /// \skewchar。
    スキュー文字代入,
    /// \hyphenchar。
    ハイフン文字代入,
    /// \hyphenation。例外辞書へ語を入れる（tex.web の hyph_data・new_hyph_exceptions）。
    ハイフン例外追加,
    /// \patterns。三分木へパターンを入れる（tex.web の hyph_data・new_patterns）。
    パターン追加,
    /// \char。文字番号を読んで文字として扱う（tex.web の char_num）。
    文字番号,
    /// \dump。INITEX で形式を保存して終わる。
    形式出力,
    /// \expandafter。次のトークンの展開を先に行う。
    展開後,
    /// \noexpand。次のトークンを一度だけ展開しない。
    展開抑制,
    /// \csname。展開した名前から制御綴を作る。
    制綴名,
    /// \endcsname。\csname の名前を終える。
    制綴名終,
    /// \edef。本文を展開して定義する。
    展開定義,
    /// \xdef。本文を展開して大域に定義する。
    大域展開定義,
    /// \if などの条件判定。
    条件(条件種),
    /// \fi・\or・\else。
    条件区切り(条件区切り種),
    /// \count・\dimen・\skip・\muskip・\toks。
    レジスタ(レジスタ種),
    /// \countdef などで作る、番号を固定したレジスタ参照。
    レジスタ代入(レジスタ種, u8),
    /// \countdef などの定義。
    レジスタ定義(レジスタ種),
    /// \advance・\multiply・\divide。
    レジスタ演算(レジスタ演算種),
    /// \setbox。
    箱代入,
    /// \box。箱レジスタを取り出して空にする。
    箱取り出し,
    /// \copy。箱レジスタを複写する。
    箱複写,
    /// \wd・\ht・\dp。
    箱寸法(箱寸法種),
    /// \the。内部値をトークン列へ展開する。
    展開値,
    /// \string などの convert。引数のトークンを文字列へ変える。
    変換(変換種),
    /// tex.web の last_item。\inputlineno・\badness。
    最終項目(最終項目種),
    /// \show。次のトークンの意味を表示する。
    表示,
    /// \showthe。次の内部値を表示する。
    値表示,
    /// \message。引数を展開して表示する。
    メッセージ,
    /// tex.web の set_page_dimen。\pagegoal などの内部値と、alter_page_so_far の代入。
    ページ寸法(usize),
}

#[derive(Debug, Clone)]
pub enum 意味 {
    未定義,
    原始(原始命令),
    字体(usize),
    マクロ(Rc<マクロ定義>),
    文字(char, 文字分類),
    空白,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct 復元枠 {
    定義: HashMap<String, Option<意味>>,
    字体: Option<Option<usize>>,
    文字分類: HashMap<u8, 文字分類>,
    整数: HashMap<整数パラメタ, i32>,
    寸法: HashMap<寸法パラメタ, i32>,
    グルー: HashMap<グルーパラメタ, グルー仕様>,
    トークン列表: HashMap<トークン列表パラメタ, Option<Rc<Vec<入力片>>>>,
    数式フォント: HashMap<(u8, usize), Option<usize>>,
    数式コード: HashMap<u8, i32>,
    区切りコード: HashMap<u8, i32>,
    小文字コード: HashMap<u8, u8>,
    レジスタ: HashMap<(レジスタ種, u8), レジスタ値>,
}

/// tex.web の eqtb のうち count_base 以降のレジスタ（各256個）。
#[derive(Debug, Clone)]
pub(crate) struct レジスタ表 {
    pub(crate) 整数: Vec<i32>,
    pub(crate) 寸法: Vec<i32>,
    pub(crate) グルー: Vec<グルー仕様>,
    pub(crate) 数式グルー: Vec<グルー仕様>,
    pub(crate) トークン: Vec<Option<Rc<Vec<入力片>>>>,
    pub(crate) 箱: Vec<Option<箱>>,
}

impl レジスタ表 {
    pub(crate) fn 新規() -> Self {
        Self {
            整数: vec![0; 256],
            寸法: vec![0; 256],
            グルー: vec![ゼログルー(); 256],
            数式グルー: vec![ゼログルー(); 256],
            トークン: vec![None; 256],
            箱: vec![None; 256],
        }
    }
    fn 得る(&self, 種: レジスタ種, 番号: u8) -> レジスタ値 {
        let n = usize::from(番号);
        match 種 {
            レジスタ種::整数 => レジスタ値::整数(self.整数[n]),
            レジスタ種::寸法 => レジスタ値::寸法(self.寸法[n]),
            レジスタ種::グルー => レジスタ値::グルー(self.グルー[n]),
            レジスタ種::数式グルー => レジスタ値::グルー(self.数式グルー[n]),
            レジスタ種::トークン => {
                レジスタ値::トークン(self.トークン[n].clone())
            }
            レジスタ種::箱 => レジスタ値::箱(self.箱[n].clone()),
        }
    }
    fn 置く(&mut self, 種: レジスタ種, 番号: u8, 値: レジスタ値) {
        let n = usize::from(番号);
        match (種, 値) {
            (レジスタ種::整数, レジスタ値::整数(v)) => self.整数[n] = v,
            (レジスタ種::寸法, レジスタ値::寸法(v)) => self.寸法[n] = v,
            (レジスタ種::グルー, レジスタ値::グルー(v)) => self.グルー[n] = v,
            (レジスタ種::数式グルー, レジスタ値::グルー(v)) => {
                self.数式グルー[n] = v
            }
            (レジスタ種::トークン, レジスタ値::トークン(v)) => {
                self.トークン[n] = v
            }
            (レジスタ種::箱, レジスタ値::箱(v)) => self.箱[n] = v,
            _ => unreachable!("レジスタの種類と値が一致しません"),
        }
    }
}

/// tex.web の hyph_size。\hyphenation の例外辞書の容量（素数307）。
pub const ハイフン表の大きさ: usize = 307;

/// tex.web の hyph_word・hyph_list・hyph_count。\hyphenation の例外辞書。
///
/// 原典と同じ順序付きハッシュ表（Amble--Knuth）で、語は文字の列の末尾に
/// 言語コードを足したバイト列、位置列は語中のハイフン位置である。
/// 表は 0〜hyph_size の 308 枠を持ち、ハッシュは 0〜hyph_size-1 を回る。
/// 空の語は hyph_word=0 に対応する。
#[derive(Debug, Clone)]
pub struct ハイフン例外表 {
    語: Vec<Vec<u8>>,
    位置列: Vec<Vec<u8>>,
    数: usize,
}

impl Default for ハイフン例外表 {
    fn default() -> Self {
        Self {
            語: vec![Vec::new(); ハイフン表の大きさ + 1],
            位置列: vec![Vec::new(); ハイフン表の大きさ + 1],
            数: 0,
        }
    }
}

/// tex.web の文字列の比較（長さが短いほど小さく、同じ長さなら辞書順）。
fn 語として小さいか以下(左: &[u8], 右: &[u8]) -> bool {
    (左.len(), 左) <= (右.len(), 右)
}

impl ハイフン例外表 {
    /// 辞書に入っている語の数（hyph_count）。
    pub fn 語数(&self) -> usize {
        self.数
    }

    /// 表の枠を順に並べる。(語, 位置列) の対で、空の枠は飛ばす。
    pub fn 一覧(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.語
            .iter()
            .zip(&self.位置列)
            .filter(|(語, _)| !語.is_empty())
            .map(|(語, 位置列)| (語.as_slice(), 位置列.as_slice()))
    }

    /// tex.web の @<Insert the (p)pair (s,p) into the exception table@>。
    /// 語のハッシュから線形に下りながら、順序を保つように入れ替える。
    pub fn 入れる(&mut self, 語: Vec<u8>, 位置列: Vec<u8>) -> 結果<()> {
        if self.数 == ハイフン表の大きさ {
            return Err(エラー::新規(
                "TeXの容量を超えました: ハイフン例外辞書が307語を超えました",
            ));
        }
        let mut h = 0usize;
        for &文字 in &語 {
            h = (h + h + usize::from(文字)) % ハイフン表の大きさ;
        }
        self.数 += 1;
        let mut 語 = 語;
        let mut 位置列 = 位置列;
        while !self.語[h].is_empty() {
            if 語として小さいか以下(&self.語[h], &語) {
                std::mem::swap(&mut self.語[h], &mut 語);
                std::mem::swap(&mut self.位置列[h], &mut 位置列);
            }
            h = if h > 0 { h - 1 } else { ハイフン表の大きさ };
        }
        self.語[h] = 語;
        self.位置列[h] = 位置列;
        Ok(())
    }
}

/// tex.web の trie_size。\patterns の三分木の容量。
pub const 三分木の大きさ: usize = 8000;

/// tex.web の trie_op_size。パターンの演算表の容量。
pub const 演算表の大きさ: usize = 500;

/// tex.web の trie_c・trie_o・trie_l・trie_r・trie_ptr と、
/// hyf_distance・hyf_num・hyf_next・trie_used・trie_op_hash・trie_op_lang・
/// trie_op_val・trie_op_ptr をまとめた、\patterns の三分木。
///
/// 原典と同じく eqtb ではなく大域変数なので、グループ復元の対象にしない。
/// いまは new_patterns が作る連結三分木までを移植し、trie_not_ready を
/// 偽にする init_trie（共通部分木の圧縮と連続表への詰込み）は
/// ハイフネーションの段で入れる。
#[derive(Debug, Clone)]
pub struct ハイフンパターン表 {
    /// tex.web の trie_not_ready。
    準備中: bool,
    /// trie_c。節点が照合する文字。
    文字: Vec<u8>,
    /// trie_o。節点で行う演算（min_quarterword は 0 で「なし」）。
    演算: Vec<u8>,
    /// trie_l。左の部分木（同じ親の最初の子）。
    左: Vec<u16>,
    /// trie_r。右の兄弟。
    右: Vec<u16>,
    /// trie_ptr。連結三分木の節点数。
    節点: usize,
    /// hyf_distance。演算のハイフン位置（語尾からの距離）。
    距離: Vec<u8>,
    /// hyf_num。演算のハイフン段階。
    番号: Vec<u8>,
    /// hyf_next。同じ位置に続く演算。
    次: Vec<u8>,
    /// trie_op_lang。演算の言語。
    言語: Vec<u8>,
    /// trie_op_val。言語内での演算値。
    値: Vec<u8>,
    /// trie_used。言語ごとに使った最大の演算値。
    使用: [u8; 256],
    /// trie_op_hash。演算の三つ組と言語から演算番号を引く表。
    /// 原典の添字は -演算表の大きさ〜演算表の大きさなので、位置を足して持つ。
    ハッシュ: Vec<u16>,
    /// trie_op_ptr。演算表の使用数。
    演算数: usize,
}

impl Default for ハイフンパターン表 {
    fn default() -> Self {
        Self {
            準備中: true,
            文字: vec![0; 三分木の大きさ + 1],
            演算: vec![0; 三分木の大きさ + 1],
            左: vec![0; 三分木の大きさ + 1],
            右: vec![0; 三分木の大きさ + 1],
            節点: 0,
            距離: vec![0; 演算表の大きさ + 1],
            番号: vec![0; 演算表の大きさ + 1],
            次: vec![0; 演算表の大きさ + 1],
            言語: vec![0; 演算表の大きさ + 1],
            値: vec![0; 演算表の大きさ + 1],
            使用: [0; 256],
            ハッシュ: vec![0; 演算表の大きさ * 2 + 1],
            演算数: 0,
        }
    }
}

impl ハイフンパターン表 {
    /// tex.web の trie_not_ready。偽なら \patterns は「Too late」になる。
    pub fn 準備中(&self) -> bool {
        self.準備中
    }

    /// 連結三分木の節点数（trie_ptr）。
    pub fn 節点数(&self) -> usize {
        self.節点
    }

    /// 演算表の使用数（trie_op_ptr）。
    pub fn 演算数(&self) -> usize {
        self.演算数
    }

    /// tex.web の new_trie_op。同じ三つ組と言語の演算が既にあればその値を返し、
    /// なければ距離・番号・継続を演算表へ足して、言語内の値を返す。
    pub(crate) fn 新演算(
        &mut self,
        言語: u8,
        距離: u8,
        番号: u8,
        継続: u8,
    ) -> 結果<u8> {
        let 幅 = 演算表の大きさ as i64;
        let mut h = (i64::from(番号)
            + 313 * i64::from(距離)
            + 361 * i64::from(継続)
            + 1009 * i64::from(言語))
        .abs()
            % (幅 + 幅)
            - 幅;
        loop {
            let 位置 = (h + 幅) as usize;
            let 既存 = usize::from(self.ハッシュ[位置]);
            if 既存 == 0 {
                if self.演算数 == 演算表の大きさ {
                    return Err(エラー::新規(
                        "TeXの容量を超えました: パターンの演算表が500個を超えました",
                    ));
                }
                let 値 = self.使用[usize::from(言語)];
                if 値 == u8::MAX {
                    return Err(エラー::新規(
                        "TeXの容量を超えました: 一つの言語のパターン演算が255個を超えました",
                    ));
                }
                self.演算数 += 1;
                let 値 = 値 + 1;
                self.使用[usize::from(言語)] = 値;
                self.距離[self.演算数] = 距離;
                self.番号[self.演算数] = 番号;
                self.次[self.演算数] = 継続;
                self.言語[self.演算数] = 言語;
                self.ハッシュ[位置] = self.演算数 as u16;
                self.値[self.演算数] = 値;
                return Ok(値);
            }
            if self.距離[既存] == 距離
                && self.番号[既存] == 番号
                && self.次[既存] == 継続
                && self.言語[既存] == 言語
            {
                return Ok(self.値[既存]);
            }
            h = if h > -幅 { h - 1 } else { 幅 };
        }
    }

    /// tex.web の @<Insert a new pattern into the linked trie@>。
    /// 言語を先頭にした文字列を三分木へ入れ、既に同じ終端があれば真を返す。
    pub(crate) fn 入れる(
        &mut self,
        言語: u8,
        パターン: &[u8],
        演算値: u8,
    ) -> 結果<bool> {
        let mut q = 0usize;
        for l in 0..=パターン.len() {
            let c = if l == 0 { 言語 } else { パターン[l - 1] };
            let mut p = usize::from(self.左[q]);
            let mut 最初の子 = true;
            while p != 0 && c > self.文字[p] {
                q = p;
                p = usize::from(self.右[q]);
                最初の子 = false;
            }
            if p == 0 || c < self.文字[p] {
                if self.節点 == 三分木の大きさ {
                    return Err(エラー::新規(
                        "TeXの容量を超えました: パターンの三分木が8000節点を超えました",
                    ));
                }
                self.節点 += 1;
                let 新 = self.節点;
                self.右[新] = p as u16;
                self.左[新] = 0;
                if 最初の子 {
                    self.左[q] = 新 as u16;
                } else {
                    self.右[q] = 新 as u16;
                }
                self.文字[新] = c;
                self.演算[新] = 0;
                p = 新;
            }
            q = p;
        }
        let 重複 = self.演算[q] != 0;
        self.演算[q] = 演算値;
        Ok(重複)
    }
}

#[derive(Debug, Clone)]
pub struct 状態 {
    pub(crate) 定義表: HashMap<String, 意味>,
    pub(crate) 現在字体: Option<usize>,
    pub(crate) 分類表: 文字分類表,
    pub(crate) 復元列: Vec<復元枠>,
    pub(crate) 整数値: HashMap<整数パラメタ, i32>,
    pub(crate) 寸法値: HashMap<寸法パラメタ, i32>,
    pub(crate) グルー値: HashMap<グルーパラメタ, グルー仕様>,
    /// tex.web の local_base 以降のトークン列表パラメータ。未定義は載せない。
    pub(crate) トークン列表値: HashMap<トークン列表パラメタ, Rc<Vec<入力片>>>,
    /// tex.web の math_font_base。族と大きさごとの字体。
    pub(crate) 数式フォント: [[Option<usize>; 3]; 16],
    /// tex.web の font_id_text。字体番号ごとの凍結識別子の名前。
    /// 空字体（null_font）の名前は "nullfont" で、ここには入れない。
    pub(crate) 字体識別名: HashMap<usize, String>,
    /// tex.web の math_code。文字ごとの数式コード。
    pub(crate) 数式コード: [i32; 256],
    /// tex.web の del_code。文字ごとの区切りコード。
    pub(crate) 区切りコード: [i32; 256],
    /// tex.web の lc_code。文字ごとの小文字。
    pub(crate) 小文字コード: [u8; 256],
    /// tex.web の count_base〜box_base+255 のレジスタ。
    pub(crate) レジスタ: レジスタ表,
    /// tex.web の mode。実行器が意味の入れ子に合わせて更新する。
    pub(crate) 現在モード: モード,
    /// tex.web の last_badness。最後に hpack/vpackage した箱の不満度。
    /// eqtb ではないのでグループ復元の対象にしない。
    pub(crate) 最終不満度: i32,
    /// tex.web の mag_set。最初に倍率を使ったときの値を固定する。
    /// eqtb ではない大域変数で、形式には保存しない。
    pub(crate) 倍率固定: i32,
    /// tex.web の interaction。eqtb ではない大域変数。
    pub(crate) 対話程度: 対話程度,
    /// tex.web の page_so_far などのページ組立の大域変数。
    pub(crate) ページ: ページ状態,
    /// tex.web の hyph_word・hyph_list・hyph_count。\hyphenation の例外辞書。
    /// ハイフン表は eqtb ではなく大域変数なので、グループ復元の対象にしない。
    pub(crate) ハイフン例外: ハイフン例外表,
    /// tex.web の trie と演算表。\patterns の三分木。
    /// これも eqtb ではなく大域変数なので、グループ復元の対象にしない。
    /// 節点の表は大きいので、状態の大きさを増やさないよう箱に入れる。
    pub(crate) ハイフンパターン: Box<ハイフンパターン表>,
}

impl 状態 {
    pub fn 新規() -> Self {
        use 原始命令::*;
        let 定義表 = [
            ("font", 字体定義),
            ("nullfont", 空字体選択),
            ("fontdimen", 字体寸法代入),
            ("shipout", 箱出力),
            ("hbox", 横箱),
            ("vbox", 縦箱),
            ("raise", 上下移動(true)),
            ("lower", 上下移動(false)),
            ("moveleft", 左右移動(true)),
            ("moveright", 左右移動(false)),
            ("hskip", 横跳び),
            ("vskip", 縦跳び),
            ("hfil", 横fil),
            ("hfill", 横fill),
            ("hss", 横ss),
            ("vfil", 縦fil),
            ("vfill", 縦fill),
            ("vss", 縦ss),
            ("kern", カーン),
            ("hrule", 横罫),
            ("vrule", 縦罫),
            ("end", 終了),
            ("dump", 形式出力),
            ("relax", 空操作),
            ("noboundary", 境界抑制),
            ("par", 段落),
            ("def", 定義),
            ("gdef", 大域定義),
            ("let", 意味複写),
            ("global", 大域指定),
            ("long", 長引数指定),
            ("outer", 外側指定),
            ("immediate", 即時),
            ("batchmode", 対話設定(対話程度::バッチ)),
            ("nonstopmode", 対話設定(対話程度::非停止)),
            ("scrollmode", 対話設定(対話程度::巻取り)),
            ("errorstopmode", 対話設定(対話程度::エラー停止)),
            ("openout", 開出力),
            ("write", 書出力),
            ("closeout", 閉出力),
            ("special", 特別),
            ("catcode", 文字分類代入),
            ("penalty", 罰金),
            ("mathcode", 数式コード代入),
            ("lccode", 小文字コード代入),
            ("textfont", 数式フォント代入(数式字体種::本文)),
            ("scriptfont", 数式フォント代入(数式字体種::スクリプト)),
            (
                "scriptscriptfont",
                数式フォント代入(数式字体種::スクリプトスクリプト),
            ),
            ("mathchar", 数式文字),
            ("mathchardef", 数式文字定義),
            ("chardef", 文字定義),
            ("mathord", 数式原子(数式原子種::通常)),
            ("mathop", 数式原子(数式原子種::演算子)),
            ("mathbin", 数式原子(数式原子種::二項)),
            ("mathrel", 数式原子(数式原子種::関係)),
            ("mathopen", 数式原子(数式原子種::開き)),
            ("mathclose", 数式原子(数式原子種::閉じ)),
            ("mathpunct", 数式原子(数式原子種::句読点)),
            ("mathinner", 数式原子(数式原子種::内部)),
            ("over", 分数(分数種::上)),
            ("atop", 分数(分数種::重ね)),
            ("above", 分数(分数種::幅指定)),
            ("overwithdelims", 区切り分数(分数種::上)),
            ("atopwithdelims", 区切り分数(分数種::重ね)),
            ("abovewithdelims", 区切り分数(分数種::幅指定)),
            ("mathchoice", 数式選択),
            ("eqno", 式番号(false)),
            ("leqno", 式番号(true)),
            ("displaystyle", 数式様式(0)),
            ("textstyle", 数式様式(2)),
            ("scriptstyle", 数式様式(4)),
            ("scriptscriptstyle", 数式様式(6)),
            ("mkern", 数式カーン),
            ("mskip", 数式グルー),
            ("nonscript", 非スクリプト),
            ("limits", 限界指定(数式限界種::上下)),
            ("nolimits", 限界指定(数式限界種::横)),
            ("displaylimits", 限界指定(数式限界種::通常)),
            ("overline", 上線),
            ("underline", 下線),
            ("left", 左右区切り(true)),
            ("right", 左右区切り(false)),
            ("radical", 根号),
            ("mathaccent", 数式アクセント),
            ("vcenter", 中央揃え),
            ("delimiter", 区切り文字),
            ("delcode", 区切りコード代入),
            ("skewchar", スキュー文字代入),
            ("hyphenchar", ハイフン文字代入),
            ("hyphenation", ハイフン例外追加),
            ("patterns", パターン追加),
            ("char", 文字番号),
            ("fam", 整数代入(整数パラメタ::現在族)),
            ("endlinechar", 整数代入(整数パラメタ::行末文字)),
            ("escapechar", 整数代入(整数パラメタ::退避文字)),
            ("newlinechar", 整数代入(整数パラメタ::改行文字)),
            ("defaulthyphenchar", 整数代入(整数パラメタ::既定ハイフン文字)),
            ("defaultskewchar", 整数代入(整数パラメタ::既定スキュー文字)),
            ("binoppenalty", 整数代入(整数パラメタ::二項罰)),
            ("relpenalty", 整数代入(整数パラメタ::関係罰)),
            ("predisplaypenalty", 整数代入(整数パラメタ::表示前罰)),
            ("postdisplaypenalty", 整数代入(整数パラメタ::表示後罰)),
            ("delimiterfactor", 整数代入(整数パラメタ::区切り因子)),
            ("floatingpenalty", 整数代入(整数パラメタ::浮動罰)),
            ("holdinginserts", 整数代入(整数パラメタ::保持挿入)),
            ("mag", 整数代入(整数パラメタ::倍率)),
            ("lefthyphenmin", 整数代入(整数パラメタ::左ハイフン最小)),
            ("righthyphenmin", 整数代入(整数パラメタ::右ハイフン最小)),
            ("showboxbreadth", 整数代入(整数パラメタ::箱表示幅)),
            ("showboxdepth", 整数代入(整数パラメタ::箱表示深さ)),
            ("tracingstats", 整数代入(整数パラメタ::追跡統計)),
            ("tracinglostchars", 整数代入(整数パラメタ::追跡失字)),
            ("tracingparagraphs", 整数代入(整数パラメタ::追跡段落)),
            ("tracingpages", 整数代入(整数パラメタ::追跡ページ)),
            ("time", 整数代入(整数パラメタ::時刻)),
            ("day", 整数代入(整数パラメタ::日)),
            ("month", 整数代入(整数パラメタ::月)),
            ("year", 整数代入(整数パラメタ::年)),
            ("language", 整数代入(整数パラメタ::言語)),
            ("output", トークン列表代入(トークン列表パラメタ::出力)),
            ("everypar", トークン列表代入(トークン列表パラメタ::毎段落)),
            ("everymath", トークン列表代入(トークン列表パラメタ::毎数式)),
            ("everydisplay", トークン列表代入(トークン列表パラメタ::毎表示)),
            ("everyhbox", トークン列表代入(トークン列表パラメタ::毎横箱)),
            ("everyvbox", トークン列表代入(トークン列表パラメタ::毎縦箱)),
            ("everyjob", トークン列表代入(トークン列表パラメタ::毎仕事)),
            ("everycr", トークン列表代入(トークン列表パラメタ::毎改行)),
            ("errhelp", トークン列表代入(トークン列表パラメタ::誤り助言)),
            ("thinmuskip", 数式グルー代入(グルーパラメタ::数式細間隔)),
            ("medmuskip", 数式グルー代入(グルーパラメタ::数式中間隔)),
            ("thickmuskip", 数式グルー代入(グルーパラメタ::数式太間隔)),
            ("mathsurround", 寸法代入(寸法パラメタ::数式周囲)),
            ("scriptspace", 寸法代入(寸法パラメタ::スクリプト間隔)),
            ("delimitershortfall", 寸法代入(寸法パラメタ::区切り不足)),
            ("abovedisplayskip", グルー代入(グルーパラメタ::表示上前)),
            ("belowdisplayskip", グルー代入(グルーパラメタ::表示下前)),
            (
                "abovedisplayshortskip",
                グルー代入(グルーパラメタ::表示上短),
            ),
            (
                "belowdisplayshortskip",
                グルー代入(グルーパラメタ::表示下短),
            ),
            ("pretolerance", 整数代入(整数パラメタ::予備許容度)),
            ("tolerance", 整数代入(整数パラメタ::許容度)),
            ("linepenalty", 整数代入(整数パラメタ::行罰)),
            ("hyphenpenalty", 整数代入(整数パラメタ::ハイフン罰)),
            ("exhyphenpenalty", 整数代入(整数パラメタ::明示ハイフン罰)),
            ("adjdemerits", 整数代入(整数パラメタ::隣接不満度)),
            (
                "doublehyphendemerits",
                整数代入(整数パラメタ::二重ハイフン不満度),
            ),
            (
                "finalhyphendemerits",
                整数代入(整数パラメタ::最終ハイフン不満度),
            ),
            ("looseness", 整数代入(整数パラメタ::緩さ)),
            ("clubpenalty", 整数代入(整数パラメタ::孤児罰)),
            ("widowpenalty", 整数代入(整数パラメタ::寡婦罰)),
            ("interlinepenalty", 整数代入(整数パラメタ::行間罰)),
            ("brokenpenalty", 整数代入(整数パラメタ::破断罰)),
            ("displaywidowpenalty", 整数代入(整数パラメタ::表示寡婦罰)),
            ("hsize", 寸法代入(寸法パラメタ::行幅)),
            ("parindent", 寸法代入(寸法パラメタ::段落字下げ)),
            ("lineskiplimit", 寸法代入(寸法パラメタ::行送り制限)),
            ("emergencystretch", 寸法代入(寸法パラメタ::緊急伸び)),
            ("vsize", 寸法代入(寸法パラメタ::ページ高さ)),
            ("maxdepth", 寸法代入(寸法パラメタ::最大深さ)),
            ("splitmaxdepth", 寸法代入(寸法パラメタ::分割最大深さ)),
            ("boxmaxdepth", 寸法代入(寸法パラメタ::箱最大深さ)),
            ("topskip", グルー代入(グルーパラメタ::トップスキップ)),
            (
                "splittopskip",
                グルー代入(グルーパラメタ::分割トップスキップ),
            ),
            ("parskip", グルー代入(グルーパラメタ::段落前)),
            ("baselineskip", グルー代入(グルーパラメタ::行間)),
            ("lineskip", グルー代入(グルーパラメタ::行スキップ)),
            ("leftskip", グルー代入(グルーパラメタ::左余白)),
            ("rightskip", グルー代入(グルーパラメタ::右余白)),
            ("parfillskip", グルー代入(グルーパラメタ::段落末)),
            ("即時", 即時),
            ("開出力", 開出力),
            ("書出力", 書出力),
            ("閉出力", 閉出力),
            ("特別", 特別),
            ("expandafter", 展開後),
            ("noexpand", 展開抑制),
            ("csname", 制綴名),
            ("endcsname", 制綴名終),
            ("edef", 展開定義),
            ("xdef", 大域展開定義),
            ("if", 条件(条件種::文字)),
            ("ifcat", 条件(条件種::分類)),
            ("ifnum", 条件(条件種::整数)),
            ("ifdim", 条件(条件種::寸法)),
            ("ifodd", 条件(条件種::奇数)),
            ("ifvmode", 条件(条件種::縦モード)),
            ("ifhmode", 条件(条件種::横モード)),
            ("ifmmode", 条件(条件種::数式モード)),
            ("ifinner", 条件(条件種::内部)),
            ("ifx", 条件(条件種::同一)),
            ("ifeof", 条件(条件種::終端)),
            ("iftrue", 条件(条件種::真)),
            ("iffalse", 条件(条件種::偽)),
            ("ifcase", 条件(条件種::場合分け)),
            ("ifvoid", 条件(条件種::空箱)),
            ("ifhbox", 条件(条件種::横箱)),
            ("ifvbox", 条件(条件種::縦箱)),
            ("fi", 条件区切り(条件区切り種::Fi)),
            ("or", 条件区切り(条件区切り種::Or)),
            ("else", 条件区切り(条件区切り種::Else)),
            ("count", レジスタ(レジスタ種::整数)),
            ("dimen", レジスタ(レジスタ種::寸法)),
            ("skip", レジスタ(レジスタ種::グルー)),
            ("muskip", レジスタ(レジスタ種::数式グルー)),
            ("toks", レジスタ(レジスタ種::トークン)),
            ("countdef", レジスタ定義(レジスタ種::整数)),
            ("dimendef", レジスタ定義(レジスタ種::寸法)),
            ("skipdef", レジスタ定義(レジスタ種::グルー)),
            ("muskipdef", レジスタ定義(レジスタ種::数式グルー)),
            ("toksdef", レジスタ定義(レジスタ種::トークン)),
            ("advance", レジスタ演算(レジスタ演算種::加算)),
            ("multiply", レジスタ演算(レジスタ演算種::乗算)),
            ("divide", レジスタ演算(レジスタ演算種::除算)),
            ("setbox", 箱代入),
            ("box", 箱取り出し),
            ("copy", 箱複写),
            ("wd", 箱寸法(箱寸法種::幅)),
            ("ht", 箱寸法(箱寸法種::高さ)),
            ("dp", 箱寸法(箱寸法種::深さ)),
            ("the", 展開値),
            ("string", 変換(変換種::文字列)),
            ("inputlineno", 最終項目(最終項目種::入力行番号)),
            ("badness", 最終項目(最終項目種::不満度)),
            ("show", 表示),
            ("showthe", 値表示),
            ("message", メッセージ),
            ("pagegoal", ページ寸法(0)),
            ("pagetotal", ページ寸法(1)),
            ("pagestretch", ページ寸法(2)),
            ("pagefilstretch", ページ寸法(3)),
            ("pagefillstretch", ページ寸法(4)),
            ("pagefilllstretch", ページ寸法(5)),
            ("pageshrink", ページ寸法(6)),
            ("pagedepth", ページ寸法(7)),
            ("字体", 字体定義),
            ("空字体", 空字体選択),
            ("字体寸法", 字体寸法代入),
            ("出力", 箱出力),
            ("横箱", 横箱),
            ("縦箱", 縦箱),
            ("横跳び", 横跳び),
            ("縦跳び", 縦跳び),
            ("カーン", カーン),
            ("横罫", 横罫),
            ("縦罫", 縦罫),
            ("終了", 終了),
            ("形式出力", 形式出力),
            ("定義", 定義),
            ("大域定義", 大域定義),
            ("別名", 意味複写),
        ]
        .into_iter()
        .map(|(名前, 命令)| (名前.to_owned(), 意味::原始(命令)))
        .chain([(" ".to_owned(), 意味::空白)])
        .collect();
        Self {
            定義表,
            現在字体: None,
            分類表: 文字分類表::新規(),
            復元列: Vec::new(),
            整数値: HashMap::new(),
            寸法値: HashMap::new(),
            グルー値: HashMap::new(),
            トークン列表値: HashMap::new(),
            数式フォント: [[None; 3]; 16],
            字体識別名: HashMap::new(),
            数式コード: std::array::from_fn(|k| 既定数式コード(k as u8)),
            区切りコード: std::array::from_fn(|k| 既定区切りコード(k as u8)),
            小文字コード: 既定小文字コード(),
            レジスタ: レジスタ表::新規(),
            現在モード: モード::縦(),
            最終不満度: 0,
            倍率固定: 0,
            // tex.web の初期値は error_stop_mode。
            対話程度: 対話程度::エラー停止,
            ページ: ページ状態::default(),
            ハイフン例外: ハイフン例外表::default(),
            ハイフンパターン: Box::new(ハイフンパターン表::default()),
        }
    }
    /// tex.web の interaction。
    pub fn 対話程度(&self) -> 対話程度 {
        self.対話程度
    }
    /// \batchmode などの代入。原典と同じく大域変数なので復元しない。
    pub fn 対話程度を設定(&mut self, 程度: 対話程度) {
        self.対話程度 = 程度;
    }
    /// tex.web の set_page_dimen の読み。
    pub fn ページ値を読む(&self, 番号: usize) -> i32 {
        self.ページ.値を読む(番号)
    }
    /// tex.web の alter_page_so_far。
    pub fn ページ値を設定(&mut self, 番号: usize, 値: i32) {
        self.ページ.寸法[番号] = i64::from(値);
    }
    /// tex.web の hyph_word・hyph_list・hyph_count。
    pub fn ハイフン例外(&self) -> &ハイフン例外表 {
        &self.ハイフン例外
    }
    /// tex.web の trie と演算表。
    pub fn ハイフンパターン(&self) -> &ハイフンパターン表 {
        &self.ハイフンパターン
    }
    /// tex.web の new_hyph_exceptions が例外を辞書へ入れる。
    pub(crate) fn ハイフン例外を入れる(
        &mut self,
        語: Vec<u8>,
        位置列: Vec<u8>,
    ) -> 結果<()> {
        self.ハイフン例外.入れる(語, 位置列)
    }
    /// 現在のモード（tex.web の mode）。
    pub fn モード(&self) -> モード {
        self.現在モード
    }
    /// 現在のモードを設定する。モードは保存スタックに入らない。
    pub fn モードを設定(&mut self, モード: モード) {
        self.現在モード = モード;
    }
    /// tex.web の last_badness。
    pub fn 最終不満度(&self) -> i32 {
        self.最終不満度
    }
    /// hpack/vpackage の直後に last_badness を更新する。
    pub fn 最終不満度を設定(&mut self, 値: i32) {
        self.最終不満度 = 値;
    }
    /// 初期定義の中から、原始命令に対応する標準名を選ぶ。
    /// 形式の保存・読戻しで、原始命令を名前で往復させるために使う。
    pub fn 原始命令の名前(命令: 原始命令) -> Option<String> {
        let 標準 = Self::新規();
        標準
            .定義表
            .iter()
            .filter(|(_, 値)| matches!(値, 意味::原始(候補) if *候補 == 命令))
            .map(|(名前, _)| 名前.clone())
            .min()
    }
    /// 初期定義の標準名から原始命令を引く。
    pub fn 名前から原始命令(名前: &str) -> Option<原始命令> {
        match Self::新規().定義表.get(名前) {
            Some(意味::原始(命令)) => Some(*命令),
            _ => None,
        }
    }
    /// 整数パラメータを代入する原始命令の標準名。
    pub fn 整数パラメタの名前(パラメタ: 整数パラメタ) -> Option<String> {
        let 標準 = Self::新規();
        標準
            .定義表
            .iter()
            .filter_map(|(名前, 値)| match 値 {
                意味::原始(原始命令::整数代入(候補)) if *候補 == パラメタ => {
                    Some(名前.clone())
                }
                _ => None,
            })
            .min()
    }
    /// 寸法パラメータを代入する原始命令の標準名。
    pub fn 寸法パラメタの名前(パラメタ: 寸法パラメタ) -> Option<String> {
        let 標準 = Self::新規();
        標準
            .定義表
            .iter()
            .filter_map(|(名前, 値)| match 値 {
                意味::原始(原始命令::寸法代入(候補)) if *候補 == パラメタ => {
                    Some(名前.clone())
                }
                _ => None,
            })
            .min()
    }
    /// グルーパラメータを代入する原始命令の標準名。
    /// `\thinmuskip` のように数式グルー代入で入るものも同じ表に入る。
    pub fn グルーパラメタの名前(パラメタ: グルーパラメタ) -> Option<String> {
        let 標準 = Self::新規();
        標準
            .定義表
            .iter()
            .filter_map(|(名前, 値)| match 値 {
                意味::原始(原始命令::グルー代入(候補) | 原始命令::数式グルー代入(候補))
                    if *候補 == パラメタ =>
                {
                    Some(名前.clone())
                }
                _ => None,
            })
            .min()
    }
    pub fn 整数(&self, パラメタ: 整数パラメタ) -> i32 {
        self.整数値
            .get(&パラメタ)
            .copied()
            .unwrap_or_else(|| パラメタ.既定値())
    }
    pub fn 整数を設定(&mut self, パラメタ: 整数パラメタ, 値: i32, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.整数.remove(&パラメタ);
            }
        } else {
            let 前 = self.整数(パラメタ);
            if let Some(枠) = self.復元列.last_mut() {
                枠.整数.entry(パラメタ).or_insert(前);
            }
        }
        self.整数値.insert(パラメタ, 値);
    }
    pub fn 寸法(&self, パラメタ: 寸法パラメタ) -> i32 {
        self.寸法値
            .get(&パラメタ)
            .copied()
            .unwrap_or_else(|| パラメタ.既定値())
    }
    pub fn 寸法を設定(&mut self, パラメタ: 寸法パラメタ, 値: i32, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.寸法.remove(&パラメタ);
            }
        } else {
            let 前 = self.寸法(パラメタ);
            if let Some(枠) = self.復元列.last_mut() {
                枠.寸法.entry(パラメタ).or_insert(前);
            }
        }
        self.寸法値.insert(パラメタ, 値);
    }
    pub fn グルー(&self, パラメタ: グルーパラメタ) -> グルー仕様 {
        self.グルー値
            .get(&パラメタ)
            .copied()
            .unwrap_or_else(ゼログルー)
    }
    pub fn グルーを設定(
        &mut self, パラメタ: グルーパラメタ, 値: グルー仕様, 大域: bool
    ) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.グルー.remove(&パラメタ);
            }
        } else {
            let 前 = self.グルー(パラメタ);
            if let Some(枠) = self.復元列.last_mut() {
                枠.グルー.entry(パラメタ).or_insert(前);
            }
        }
        self.グルー値.insert(パラメタ, 値);
    }
    /// tex.web の equiv(...) が指すトークン列表。未定義（null）は None。
    pub fn トークン列表(&self, パラメタ: トークン列表パラメタ) -> Option<Rc<Vec<入力片>>> {
        self.トークン列表値.get(&パラメタ).cloned()
    }
    /// トークン列表パラメータへの代入。局所代入はグループ終了時に復元する。
    pub fn トークン列表を設定(
        &mut self,
        パラメタ: トークン列表パラメタ,
        値: Option<Rc<Vec<入力片>>>,
        大域: bool,
    ) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.トークン列表.remove(&パラメタ);
            }
        } else if !self.復元列.is_empty() {
            let 前 = self.トークン列表(パラメタ);
            if let Some(枠) = self.復元列.last_mut() {
                枠.トークン列表.entry(パラメタ).or_insert(前);
            }
        }
        match 値 {
            Some(値) => {
                self.トークン列表値.insert(パラメタ, 値);
            }
            None => {
                self.トークン列表値.remove(&パラメタ);
            }
        }
    }
    /// 族と大きさに対応する数式字体。tex.web の fam_fnt。
    pub fn 数式フォント(&self, 族: u8, 大きさ: usize) -> Option<usize> {
        self.数式フォント
            .get(usize::from(族))
            .and_then(|字体群| 字体群.get(大きさ))
            .copied()
            .flatten()
    }
    pub fn 数式フォントを設定(
        &mut self,
        族: u8,
        大きさ: usize,
        値: Option<usize>,
        大域: bool,
    ) {
        let 鍵 = (族, 大きさ);
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.数式フォント.remove(&鍵);
            }
        } else {
            let 前 = self.数式フォント(族, 大きさ);
            if let Some(枠) = self.復元列.last_mut() {
                枠.数式フォント.entry(鍵).or_insert(前);
            }
        }
        self.数式フォント[usize::from(族)][大きさ] = 値;
    }
    /// tex.web の math_code。
    pub fn 数式コード(&self, 文字: u8) -> i32 {
        self.数式コード[usize::from(文字)]
    }
    pub fn 数式コードを設定(&mut self, 文字: u8, 値: i32, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.数式コード.remove(&文字);
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.数式コード
                .entry(文字)
                .or_insert(self.数式コード[usize::from(文字)]);
        }
        self.数式コード[usize::from(文字)] = 値;
    }
    /// tex.web の del_code。
    pub fn 区切りコード(&self, 文字: u8) -> i32 {
        self.区切りコード[usize::from(文字)]
    }
    pub fn 区切りコードを設定(&mut self, 文字: u8, 値: i32, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.区切りコード.remove(&文字);
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.区切りコード
                .entry(文字)
                .or_insert(self.区切りコード[usize::from(文字)]);
        }
        self.区切りコード[usize::from(文字)] = 値;
    }
    /// tex.web の lc_code。
    pub fn 小文字コード(&self, 文字: u8) -> u8 {
        self.小文字コード[usize::from(文字)]
    }
    pub fn 小文字コードを設定(&mut self, 文字: u8, 値: u8, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.小文字コード.remove(&文字);
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.小文字コード
                .entry(文字)
                .or_insert(self.小文字コード[usize::from(文字)]);
        }
        self.小文字コード[usize::from(文字)] = 値;
    }
    /// レジスタの値。トークンと箱は参照を複写して返す。
    pub fn レジスタ(&self, 種: レジスタ種, 番号: u8) -> レジスタ値 {
        self.レジスタ.得る(種, 番号)
    }
    /// レジスタへ代入する。局所代入はグループ終了時に復元する。
    pub fn レジスタを設定(
        &mut self, 種: レジスタ種, 番号: u8, 値: レジスタ値, 大域: bool
    ) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.レジスタ.remove(&(種, 番号));
            }
        } else if !self.復元列.is_empty() {
            let 前 = self.レジスタ.得る(種, 番号);
            if let Some(枠) = self.復元列.last_mut() {
                枠.レジスタ.entry((種, 番号)).or_insert(前);
            }
        }
        self.レジスタ.置く(種, 番号, 値);
    }
    /// 箱レジスタを空にして取り出す（\box）。原典と同じく復元の対象にしない。
    pub fn 箱を取り出す(&mut self, 番号: u8) -> Option<箱> {
        self.レジスタ.箱[usize::from(番号)].take()
    }
    /// 箱レジスタの中身（\copy）。
    pub fn 箱(&self, 番号: u8) -> Option<&箱> {
        self.レジスタ.箱[usize::from(番号)].as_ref()
    }
    /// 箱の寸法。空の箱は0。
    pub fn 箱寸法(&self, 番号: u8, 種: 箱寸法種) -> i32 {
        let Some(箱) = self.箱(番号) else {
            return 0;
        };
        match 種 {
            箱寸法種::幅 => 箱.幅,
            箱寸法種::高さ => 箱.高さ,
            箱寸法種::深さ => 箱.深さ,
        }
    }
    /// 箱の寸法を書き換える。原典の alter_box_dimen と同じく復元しない。
    pub fn 箱寸法を設定(&mut self, 番号: u8, 種: 箱寸法種, 値: i32) {
        let Some(箱) = self.レジスタ.箱[usize::from(番号)].as_mut() else {
            return;
        };
        match 種 {
            箱寸法種::幅 => 箱.幅 = 値,
            箱寸法種::高さ => 箱.高さ = 値,
            箱寸法種::深さ => 箱.深さ = 値,
        }
    }
    pub fn 解決(&self, 種類: &種別) -> 意味 {
        match 種類 {
            種別::制御綴(名前) => self.定義表.get(名前).cloned().unwrap_or(意味::未定義),
            種別::文字(文字, 分類) => 意味::文字(*文字, *分類),
            種別::空白 => 意味::空白,
            // 抑制印は展開入力の内部マーカーで、通常は生の取得で消費される。
            種別::抑制印 => 意味::原始(原始命令::空操作),
        }
    }
    pub fn 定義する(&mut self, 名前: String, 値: 意味, 大域: bool) {
        if 大域 {
            // 大域代入より前に保存された値を、どの外側グループでも復元しない。
            for 枠 in &mut self.復元列 {
                枠.定義.remove(&名前);
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.定義
                .entry(名前.clone())
                .or_insert_with(|| self.定義表.get(&名前).cloned());
        }
        self.定義表.insert(名前, 値);
    }
    pub fn 字体を選ぶ(&mut self, 字体: usize, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.字体 = None;
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.字体.get_or_insert(self.現在字体);
        }
        self.現在字体 = Some(字体);
    }
    /// \nullfont。現在字体を空字体（tex.web の null_font）へ戻す。
    pub fn 空字体を選ぶ(&mut self, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.字体 = None;
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.字体.get_or_insert(self.現在字体);
        }
        self.現在字体 = None;
    }
    pub fn 字体(&self) -> Option<usize> {
        self.現在字体
    }
    /// tex.web の new_font の common_ending が行う |font_id_text(f):=t|。
    /// 同じ字体に新しい識別子が付くと、記録する名前もその最新のものになる。
    pub fn 字体識別名を設定(&mut self, 字体: usize, 名前: &str) {
        self.字体識別名.insert(字体, 名前.to_owned());
    }
    /// tex.web の font_id_text(font_id_base+f)。空字体は "nullfont"。
    pub fn 字体識別名(&self, 字体: Option<usize>) -> &str {
        match 字体 {
            Some(字体) => self
                .字体識別名
                .get(&字体)
                .map(String::as_str)
                .unwrap_or("nullfont"),
            None => "nullfont",
        }
    }
    pub fn 文字分類(&self, 文字: char) -> 文字分類 {
        self.分類表.得る(文字)
    }
    pub fn 文字分類表(&self) -> &文字分類表 {
        &self.分類表
    }
    pub fn 文字分類を設定する(&mut self, 文字: u8, 分類: 文字分類, 大域: bool) {
        if 大域 {
            for 枠 in &mut self.復元列 {
                枠.文字分類.remove(&文字);
            }
        } else if let Some(枠) = self.復元列.last_mut() {
            枠.文字分類
                .entry(文字)
                .or_insert_with(|| self.分類表.得る(char::from(文字)));
        }
        self.分類表.設定する(文字, 分類);
    }
    pub fn 群に入る(&mut self) -> 結果<()> {
        if self.復元列.len() >= 64 {
            return Err(エラー::新規("グループの深さが試作上限64を超えました"));
        }
        self.復元列.push(復元枠::default());
        Ok(())
    }
    pub fn 群を出る(&mut self) -> 結果<()> {
        let 枠 = self
            .復元列
            .pop()
            .ok_or_else(|| エラー::新規("対応する開始グループがありません"))?;
        for (名前, 値) in 枠.定義 {
            match 値 {
                Some(値) => {
                    self.定義表.insert(名前, 値);
                }
                None => {
                    self.定義表.remove(&名前);
                }
            }
        }
        if let Some(字体) = 枠.字体 {
            self.現在字体 = 字体;
        }
        for (文字, 分類) in 枠.文字分類 {
            self.分類表.設定する(文字, 分類);
        }
        for (パラメタ, 値) in 枠.整数 {
            self.整数値.insert(パラメタ, 値);
        }
        for (パラメタ, 値) in 枠.寸法 {
            self.寸法値.insert(パラメタ, 値);
        }
        for (パラメタ, 値) in 枠.グルー {
            self.グルー値.insert(パラメタ, 値);
        }
        for (パラメタ, 値) in 枠.トークン列表 {
            match 値 {
                Some(値) => {
                    self.トークン列表値.insert(パラメタ, 値);
                }
                None => {
                    self.トークン列表値.remove(&パラメタ);
                }
            }
        }
        for ((族, 大きさ), 値) in 枠.数式フォント {
            self.数式フォント[usize::from(族)][大きさ] = 値;
        }
        for (文字, 値) in 枠.数式コード {
            self.数式コード[usize::from(文字)] = 値;
        }
        for (文字, 値) in 枠.区切りコード {
            self.区切りコード[usize::from(文字)] = 値;
        }
        for (文字, 値) in 枠.小文字コード {
            self.小文字コード[usize::from(文字)] = 値;
        }
        for ((種, 番号), 値) in 枠.レジスタ {
            self.レジスタ.置く(種, 番号, 値);
        }
        Ok(())
    }
    pub fn 群の深さ(&self) -> usize {
        self.復元列.len()
    }
}

/// tex.web の var_code。math_code が「現在の族を使う」ことを示す値。
pub const 可変族コード: i32 = 0o70000;

/// tex.web §234 の math_code 初期値。数字と英字は可変族、他は通常原子。
pub fn 既定数式コード(文字: u8) -> i32 {
    match 文字 {
        b'0'..=b'9' => 可変族コード + i32::from(文字),
        b'A'..=b'Z' | b'a'..=b'z' => 可変族コード + 0x100 + i32::from(文字),
        _ => i32::from(文字),
    }
}

/// tex.web §232 の del_code 初期値。`.` だけは null delimiter として 0。
pub fn 既定区切りコード(文字: u8) -> i32 {
    if 文字 == b'.' { 0 } else { -1 }
}

/// tex.web §232 の lc_code 初期値。英大文字と英小文字だけが小文字を指す。
pub fn 既定小文字コード() -> [u8; 256] {
    let mut 表 = [0; 256];
    for 大文字 in b'A'..=b'Z' {
        let 小文字 = 大文字 + (b'a' - b'A');
        表[usize::from(大文字)] = 小文字;
        表[usize::from(小文字)] = 小文字;
    }
    表
}
