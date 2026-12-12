//! TRIP/TRAPの最初の不一致を表示する診断。
//!
//! 通常のテストでは実行しない。
//!
//!   cargo test --offline --test trip_probe -- --ignored --nocapture
//!
//! エンジンが先へ進んだら、このテストは失敗して更新を促す。
use knutex::{
    mf, エラー, プロパティ,
    互換プロファイル::{
        self, 互換プロファイル as 実行プロファイル, 段階
    },
    処理,
};
use std::path::PathBuf;

fn リポジトリ根() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn 行桁(入力: &str, 位置: Option<usize>) -> Option<(usize, usize)> {
    let 位置 = 位置?;
    let 前 = &入力[..位置.min(入力.len())];
    let 行 = 前.bytes().filter(|&b| b == b'\n').count() + 1;
    let 桁 = 位置 - 前.rfind('\n').map(|i| i + 1).unwrap_or(0) + 1;
    Some((行, 桁))
}

fn 場所(入力: &str, 位置: Option<usize>) -> String {
    match 行桁(入力, 位置) {
        Some((行, 桁)) => format!("{行}:{桁}"),
        None => "位置なし".to_owned(),
    }
}

fn 飽和の警告を表示(見出し: &str) {
    for 警告 in mf::警告を取る() {
        println!("{見出し}の警告: {}", 警告.説明);
    }
}

/// 実際の停止位置と診断が、プロファイルに記録した最初の不一致と合うことを確かめる。
fn 最初の不一致を確かめる(
    プロファイル: &実行プロファイル,
    段階: 段階,
    失敗: &エラー,
    入力: &str,
) {
    let Some((行, 桁)) = 行桁(入力, 失敗.位置) else {
        panic!(
            "{}の{}に位置がありません: {}",
            プロファイル.名前,
            段階.名前(),
            失敗.説明
        );
    };
    assert!(
        プロファイル.一致する(段階, 行, 桁, &失敗.説明),
        "{}の最初の不一致が記録と違います。実際: {行}:{桁}: {} / 記録: {:?}",
        プロファイル.名前,
        失敗.説明,
        プロファイル.最初の不一致(段階),
    );
}

#[test]
fn 互換プロファイルが原典の設定と入力を揃える() {
    let 根 = リポジトリ根();
    for プロファイル in [&互換プロファイル::トリップ, &互換プロファイル::トラップ]
    {
        プロファイル.設定を検査する().unwrap();
        for 資料 in std::iter::once(&プロファイル.入力).chain(プロファイル.参照資料.iter())
        {
            assert!(
                資料.経路(&根).is_file(),
                "{}がありません: {}",
                資料.名前,
                資料.経路
            );
            // 保存した原典をSHA-256で固定し、版と入力が入れ替わっていないことを確かめる。
            資料
                .ハッシュを確かめる(&根)
                .unwrap_or_else(|失敗| panic!("{}: {}", 資料.名前, 失敗.説明));
        }
        assert!(!プロファイル.概要().is_empty());
    }

    let トリップ = &互換プロファイル::トリップ;
    assert_eq!(
        (
            トリップ.容量.mem_min,
            トリップ.容量.mem_bot,
            トリップ.容量.mem_top,
            トリップ.容量.mem_max
        ),
        (1, Some(1), 3000, 3000)
    );
    assert_eq!(
        (
            トリップ.診断.error_line,
            トリップ.診断.half_error_line,
            トリップ.診断.max_print_line
        ),
        (64, 32, 72)
    );
    assert_eq!(トリップ.診断.screen_width, None);
    assert!(!トリップ.診断.debugを無効化 && !トリップ.診断.gubedを無効化);
    assert_eq!(
        トリップ.原典の版,
        "TRIP Version 3, January 1990 / TeX 3.141592653"
    );

    let トラップ = &互換プロファイル::トラップ;
    assert_eq!(
        (
            トラップ.容量.mem_min,
            トラップ.容量.mem_bot,
            トラップ.容量.mem_top,
            トラップ.容量.mem_max
        ),
        (0, None, 3000, 3000)
    );
    assert_eq!(
        (
            トラップ.診断.error_line,
            トラップ.診断.half_error_line,
            トラップ.診断.max_print_line
        ),
        (64, 32, 72)
    );
    assert_eq!(
        (
            トラップ.診断.screen_width,
            トラップ.診断.screen_depth,
            トラップ.診断.gf_buf_size
        ),
        (Some(100), Some(200), Some(8))
    );
    assert!(
        トラップ.診断.debugを無効化 && トラップ.診断.gubedを無効化 && トラップ.診断.画面をログへ
    );
    assert_eq!(
        トラップ.原典の版,
        "TRAP Version 2, January 1990 / METAFONT 2.71828182"
    );
    assert_eq!(互換プロファイル::名前で探す("trap"), Some(トラップ));
    assert_eq!(互換プロファイル::名前で探す("TRIP"), Some(トリップ));

    // tex.web/mf.web の定数検査に対応する不正な設定を拒む。
    let mut 不正な容量 = *トリップ;
    不正な容量.容量.mem_top = 4000;
    assert!(不正な容量.設定を検査する().is_err());

    let mut 小さすぎる容量 = *トリップ;
    小さすぎる容量.容量.mem_top = 200;
    小さすぎる容量.容量.mem_max = 3000;
    assert!(小さすぎる容量.設定を検査する().is_err());

    let mut 不正な診断 = *トリップ;
    不正な診断.診断.half_error_line = 50;
    assert!(不正な診断.設定を検査する().is_err());

    let mut 不正なバッファ = *トラップ;
    不正なバッファ.診断.gf_buf_size = Some(7);
    assert!(不正なバッファ.設定を検査する().is_err());

    // 記録した入力のSHA-256が違えば、最初の不一致の再現を信じない。
    let mut 入れ替えた資料 = 互換プロファイル::トリップ.入力;
    入れ替えた資料.sha256 = "0";
    assert!(入れ替えた資料.ハッシュを確かめる(&根).is_err());
}

#[test]
fn tripのプロパティリストをtfmへ変換できる() {
    // 専用字体 trip は trip.pl から作る（TeX Live の pltotf を使わない）。
    let pl = std::fs::read_to_string(リポジトリ根().join("upstream/knuth/trip/trip.pl"))
        .expect("trip.plを読めません");
    let tfm = プロパティ::tfmへ(&pl).expect("trip.plをTFMへ変換できません");
    let 字体 = knutex::字幅::フォント::読み込む("trip".into(), &tfm).expect("trip.tfmを読めません");
    assert_eq!(字体.設計寸法, 10 * 65536);
    // trip.pl の A は幅 0.200001・高さ 0.700001・深さ 0.1（設計寸法10pt）。
    let a = 字体.字形寸法を得る('A').unwrap();
    assert_eq!((a.幅, a.高さ, a.深さ), (131072, 458752, 65536));
    // SLANT -2.0 は純数で、tex.web は fix_word を 16 で割って読む。
    assert_eq!(字体.パラメータ(1), -2 * 65536);
    assert_eq!(字体.検査値, 3_508_492_497);
}

#[test]
#[ignore = "TRIPの最初の不一致を表示する診断"]
fn tripの最初の不一致() {
    let プロファイル = &互換プロファイル::トリップ;
    println!("{}", プロファイル.概要());
    let 入力 = プロファイル
        .入力を読む(&リポジトリ根())
        .expect("trip.texを読めません");
    // TRIP の専用字体は trip.pl から作る。TeX Live の pltotf は使わない。
    let trip = プロパティ::tfmへ(
        &std::fs::read_to_string(リポジトリ根().join("upstream/knuth/trip/trip.pl"))
            .expect("trip.plを読めません"),
    )
    .expect("trip.plをTFMへ変換できません");
    let 結果 = 処理::組版する(&入力, |名前| {
        if 名前 == "trip" {
            Ok(trip.clone())
        } else {
            Err(エラー::新規(
                format!("{名前}.tfmはこの診断では用意しない"),
            ))
        }
    });
    match 結果 {
        Ok(_) => panic!("TRIPを最後まで組版できた。この診断を更新する。"),
        Err(失敗) => {
            println!("TRIP: {} ({})", 失敗.説明, 場所(&入力, 失敗.位置));
            最初の不一致を確かめる(プロファイル, 段階::本実行, &失敗, &入力);
        }
    }
}

#[test]
#[ignore = "TRAPの最初の不一致を表示する診断"]
fn trapの最初の不一致() {
    trapの段階を診断する(段階::本実行);
}

#[test]
#[ignore = "TRAPのINIMF（baseを作る側）の最初の不一致を表示する診断"]
fn trap_inimfの最初の不一致() {
    trapの段階を診断する(段階::初期化);
}

fn trapの段階を診断する(段階: 段階) {
    let プロファイル = &互換プロファイル::トラップ;
    println!("{}", プロファイル.概要());
    let 入力 = プロファイル
        .入力を読む(&リポジトリ根())
        .expect("trap.mfを読めません");
    let 結果 = match 段階 {
        段階::初期化 => mf::inimfとして読み込む(&入力),
        段階::本実行 => mf::読み込む(&入力),
    };
    let 見出し = match 段階 {
        段階::初期化 => "TRAP(INIMF)",
        段階::本実行 => "TRAP",
    };
    飽和の警告を表示(見出し);
    match 結果 {
        Ok(_) => panic!("{見出し}を最後まで評価できた。この診断を更新する。"),
        Err(失敗) => {
            println!("{見出し}: {} ({})", 失敗.説明, 場所(&入力, 失敗.位置));
            最初の不一致を確かめる(プロファイル, 段階, &失敗, &入力);
        }
    }
}
