//! mf.web §28の依存関係を対象とする試作。原典のfraction演算ではなく、有理数による消去を使う。
use super::{エラー, トークン, 値, 尺度, 数値, 次元, 結果, 記号};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct 有理数 {
    分子: i128,
    分母: i128,
}

fn 桁あふれ() -> エラー {
    エラー::新規("線形方程式の有理数演算が128ビットを超えました")
}
fn 最大公約数(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
impl 有理数 {
    const 零: Self = Self {
        分子: 0, 分母: 1
    };
    const 一: Self = Self {
        分子: 1, 分母: 1
    };
    fn 新規(mut 分子: i128, mut 分母: i128) -> 結果<Self> {
        if 分母 == 0 {
            return Err(エラー::新規("線形方程式で0除算が起きました"));
        }
        if 分母 < 0 {
            分子 = 分子.checked_neg().ok_or_else(桁あふれ)?;
            分母 = 分母.checked_neg().ok_or_else(桁あふれ)?;
        }
        let g = 最大公約数(分子.unsigned_abs(), 分母 as u128) as i128;
        Ok(Self {
            分子: 分子 / g,
            分母: 分母 / g,
        })
    }
    fn 丸め(self) -> 結果<i64> {
        let 大きさ = self.分子.unsigned_abs();
        let 分母 = self.分母 as u128;
        let 商 = 大きさ / 分母;
        let 余り = 大きさ % 分母;
        let 商 = 商 + u128::from(余り >= 分母 - 余り);
        let 商 = i128::try_from(商).map_err(|_| 桁あふれ())?;
        i64::try_from(if self.分子 < 0 { -商 } else { 商 })
            .map_err(|_| エラー::新規("線形方程式の解が64ビットを超えました"))
    }
    fn 負(self) -> 結果<Self> {
        Self::新規(self.分子.checked_neg().ok_or_else(桁あふれ)?, self.分母)
    }
    fn 足す(self, b: Self) -> 結果<Self> {
        let g = 最大公約数(self.分母 as u128, b.分母 as u128) as i128;
        let a倍率 = b.分母 / g;
        let b倍率 = self.分母 / g;
        Self::新規(
            self.分子
                .checked_mul(a倍率)
                .and_then(|a| b.分子.checked_mul(b倍率).and_then(|b| a.checked_add(b)))
                .ok_or_else(桁あふれ)?,
            self.分母.checked_mul(a倍率).ok_or_else(桁あふれ)?,
        )
    }
    fn 掛ける(self, b: Self) -> 結果<Self> {
        let g1 = 最大公約数(self.分子.unsigned_abs(), b.分母 as u128) as i128;
        let g2 = 最大公約数(b.分子.unsigned_abs(), self.分母 as u128) as i128;
        Self::新規(
            (self.分子 / g1)
                .checked_mul(b.分子 / g2)
                .ok_or_else(桁あふれ)?,
            (self.分母 / g2)
                .checked_mul(b.分母 / g1)
                .ok_or_else(桁あふれ)?,
        )
    }
    fn 割る(self, b: Self) -> 結果<Self> {
        self.掛ける(Self::新規(b.分母, b.分子)?)
    }
    /// 絶対値の比較。mf.web の linear_eq は最大の係数を持つ変数を選ぶ。
    fn 絶対比較(self, b: Self) -> std::cmp::Ordering {
        (self.分子.abs() * b.分母).cmp(&(b.分子.abs() * self.分母))
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct 系 {
    行: BTreeMap<String, 線形式>,
    次の補間係数: u64,
    次の旧変数: u64,
    成分付きの点: BTreeSet<String>,
    /// mf.web の `find_variable` が作った独立変数。値は未確定で、
    /// 等式に入るまで自由な未知数として残る。
    独立: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct 線形式 {
    定数: 有理数,
    係数: BTreeMap<String, 有理数>,
}
impl 線形式 {
    fn 定数(値: i64) -> Self {
        Self {
            定数: 有理数 {
                分子: i128::from(値),
                分母: 1,
            },
            係数: BTreeMap::new(),
        }
    }
    fn 変数(名前: String) -> Self {
        Self {
            定数: 有理数::零,
            係数: BTreeMap::from([(名前, 有理数::一)]),
        }
    }
    fn 倍(mut self, 倍率: 有理数) -> 結果<Self> {
        self.定数 = self.定数.掛ける(倍率)?;
        for 値 in self.係数.values_mut() {
            *値 = 値.掛ける(倍率)?;
        }
        self.係数.retain(|_, 値| *値 != 有理数::零);
        Ok(self)
    }
    fn 足す(mut self, b: Self) -> 結果<Self> {
        self.定数 = self.定数.足す(b.定数)?;
        for (名前, 値) in b.係数 {
            let a = self.係数.get(&名前).copied().unwrap_or(有理数::零);
            let 新値 = a.足す(値)?;
            if 新値 == 有理数::零 {
                self.係数.remove(&名前);
            } else {
                self.係数.insert(名前, 新値);
            }
        }
        if self.係数.len() > 128 {
            return Err(エラー::新規(
                "線形方程式の未知数が試作上限128を超えました",
            ));
        }
        Ok(self)
    }
    fn 乗除(self, b: Self, 割る: bool) -> 結果<Self> {
        let 尺度比 = 有理数 {
            分子: i128::from(尺度),
            分母: 1,
        };
        if 割る {
            if !b.係数.is_empty() {
                return Err(エラー::新規("未知数による除算は線形ではありません"));
            }
            return self.倍(尺度比.割る(b.定数)?);
        }
        if b.係数.is_empty() {
            self.倍(b.定数.割る(尺度比)?)
        } else if self.係数.is_empty() {
            b.倍(self.定数.割る(尺度比)?)
        } else {
            Err(エラー::新規("未知数同士の積は線形ではありません"))
        }
    }
}
impl 系 {
    pub(super) fn 引数の一次式(
        &self,
        入力: &[(トークン, usize)],
        変数: &BTreeMap<String, 値>,
    ) -> 結果<線形式> {
        let mut 解析 = 解析 {
            入力,
            位置: 0,
            変数,
            既存: &self.行,
            成分付きの点: &self.成分付きの点,
            補間番号: 0,
            簡約を止める: 0,
        };
        let 式 = 解析.加減()?;
        if 解析.位置 != 入力.len() {
            return Err(エラー::新規(
                "未知数を含むexpr引数は一次式にしてください",
            ));
        }
        Ok(式)
    }

    fn 既存の式を代入(&self, mut 式: 線形式) -> 結果<線形式> {
        for (軸, 基底) in &self.行 {
            if let Some(値) = 式.係数.get(軸).copied() {
                式 = 式.足す(基底.clone().倍(値.負()?)?)?;
            }
        }
        Ok(式)
    }

    /// 式に含まれる軸を、既存の行の代入で閉じるまで簡約する。
    /// グループ式の戻り値を一次式として読むときに使う。
    pub(super) fn 式を簡約(&self, mut 式: 線形式) -> 結果<線形式> {
        let mut 回数 = 0;
        while let Some((軸, 基底)) = self
            .行
            .iter()
            .find(|(軸, _)| 式.係数.contains_key(*軸))
            .map(|(軸, 基底)| (軸.clone(), 基底.clone()))
        {
            回数 += 1;
            if 回数 > self.行.len().saturating_mul(4) + 16 {
                return Err(エラー::新規("線形方程式の依存関係が巡回しています"));
            }
            let 係数 = 式.係数[&軸];
            式 = 式.足す(基底.倍(係数.負()?)?)?;
        }
        Ok(式)
    }

    /// 式を既存の行と既知の変数で簡約し、定数になればその値。
    /// mf.web の比較は known なカプセルを定数として扱う。
    pub(super) fn 引数の確定値(
        &self,
        式: &線形式,
        変数: &BTreeMap<String, 値>,
    ) -> 結果<Option<数値>> {
        let mut 式 = self.既存の式を代入(式.clone())?;
        for (名前, 係数) in std::mem::take(&mut 式.係数) {
            match 変数.get(&名前) {
                Some(値::数値(数値 {
                    値,
                    次元: 次元::スカラー,
                })) => {
                    式.定数 = 式.定数.足す(係数.掛ける(有理数 {
                        分子: i128::from(*値),
                        分母: 1,
                    })?)?;
                }
                _ => {
                    式.係数.insert(名前, 係数);
                }
            }
        }
        if 式.係数.is_empty() {
            Ok(Some(数値::スカラー(式.定数.丸め()?)))
        } else {
            Ok(None)
        }
    }

    /// 名前が方程式系から確定できるならその値。系に無い名前は `None` ではなく
    /// 空の式として扱われ、係数が残るので `None` になる。
    /// 既知の変数は定数として代入する（mf.web では known なカプセル）。
    pub(super) fn 名前の確定値(
        &self,
        名前: &str,
        変数: &BTreeMap<String, 値>,
    ) -> 結果<Option<数値>> {
        self.引数の確定値(&線形式::変数(名前.to_owned()), 変数)
    }

    pub(super) fn 新しい値を結ぶ(
        &mut self,
        名前: &str,
        mut 右: 線形式,
    ) -> 結果<BTreeMap<String, 数値>> {
        let mut 更新 = self.clone();
        let 旧値が必要 = 右.係数.contains_key(名前)
            || 更新
                .行
                .values()
                .any(|行| 行.係数.len() > 1 && 行.係数.contains_key(名前));
        if 旧値が必要 {
            let 旧名 = format!("\0旧座標{}", 更新.次の旧変数);
            更新.次の旧変数 = 更新.次の旧変数.checked_add(1).ok_or_else(桁あふれ)?;
            let 改名 = |式: &mut 線形式| {
                if let Some(係数) = 式.係数.remove(名前) {
                    式.係数.insert(旧名.clone(), 係数);
                }
            };
            改名(&mut 右);
            for 行 in 更新.行.values_mut() {
                改名(行);
            }
            if let Some(旧行) = 更新.行.remove(名前) {
                更新.行.insert(旧名, 旧行);
            }
        } else {
            更新.行.remove(名前);
        }
        let 行 = 線形式::変数(名前.to_owned()).足す(右.倍(有理数::一.負()?)?)?;
        let 解 = 更新.行を追加(vec![行])?;
        *self = 更新;
        Ok(解)
    }

    pub(super) fn 成分付き(&self, 名前: &str) -> bool {
        self.成分付きの点.contains(名前)
    }
    pub(super) fn 成分を登録(&mut self, 名前: &str) {
        self.成分付きの点.insert(名前.to_owned());
    }
    pub(super) fn 点を忘れる(&mut self, 名前: &str) -> 結果<()> {
        if self.成分付き(名前) {
            let mut 更新 = self.clone();
            for 軸 in ['x', 'y'] {
                更新.忘れる(&成分名(名前, 軸))?;
            }
            更新.成分付きの点.remove(名前);
            *self = 更新;
        }
        Ok(())
    }

    pub(super) fn 含む(&self, 名前: &str) -> bool {
        self.独立.contains(名前)
            || self.行.contains_key(名前)
            || self.行.values().any(|行| 行.係数.contains_key(名前))
    }

    /// mf.web の `find_variable`。未定義の名前を数値型の独立変数として作り、
    /// 初期値は null（未確定）のままにする。既に意味があれば何もしない。
    pub(super) fn 未知数を作る(&mut self, 名前: &str) {
        if !self.含む(名前) {
            self.独立.insert(名前.to_owned());
        }
    }

    /// 一次式に現れる名前。
    pub(super) fn 式の名前(式: &線形式) -> BTreeSet<String> {
        式.係数.keys().cloned().collect()
    }
    /// save 用。未解決の連立に含まれていても行を外す（グループ終了で戻る）。
    pub(super) fn 退避(&mut self, 名前: &str) {
        self.行.remove(名前);
    }

    /// グループ終了時の選択的復元。mf.web の unsave と同じく、save した名前だけを
    /// 元の意味へ戻し、それ以外の名前でグループ内に作られた方程式は残す。
    pub(super) fn グループを終える(
        &mut self,
        元: &Self,
        保存名: &[(String, String)],
    ) -> 結果<BTreeMap<String, 数値>> {
        let mut 更新 = self.clone();
        let mut 解 = BTreeMap::new();
        // mf.web の unsave は保存スタックを逆順に戻す。
        for (名前, 識別子) in 保存名.iter().rev() {
            更新.新しい行を外す(名前, &元.行);
            // save の時に退避した古い意味を元の名前に戻す。
            更新.改名(識別子, 名前);
            更新.成分付きの点.remove(名前);
            if 元.成分付きの点.contains(名前) {
                更新.成分付きの点.insert(名前.clone());
            }
            // グループ内で find_variable が作った変数は、save されていれば
            // 元の「未定義」へ戻る（保存されていなければ残る）。
            if !元.独立.contains(名前) {
                更新.独立.remove(名前);
            }
        }
        // 確定した行は mf.web の known と同じく連立から外し、値を残す。
        // 名前付きの解は呼出し側が変数表へ入れる（保存した名前は除く）。
        for (名前, 行) in 更新.行.clone() {
            if 行.係数.len() == 1 {
                更新.行.remove(&名前);
                if !名前.starts_with('\0')
                    && !保存名.iter().any(|(保存, _)| 保存 == &名前)
                {
                    解.insert(名前, 数値::スカラー(行.定数.負()?.丸め()?));
                }
            }
        }
        *self = 更新;
        Ok(解)
    }

    /// save 用。名前の現在の意味を内部の識別子へ退避し、その識別子を返す。
    /// mf.web の save は古いカプセルを保存して新しいカプセルを作るので、
    /// 以降の方程式は新しい名前を参照し、古い行は識別子のまま残る。
    pub(super) fn 保存する(&mut self, 名前: &str) -> String {
        let 識別子 = format!("\0保存{}_{}", self.次の旧変数, 名前);
        self.次の旧変数 = self.次の旧変数.saturating_add(1);
        self.改名(名前, &識別子);
        識別子
    }

    fn 改名(&mut self, 元: &str, 先: &str) {
        if let Some(行) = self.行.remove(元) {
            self.行.insert(先.to_owned(), 行);
        }
        for 行 in self.行.values_mut() {
            if let Some(係数) = 行.係数.remove(元) {
                行.係数.insert(先.to_owned(), 係数);
            }
        }
    }

    /// save された名前について、save の後に作られた行を取り除く。
    /// mf.web では save が新しいカプセルを作るので、後から作られた依存関係は
    /// 復元時に切り離される。save の前にあった行は元の名前を参照したまま残る。
    fn 新しい行を外す(&mut self, 名前: &str, 元の行: &BTreeMap<String, 線形式>) {
        // save で消えた名前の行は、今あるものはすべて save 後の新しい意味。
        self.行.remove(名前);
        let 外す: Vec<String> = self
            .行
            .iter()
            .filter(|(軸, 行)| !元の行.contains_key(*軸) && 行.係数.contains_key(名前))
            .map(|(軸, _)| 軸.clone())
            .collect();
        for 軸 in 外す {
            self.行.remove(&軸);
        }
    }

    pub(super) fn 忘れる(&mut self, 名前: &str) -> 結果<()> {
        if self
            .行
            .values()
            .any(|行| 行.係数.contains_key(名前) && 行.係数.len() > 1)
        {
            return Err(エラー::新規(format!(
                "未解決の方程式に含まれる変数は再宣言・代入できません: {名前}"
            )));
        }
        self.行.remove(名前);
        Ok(())
    }
    pub(super) fn 追加(
        &mut self,
        入力: &[(トークン, usize)],
        変数: &BTreeMap<String, 値>,
    ) -> 結果<BTreeMap<String, 数値>> {
        let mut 解析 = 解析 {
            入力,
            位置: 0,
            変数,
            既存: &self.行,
            成分付きの点: &self.成分付きの点,
            補間番号: self.次の補間係数,
            簡約を止める: 0,
        };
        let mut 左 = 解析.加減()?;
        let mut 新行 = Vec::new();
        while 解析.取る(記号::等号) {
            let 右 = 解析.加減()?;
            新行.push(左.足す(右.clone().倍(有理数::一.負()?)?)?);
            左 = 右;
        }
        if 新行.is_empty() || 解析.位置 != 入力.len() {
            return Err(エラー::新規("線形方程式には数値式と=が必要です"));
        }
        let 補間番号 = 解析.補間番号;
        let 解 = self.行を追加(新行)?;
        self.次の補間係数 = 補間番号;
        Ok(解)
    }

    pub(super) fn 座標対を追加(
        &mut self,
        入力: &[(トークン, usize)],
        変数: &BTreeMap<String, 値>,
    ) -> 結果<BTreeMap<String, 数値>> {
        let mut 更新 = self.clone();
        let mut 解析 = 解析 {
            入力,
            位置: 0,
            変数,
            既存: &self.行,
            成分付きの点: &self.成分付きの点,
            補間番号: 更新.次の補間係数,
            簡約を止める: 0,
        };
        let mut 左 = 解析.座標対()?;
        let mut 等式群 = Vec::new();
        while 解析.取る(記号::等号) {
            let 右 = 解析.座標対()?;
            等式群.push((左, 右.clone()));
            左 = 右;
        }
        // mf.web の do_equation は右から左へ等式を作り、座標対は y 成分、
        // 次に x 成分の順に線形式へ入れる。
        let mut 行 = Vec::new();
        for (左, 右) in 等式群.into_iter().rev() {
            for (a, b) in 左.into_iter().zip(右.iter()).rev() {
                行.push(a.足す(b.clone().倍(有理数::一.負()?)?)?);
            }
        }
        if 行.is_empty() || 解析.位置 != 入力.len() {
            return Err(エラー::新規("座標対の等式に余分なトークンがあります"));
        }
        更新.次の補間係数 = 解析.補間番号;
        let 解 = 更新.行を追加(行)?;
        *self = 更新;
        Ok(解)
    }

    fn 行を追加(&mut self, 新行: Vec<線形式>) -> 結果<BTreeMap<String, 数値>> {
        let mut 更新 = self.clone();
        for mut 行 in 新行 {
            // 既存の行は自分自身の軸以外の軸を含まない（不変条件）。軸を置き換えた
            // 結果として別の軸が現れても、その軸の行を代入し続けて不変条件へ戻す。
            // 行の依存関係は非巡回なので、各軸はたかだか一度ずつ消える。
            let mut 置換回数 = 0_usize;
            while let Some((軸, 基底)) = 更新
                .行
                .iter()
                .find(|(軸, _)| 行.係数.contains_key(*軸))
                .map(|(軸, 基底)| (軸.clone(), 基底.clone()))
            {
                置換回数 += 1;
                if 置換回数 > 更新.行.len().saturating_mul(4) + 16 {
                    return Err(エラー::新規(
                        "線形方程式の依存関係が巡回しています",
                    ));
                }
                let 係数 = 行.係数[&軸];
                行 = 行.足す(基底.倍(係数.負()?)?)?;
            }
            let Some((軸, 係数)) = 行
                .係数
                .iter()
                .reduce(|最大, 次| {
                    if 次.1.絶対比較(*最大.1).is_gt() {
                        次
                    } else {
                        最大
                    }
                })
                .map(|(k, v)| (k.clone(), *v))
            else {
                if 行.定数 != 有理数::零 {
                    return Err(エラー::新規("線形方程式が矛盾しています"));
                }
                continue;
            };
            行 = 行.倍(有理数::一.割る(係数)?)?;
            for 基底 in 更新.行.values_mut() {
                if let Some(係数) = 基底.係数.get(&軸).copied() {
                    *基底 = 基底.clone().足す(行.clone().倍(係数.負()?)?)?;
                }
            }
            更新.行.insert(軸, 行);
            let 未知数: BTreeSet<_> = 更新.行.values().flat_map(|行| 行.係数.keys()).collect();
            if 未知数.len() > 128 {
                return Err(エラー::新規(
                    "線形方程式の未知数が試作上限128を超えました",
                ));
            }
            if 更新.行.len() > 128 {
                return Err(エラー::新規(
                    "線形方程式の行数が試作上限128を超えました",
                ));
            }
        }
        let mut 既知 = BTreeMap::new();
        for (名前, 行) in &更新.行 {
            if 行.係数.len() == 1 && !名前.starts_with('\0') {
                let 定数 = 行.定数.負()?;
                既知.insert(名前.clone(), 数値::スカラー(定数.丸め()?));
            }
        }
        *self = 更新;
        Ok(既知)
    }
}

pub(super) fn 成分名(名前: &str, 軸: char) -> String {
    // 入力の識別子には現れない区切り。whateverとは別に、確定値を呼出し側へ渡す。
    format!("\u{1f}{軸}{名前}")
}

struct 解析<'a> {
    入力: &'a [(トークン, usize)],
    位置: usize,
    変数: &'a BTreeMap<String, 値>,
    既存: &'a BTreeMap<String, 線形式>,
    成分付きの点: &'a BTreeSet<String>,
    補間番号: u64,
    /// floor の引数など、原典が依存リストのまま扱う式では行を代入しない。
    簡約を止める: usize,
}
impl 解析<'_> {
    fn 取る(&mut self, 記号: 記号) -> bool {
        if self
            .入力
            .get(self.位置)
            .is_some_and(|(t, _)| *t == トークン::記号(記号))
        {
            self.位置 += 1;
            true
        } else {
            false
        }
    }
    fn 座標対(&mut self) -> 結果<[線形式; 2]> {
        let mut 左 = self.座標対の項()?;
        loop {
            let 引く = if self.取る(記号::足す) {
                false
            } else if self.取る(記号::引く) {
                true
            } else {
                break;
            };
            let [x, y] = self.座標対の項()?;
            let [a, b] = 左;
            左 = if 引く {
                [
                    a.足す(x.倍(有理数::一.負()?)?)?,
                    b.足す(y.倍(有理数::一.負()?)?)?,
                ]
            } else {
                [a.足す(x)?, b.足す(y)?]
            };
        }
        Ok(左)
    }

    fn 座標対の項(&mut self) -> 結果<[線形式; 2]> {
        let [x, y] = self.座標対の基本()?;
        if !matches!(self.入力.get(self.位置), Some((トークン::識別子(名前), _)) if 名前 == "rotated")
        {
            return Ok([x, y]);
        }
        self.位置 += 1;
        // rotated (式) と rotated 式 の両方を受ける。
        let 括弧 = self.取る(記号::左括弧);
        let Some((項目, 位置)) = self.入力.get(self.位置) else {
            return Err(エラー::新規("回転には既知の角度が必要です"));
        };
        let 角度 = match 項目 {
            トークン::数(値) => Some(*値),
            トークン::評価値(値) => match 値.as_ref() {
                値::数値(数値) => Some(*数値),
                _ => None,
            },
            トークン::識別子(名前) => match self.変数.get(名前) {
                Some(値::数値(値)) => Some(*値),
                _ => None,
            },
            _ => None,
        }
        .ok_or_else(|| エラー::新規("回転には既知の角度が必要です").位置付き(*位置))?;
        if 角度.次元 == 次元::長さ {
            return Err(エラー::新規("回転に長さは使えません").位置付き(*位置));
        }
        self.位置 += 1;
        if 括弧 {
            self.必須(記号::右括弧)?;
        }
        let (正弦, 余弦) = (角度.値 as f64 / 尺度 as f64).to_radians().sin_cos();
        let 係数 =
            |値: f64| 有理数::新規((値 * 尺度 as f64).round() as i128, i128::from(尺度));
        let s = 係数(正弦)?;
        let c = 係数(余弦)?;
        Ok([
            x.clone().倍(c)?.足す(y.clone().倍(s.負()?)?)?,
            x.倍(s)?.足す(y.倍(c)?)?,
        ])
    }

    fn 座標対の基本(&mut self) -> 結果<[線形式; 2]> {
        // `(mid_width-crisp)*dir theta` のような「数値式 × ベクトル」を読む。
        // 数値式として読めなければ元へ戻して座標対の解析を続ける。
        let 開始位置 = self.位置;
        let 開始補間 = self.補間番号;
        // whatever は出現ごとに独立した未知数なので、通常の数値とは分けて
        // 下の whatever 専用の枝で読む。
        let whatever = matches!(
            self.入力.get(self.位置),
            Some((トークン::識別子(名前), _)) if 名前 == "whatever"
        );
        if !whatever
            && let Ok(係数) = self.単項()
            && self.取る(記号::掛ける)
        {
            let [x, y] = self.座標対の項()?;
            return Ok([x.乗除(係数.clone(), false)?, y.乗除(係数, false)?]);
        }
        self.位置 = 開始位置;
        self.補間番号 = 開始補間;
        if self.取る(記号::左括弧) {
            let 保存 = self.位置;
            if let Ok(x) = self.加減()
                && self.取る(記号::カンマ)
            {
                let y = self.加減()?;
                self.必須(記号::右括弧)?;
                return Ok([x, y]);
            }
            self.位置 = 保存;
            let 点 = self.座標対()?;
            self.必須(記号::右括弧)?;
            return Ok(点);
        }
        if let Some((トークン::評価値(値), _)) = self.入力.get(self.位置)
            && let 値::点(点) | 値::ベクトル(点) | 値::対(点) = 値.as_ref()
        {
            self.位置 += 1;
            return Ok([線形式::定数(点.x), 線形式::定数(点.y)]);
        }
        // z[d] は添字付きの座標。補間の比率 z[...] より先に読む。
        if matches!(self.入力.get(self.位置), Some((トークン::識別子(名前), _)) if 名前 == "z")
            && matches!(self.入力.get(self.位置 + 1), Some((トークン::記号(記号::その他(記号)), _)) if 記号 == "[")
        {
            self.位置 += 2;
            let 添字 = self.加減()?;
            if !添字.係数.is_empty() {
                return Err(エラー::新規("zの添字は既知にしてください"));
            }
            let 添字 = 添字.定数.丸め()?;
            self.必須(記号::その他("]".into()))?;
            return Ok([
                self.名前の線形式(&format!("x[{添字}]"))?,
                self.名前の線形式(&format!("y[{添字}]"))?,
            ]);
        }
        let 開始 = self.位置;
        if !matches!(self.入力.get(self.位置), Some((トークン::識別子(名前), _)) if 名前 == "whatever")
            && let Ok(比率) = self.基本()
            && self.取る(記号::その他("[".into()))
        {
            let [ax, ay] = self.座標対()?;
            self.必須(記号::カンマ)?;
            let [bx, by] = self.座標対()?;
            self.必須(記号::その他("]".into()))?;
            let 補間 = |a: 線形式, b: 線形式| {
                let 差 = b.足す(a.clone().倍(有理数::一.負()?)?)?;
                a.足す(比率.clone().乗除(差, false)?)
            };
            return Ok([補間(ax, bx)?, 補間(ay, by)?]);
        }
        self.位置 = 開始;
        let Some((トークン::識別子(名前), 位置)) = self.入力.get(self.位置).cloned() else {
            return Err(エラー::新規("座標対または点の名前が必要です"));
        };
        self.位置 += 1;
        if let Some((端, 横)) = super::ペン端の変数(&名前)
            && let Some(値::数値(数値 {
                値: 量,
                次元: 次元::スカラー,
            })) = self.変数.get(端)
        {
            let [x, y] = self.座標対の基本()?;
            return if 横 {
                Ok([x.足す(線形式::定数(*量))?, y])
            } else {
                Ok([x, y.足す(線形式::定数(*量))?])
            };
        }
        // point t of p のような既知の時刻の点取得を座標対として読む。
        if 名前 == "point" {
            let 時刻 = self.加減()?;
            if !時刻.係数.is_empty() {
                return Err(エラー::新規("pointの時刻は既知にしてください").位置付き(位置));
            }
            let 時刻 = 時刻.定数.丸め()?;
            match self.入力.get(self.位置) {
                Some((トークン::識別子(of), _)) if of == "of" => self.位置 += 1,
                _ => {
                    return Err(エラー::新規("pointの後にはofが必要です").位置付き(位置));
                }
            }
            let Some((トークン::識別子(経路名), 経路位置)) = self.入力.get(self.位置).cloned()
            else {
                return Err(エラー::新規("ofの後には経路が必要です").位置付き(位置));
            };
            self.位置 += 1;
            let Some(値::経路(経路, _)) = self.変数.get(&経路名) else {
                return Err(エラー::新規(format!("経路ではありません: {経路名}"))
                    .位置付き(経路位置));
            };
            let 点 = super::経路上の点(経路, 時刻)?;
            return Ok([線形式::定数(点.x), 線形式::定数(点.y)]);
        }
        // plain の `vardef dir primary d = right rotated d enddef` を、
        // 方程式の解析でも同じ (cos d, sin d) として読む。
        if 名前 == "dir" {
            let 角度 = self.加減()?;
            if !角度.係数.is_empty() {
                return Err(エラー::新規("dirの角度は既知にしてください").位置付き(位置));
            }
            let 角度 = 角度.定数.丸め()?;
            let (正弦, 余弦) = (角度 as f64 / 尺度 as f64).to_radians().sin_cos();
            let 丸め = |値: f64| (値 * 尺度 as f64).round() as i64;
            return Ok([線形式::定数(丸め(余弦)), 線形式::定数(丸め(正弦))]);
        }
        if 名前 == "whatever" {
            let 係数 = 線形式::変数(format!("\0補間{}", self.補間番号));
            self.補間番号 = self.補間番号.checked_add(1).ok_or_else(桁あふれ)?;
            if self.取る(記号::掛ける) {
                let [x, y] = self.座標対の項()?;
                return Ok([
                    係数.clone().乗除(self.既知の方向(x, 位置)?, false)?,
                    係数.乗除(self.既知の方向(y, 位置)?, false)?,
                ]);
            }
            self.必須(記号::その他("[".into()))?;
            let [ax, ay] = self.座標対()?;
            self.必須(記号::カンマ)?;
            let [bx, by] = self.座標対()?;
            self.必須(記号::その他("]".into()))?;
            let 補間 = |a: 線形式, b: 線形式| {
                let 差 = b.足す(a.clone().倍(有理数::一.負()?)?)?;
                let 差 = self.既知の方向(差, 位置)?;
                a.足す(係数.clone().乗除(差, false)?)
            };
            return Ok([補間(ax, bx)?, 補間(ay, by)?]);
        }
        if self.成分付きの点.contains(&名前) {
            return Ok([
                self.名前の線形式(&成分名(&名前, 'x'))?,
                self.名前の線形式(&成分名(&名前, 'y'))?,
            ]);
        }
        if let Some(値::点(点) | 値::ベクトル(点) | 値::対(点)) = self.変数.get(&名前) {
            return Ok([線形式::定数(点.x), 線形式::定数(点.y)]);
        }
        if let Some(接尾辞) = super::座標接尾辞(&名前, 'z') {
            return Ok([
                self.名前の線形式(&format!("x{接尾辞}"))?,
                self.名前の線形式(&format!("y{接尾辞}"))?,
            ]);
        }
        Err(エラー::新規(format!("座標対に使えない名前です: {名前}")).位置付き(位置))
    }

    fn 既知の方向(&self, mut 式: 線形式, 位置: usize) -> 結果<線形式> {
        for (軸, 基底) in self.既存 {
            if let Some(値) = 式.係数.get(軸).copied() {
                式 = 式.足す(基底.clone().倍(値.負()?)?)?;
            }
        }
        if !式.係数.is_empty() {
            return Err(エラー::新規("whateverには既知の方向が必要です").位置付き(位置));
        }
        Ok(式)
    }

    /// 既存の行を代入して、軸だけの形へ簡約する。行は自分自身の軸以外の
    /// 軸を含まないので、一度の走査で閉じる（安全のため上限付きで繰り返す）。
    fn 簡約(&self, mut 式: 線形式) -> 結果<線形式> {
        if self.簡約を止める > 0 {
            return Ok(式);
        }
        let mut 回数 = 0;
        while let Some((軸, 基底)) = self
            .既存
            .iter()
            .find(|(軸, _)| 式.係数.contains_key(*軸))
            .map(|(軸, 基底)| (軸.clone(), 基底.clone()))
        {
            回数 += 1;
            if 回数 > self.既存.len().saturating_mul(4) + 16 {
                return Err(エラー::新規("線形方程式の依存関係が巡回しています"));
            }
            let 係数 = 式.係数[&軸];
            式 = 式.足す(基底.倍(係数.負()?)?)?;
        }
        Ok(式)
    }

    fn 必須(&mut self, 記号: 記号) -> 結果<()> {
        if self.取る(記号.clone()) {
            Ok(())
        } else {
            if std::env::var_os("KNUTEX_TRACE_ROT").is_some() {
                let 前 = self.位置.saturating_sub(4);
                let 後 = (self.位置 + 4).min(self.入力.len());
                eprintln!(
                    "必須失敗 {記号:?} 位置={} 入力={:?}",
                    self.位置,
                    &self.入力[前..後]
                );
            }
            Err(エラー::新規(
                format!("座標対の等式には{記号:?}が必要です"),
            ))
        }
    }

    fn 名前の線形式(&self, 名前: &str) -> 結果<線形式> {
        if self.既存.contains_key(名前) {
            return self.簡約(線形式::変数(名前.to_owned()));
        }
        match self.変数.get(名前) {
            Some(値::数値(数値 {
                値,
                次元: 次元::スカラー,
            })) => Ok(線形式::定数(*値)),
            Some(値::未確定(式)) => self.簡約(式.clone()),
            None => Ok(線形式::変数(名前.to_owned())),
            _ => Err(エラー::新規(format!(
                "座標の成分にはスカラーが必要です: {名前}"
            ))),
        }
    }

    fn 加減(&mut self) -> 結果<線形式> {
        let mut 値 = self.乗除()?;
        loop {
            if self.取る(記号::足す) {
                値 = 値.足す(self.乗除()?)?;
            } else if self.取る(記号::引く) {
                値 = 値.足す(self.乗除()?.倍(有理数::一.負()?)?)?;
            } else if let Some((トークン::識別子(演算), 位置)) = self.入力.get(self.位置) {
                if 演算 != "++" && 演算 != "+-+" {
                    break;
                }
                let 演算 = 演算.clone();
                let 位置 = *位置;
                self.位置 += 1;
                let 右 = self.乗除()?;
                値 = self.平方和(&演算, 値, 右, 位置)?;
            } else {
                break;
            }
        }
        Ok(値)
    }

    /// mf.web の pyth_add / pyth_sub。両辺が既知のときだけ畳む
    /// （依存リストを含む場合は原典の bad_binary と同じく診断する）。
    fn 平方和(
        &self,
        演算: &str,
        左: 線形式,
        右: 線形式,
        位置: usize,
    ) -> 結果<線形式> {
        let 左 = self.簡約(左)?;
        let 右 = self.簡約(右)?;
        if !左.係数.is_empty() || !右.係数.is_empty() {
            return Err(エラー::新規(format!("{演算}には既知の数値が必要です")).位置付き(位置));
        }
        let a = 左.定数.丸め()?.unsigned_abs() as f64;
        let b = 右.定数.丸め()?.unsigned_abs() as f64;
        let 結果 = if 演算 == "++" {
            a.hypot(b)
        } else {
            if a < b {
                return Err(エラー::新規("+-+では左辺の絶対値が右辺以上でなければなりません")
                    .位置付き(位置));
            }
            ((a - b) * (a + b)).sqrt()
        };
        Ok(線形式::定数(結果.round() as i64))
    }

    fn 乗除(&mut self) -> 結果<線形式> {
        let mut 値 = self.単項()?;
        loop {
            if self.取る(記号::掛ける) { 値 = 値.乗除(self.単項()?, false)?; }
            else if self.取る(記号::割る) { 値 = 値.乗除(self.単項()?, true)?; }
            else if self.入力.get(self.位置).is_some_and(|(t,_)| {
                matches!(t, トークン::識別子(名前) if self.変数.contains_key(名前) || !super::式の区切りになる名前(名前))
                    || (*t == トークン::記号(記号::左括弧)
                        && matches!(self.入力.get(self.位置.saturating_sub(1)), Some((トークン::数(_), _))))
            }) {
                値 = 値.乗除(self.単項()?, false)?;
            } else { break; }
        }
        Ok(値)
    }
    fn 単項(&mut self) -> 結果<線形式> {
        if self.取る(記号::引く) {
            return self.単項()?.倍(有理数::一.負()?);
        }
        if self.取る(記号::足す) {
            return self.単項();
        }
        let mut 値 = self.基本()?;
        // mf.webの数値primaryは `n/d` を一つの値に畳んでから `[a,b]` を読む。
        // `2/3[x,y]` は `(2/3)[x,y]` であって `2/(3[x,y])` ではない。
        if 値.係数.is_empty()
            && matches!(self.入力.get(self.位置), Some((トークン::記号(記号::割る), _)))
            && let Some((トークン::数(数値 { 値: 分母, 次元: 次元::スカラー }), _)) =
                self.入力.get(self.位置 + 1)
        {
            let 分母 = *分母;
            self.位置 += 2;
            値 = 値.乗除(線形式::定数(分母), true)?;
        }
        while self.取る(記号::その他("[".into())) {
            let 左 = self.加減()?;
            if !self.取る(記号::カンマ) {
                return Err(エラー::新規("補間の両端をカンマで区切ってください"));
            }
            let 右 = self.加減()?;
            if !self.取る(記号::その他("]".into())) {
                return Err(エラー::新規("補間を閉じる ] が必要です"));
            }
            let 差 = 右.足す(左.clone().倍(有理数::一.負()?)?)?;
            値 = 左.足す(値.乗除(差, false)?)?;
        }
        Ok(値)
    }

    fn 基本(&mut self) -> 結果<線形式> {
        if self.取る(記号::左括弧) {
            let 値 = self.加減()?;
            if !self.取る(記号::右括弧) {
                return Err(エラー::新規("線形方程式の閉じ括弧がありません"));
            }
            return Ok(値);
        }
        let (トークン, 位置) = self
            .入力
            .get(self.位置)
            .ok_or_else(|| エラー::新規("線形方程式が途中で終わりました"))?;
        self.位置 += 1;
        match トークン {
            トークン::一次式(式) => Ok(式.as_ref().clone()),
            トークン::識別子(名前)
                if let Some((端, _)) = super::ペン端の変数(名前)
                    && let Some(値::数値(数値 {
                        値,
                        次元: 次元::スカラー,
                    })) = self.変数.get(端) =>
            {
                self.単項()?.足す(線形式::定数(*値))
            }

            トークン::数(数値 {
                値,
                次元: 次元::スカラー,
            }) => Ok(線形式::定数(*値)),
            // length は点ならベクトルの大きさ（mf.web）。定数の引数だけを畳む。
            トークン::識別子(名前)
                if 名前 == "length" && self.取る(記号::左括弧) =>
            {
                let [x, y] = self.座標対()?;
                self.必須(記号::右括弧)?;
                let 定数 = |式: 線形式| -> 結果<i64> {
                    if 式.係数.is_empty() {
                        Ok(式.定数.丸め()?)
                    } else {
                        Err(エラー::新規("lengthの引数は既知の点にしてください"))
                    }
                };
                let (x, y) = (定数(x)?, 定数(y)?);
                let 長さ = (x as f64).hypot(y as f64).round() as i64;
                Ok(線形式::定数(長さ))
            }
            // angle は定数の点引数なら即値になる。
            トークン::識別子(名前)
                if 名前 == "angle" && self.取る(記号::左括弧) =>
            {
                // angle(x,y) と angle((x,y)) の両方を受ける。
                let 保存 = self.位置;
                let [x, y] = if let Ok(x) = self.加減()
                    && self.取る(記号::カンマ)
                {
                    [x, self.加減()?]
                } else {
                    self.位置 = 保存;
                    self.座標対()?
                };
                self.必須(記号::右括弧)?;
                let 定数 = |式: 線形式| -> 結果<i64> {
                    if 式.係数.is_empty() {
                        Ok(式.定数.丸め()?)
                    } else {
                        Err(エラー::新規("angleの引数は既知の点にしてください"))
                    }
                };
                let (x, y) = (定数(x)?, 定数(y)?);
                let 角度 = (y as f64).atan2(x as f64).to_degrees();
                Ok(線形式::定数((角度 * 尺度 as f64).round() as i64))
            }
            // max/min は定数の引数なら即値になる（plainのマクロ）。
            トークン::識別子(名前)
                if matches!(名前.as_str(), "max" | "min") && self.取る(記号::左括弧) =>
            {
                let a = self.加減()?;
                self.必須(記号::カンマ)?;
                let b = self.加減()?;
                self.必須(記号::右括弧)?;
                let 定数 = |式: 線形式| -> 結果<有理数> {
                    if 式.係数.is_empty() {
                        Ok(式.定数)
                    } else {
                        Err(エラー::新規(
                            "max/minの引数は既知の数値にしてください",
                        ))
                    }
                };
                let (a, b) = (定数(a)?, 定数(b)?);
                let 大きい = a.分子 * b.分母 >= b.分子 * a.分母;
                let 選んだ = if (名前 == "max") == 大きい { a } else { b };
                Ok(線形式::定数(選んだ.丸め()?))
            }
            // floor は mf.web でも既知の引数だけを受ける。plain の hround などは
            // floor(x+.5) へ展開されるので、ここで畳めれば方程式として読める。
            トークン::識別子(名前) if 名前 == "floor" => {
                // mf.web の scan_unary と同じく、引数は括弧なしの primary でもよい
                // （`floor .75u`）。括弧付きなら基本が括弧を読む。
                // floor は依存リストを丸めない（bad_unary の回復を保つ）ため、
                // 引数の間だけ行の代入を止める。
                self.簡約を止める += 1;
                let 式 = self.単項();
                self.簡約を止める -= 1;
                let 式 = 式?;
                if !式.係数.is_empty() {
                    // mf.web の bad_unary は診断した後、引数をそのまま返して続行する。
                    // CM の W はこの回復で残る自由度を次の等式として使う。
                    super::警告を記録(
                        "floorの引数が既知でないため、引数をそのまま返しました（mf.webのbad_unaryと同じ）",
                    );
                    return Ok(式);
                }
                let 整数 = 式.定数.分子.div_euclid(式.定数.分母);
                let 値 = i64::try_from(整数)
                    .map_err(|_| エラー::新規("floorの引数が64ビットを超えました"))?;
                // mf.web の floor_scaled: unity（1pt）の倍数へ切り下げる。
                Ok(線形式::定数(値.div_euclid(尺度) * 尺度))
            }
            トークン::識別子(名前) if self.既存.contains_key(名前) => {
                self.簡約(線形式::変数(名前.clone()))
            }
            トークン::識別子(名前) => match self.変数.get(名前) {
                Some(値::数値(数値 {
                    値,
                    次元: 次元::スカラー,
                })) => Ok(線形式::定数(*値)),
                Some(値::未確定(式)) => self.簡約(式.clone()),
                Some(_) => Err(エラー::新規("線形方程式は現在スカラーだけに対応しています")
                    .位置付き(*位置)),
                None => Ok(線形式::変数(名前.clone())),
            },
            トークン::評価値(値) => match 値.as_ref() {
                値::数値(数値) => Ok(線形式::定数(数値.値)),
                _ => Err(
                    エラー::新規("線形方程式の評価値にはスカラーが必要です")
                        .位置付き(*位置),
                ),
            },
            _ => Err(
                エラー::新規("線形方程式はスカラーの一次式だけに対応しています")
                    .位置付き(*位置),
            ),
        }
    }
}

#[cfg(test)]
mod 試験 {
    use super::*;

    #[test]
    fn 引数の確定値は既知の変数を代入する() {
        // mf.web の比較は、行の代入の後に既知のカプセルを定数として扱う。
        let 系 = 系::default();
        let 変数 = BTreeMap::from([("y".to_owned(), 値::数値(数値::スカラー(2 * 尺度)))]);
        let 式 = 線形式 {
            定数: 有理数::零,
            係数: BTreeMap::from([("y".to_owned(), 有理数::一)]),
        };
        let 値 = 系.引数の確定値(&式, &変数).unwrap().unwrap();
        assert_eq!(値.値, 2 * 尺度);
        // 既知でない名前は残り、確定値にならない。
        let 式 = 線形式 {
            定数: 有理数::零,
            係数: BTreeMap::from([("q".to_owned(), 有理数::一)]),
        };
        assert!(系.引数の確定値(&式, &変数).unwrap().is_none());
    }
}
