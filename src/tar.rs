//! 通常ファイルだけを扱うPOSIX ustarの部分集合。日時・所有者を固定する。
//! 名前はUTF-8で100バイト以内。リンク・拡張ヘッダ・絶対パス等は受理しない。
use crate::{エラー, 結果};
use std::collections::BTreeMap;

fn 名前を検査(名前: &str) -> 結果<()> {
    if 名前.is_empty()
        || 名前.len() > 100
        || 名前.contains(['\0', '\\'])
        || 名前
            .split('/')
            .any(|部分| 部分.is_empty() || 部分 == "." || 部分 == "..")
    {
        return Err(エラー::新規(format!(
            "tar内の不正または未対応の名前: {名前:?}"
        )));
    }
    Ok(())
}
fn 八進数を書く(欄: &mut [u8], 値: usize) -> 結果<()> {
    let 表現 = format!("{値:0幅$o}", 幅 = 欄.len() - 1);
    if 表現.len() != 欄.len() - 1 {
        return Err(エラー::新規("ustarの数値欄に収まりません"));
    }
    欄[..表現.len()].copy_from_slice(表現.as_bytes());
    Ok(())
}
fn 八進数を読む(欄: &[u8]) -> 結果<usize> {
    let 表現 = std::str::from_utf8(欄)
        .map_err(|_| エラー::新規("tarの数値欄が不正です"))?
        .trim_matches(['\0', ' ']);
    usize::from_str_radix(表現, 8).map_err(|_| エラー::新規("tarの八進数が不正です"))
}

pub fn 束ねる(ファイル群: &BTreeMap<String, Vec<u8>>) -> 結果<Vec<u8>> {
    let mut 出力 = Vec::new();
    for (名前, 本文) in ファイル群 {
        名前を検査(名前)?;
        let mut 見出し = [0_u8; 512];
        見出し[..名前.len()].copy_from_slice(名前.as_bytes());
        八進数を書く(&mut 見出し[100..108], 0o644)?;
        八進数を書く(&mut 見出し[108..116], 0)?;
        八進数を書く(&mut 見出し[116..124], 0)?;
        八進数を書く(&mut 見出し[124..136], 本文.len())?;
        八進数を書く(&mut 見出し[136..148], 0)?;
        見出し[148..156].fill(b' ');
        見出し[156] = b'0';
        見出し[257..263].copy_from_slice(b"ustar\0");
        見出し[263..265].copy_from_slice(b"00");
        let 検査値: usize = 見出し.iter().map(|&値| usize::from(値)).sum();
        let 表現 = format!("{検査値:06o}\0 ");
        見出し[148..156].copy_from_slice(表現.as_bytes());
        出力.extend(見出し);
        出力.extend(本文);
        出力.resize(出力.len().next_multiple_of(512), 0);
    }
    出力.extend([0; 1024]);
    Ok(出力)
}

pub fn 読む(入力: &[u8]) -> 結果<BTreeMap<String, Vec<u8>>> {
    if !入力.len().is_multiple_of(512) {
        return Err(エラー::新規("tarの長さが512バイト単位ではありません"));
    }
    let mut 結果 = BTreeMap::new();
    let mut 位置 = 0;
    while let Some(見出し) = 入力.get(位置..位置 + 512) {
        if 見出し.iter().all(|&値| 値 == 0) {
            let 末尾 = &入力[位置..];
            if 末尾.len() < 1024 || 末尾.iter().any(|&値| 値 != 0) {
                return Err(エラー::新規("tar終端が不正です"));
            }
            return Ok(結果);
        }
        if 結果.len() >= 4096 {
            return Err(エラー::新規(
                "tarのファイル数が試作上限4096を超えました",
            ));
        }
        if &見出し[257..263] != b"ustar\0"
            || &見出し[263..265] != b"00"
            || 見出し[156] != b'0'
            || 見出し[157..257].iter().any(|&値| 値 != 0)
            || 見出し[345..500].iter().any(|&値| 値 != 0)
        {
            return Err(エラー::新規(
                "対応するtarは通常ファイルのみのustarです",
            ));
        }
        let 記録値 = 八進数を読む(&見出し[148..156])?;
        let 計算値: usize = 見出し
            .iter()
            .enumerate()
            .map(|(番号, &値)| {
                if (148..156).contains(&番号) {
                    32
                } else {
                    usize::from(値)
                }
            })
            .sum();
        if 記録値 != 計算値 {
            return Err(エラー::新規("tar見出しの検査値が一致しません"));
        }
        let 名前終端 = 見出し[..100].iter().position(|&値| 値 == 0).unwrap_or(100);
        let 名前 = std::str::from_utf8(&見出し[..名前終端])
            .map_err(|_| エラー::新規("tar名がUTF-8ではありません"))?
            .to_owned();
        名前を検査(&名前)?;
        let 長さ = 八進数を読む(&見出し[124..136])?;
        let 開始 = 位置 + 512;
        let 終了 = 開始
            .checked_add(長さ)
            .ok_or_else(|| エラー::新規("tarの長さが大きすぎます"))?;
        let 本文 = 入力
            .get(開始..終了)
            .ok_or_else(|| エラー::新規("tar本文が切れています"))?;
        if 結果.insert(名前, 本文.to_vec()).is_some() {
            return Err(エラー::新規("tar内に同じ名前が重複しています"));
        }
        位置 = 終了
            .checked_add(511)
            .ok_or_else(|| エラー::新規("tar長さの桁あふれ"))?
            / 512
            * 512;
    }
    Err(エラー::新規("tar終端がありません"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 見出しの検査値を直す(見出し: &mut [u8]) {
        見出し[148..156].fill(b' ');
        let 合計: usize = 見出し.iter().map(|&値| usize::from(値)).sum();
        見出し[148..156].copy_from_slice(format!("{合計:06o}\0 ").as_bytes());
    }

    fn 一ファイルのtar(名前: &str, 本文: &[u8]) -> Vec<u8> {
        束ねる(&BTreeMap::from([(名前.to_owned(), 本文.to_vec())])).unwrap()
    }

    #[test]
    fn 通常ファイルを往復する() {
        let 元 = BTreeMap::from([
            ("a.txt".to_owned(), b"hello".to_vec()),
            ("dir/empty".to_owned(), Vec::new()),
            ("dir/nested.bin".to_owned(), vec![0, 1, 2, 255]),
        ]);
        let tar = 束ねる(&元).unwrap();
        assert_eq!(tar.len() % 512, 0);
        assert_eq!(読む(&tar).unwrap(), 元);
        assert!(読む(&束ねる(&BTreeMap::new()).unwrap()).unwrap().is_empty());
    }

    #[test]
    fn 未対応または危険な名前を拒む() {
        for 名前 in [
            "",
            "/etc/passwd",
            "../up",
            "a//b",
            "a/./b",
            "a/../b",
            "a\\b",
            "a\0b",
        ] {
            let 入力 = BTreeMap::from([(名前.to_owned(), vec![1])]);
            assert!(束ねる(&入力).is_err(), "{名前:?}");
        }
        let 長過ぎる = "a".repeat(101);
        assert!(束ねる(&BTreeMap::from([(長過ぎる, vec![1])])).is_err());
    }

    #[test]
    fn 切詰めと検査値と終端の不正を拒む() {
        let tar = 一ファイルのtar("a.txt", b"hello");
        assert!(読む(&tar[..tar.len() - 1]).is_err());
        assert!(読む(&tar[..tar.len() - 512]).is_err());
        let mut 壊れた = tar.clone();
        壊れた[0] ^= 1;
        assert!(読む(&壊れた).is_err());
        let mut 終端 = tar;
        *終端.last_mut().unwrap() = 1;
        assert!(読む(&終端).is_err());
    }

    #[test]
    fn ディレクトリと未知の形式を拒む() {
        let mut ディレクトリ = 一ファイルのtar("a", b"x");
        ディレクトリ[156] = b'5';
        見出しの検査値を直す(&mut ディレクトリ[..512]);
        assert!(読む(&ディレクトリ).is_err());

        let mut 未知 = 一ファイルのtar("a", b"x");
        未知[257] = b'x';
        見出しの検査値を直す(&mut 未知[..512]);
        assert!(読む(&未知).is_err());
    }

    #[test]
    fn 重複した名前を拒む() {
        let 一 = 一ファイルのtar("same", b"one");
        let 二 = 一ファイルのtar("same", b"two");
        let mut 重複 = 一[..1024].to_vec();
        重複.extend_from_slice(&二[..1024]);
        重複.extend([0; 1024]);
        assert!(読む(&重複).is_err());
    }
}
