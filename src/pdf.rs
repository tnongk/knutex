//! dvitarの版面からPDFを書き出す。現段階の字形はMF実装までの仮表示で、
//! TFMの幅・高さ・深さを持つ枠をType3フォントの字形として配置する。
use crate::{mf, エラー, 版面, 結果};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use std::collections::BTreeMap;

const A4幅: f64 = 595.2756;
const A4高: f64 = 841.8898;
const 原点: f64 = 72.0;
const ポイント毎SP: f64 = 65536.0;
const BP毎PT: f64 = 72.0 / 72.27;

#[derive(Clone, Copy)]
struct 字形寸法 {
    幅: i32,
    高さ: i32,
    深さ: i32,
}

struct 字形 {
    寸法: 字形寸法,
    参照: Ref,
    使用: bool,
}

struct 字体 {
    dvi_id: u32,
    定義: 版面::字体定義,
    資源名: String,
    名前: String,
    参照: Ref,
    字形群: BTreeMap<u8, 字形>,
}

fn spをpt(sp: i32) -> f64 {
    f64::from(sp) / ポイント毎SP
}

fn spをbp(sp: i32) -> f64 {
    spをpt(sp) * BP毎PT
}

fn 字幅倍率(設計寸法: i32) -> 結果<f64> {
    let pt = spをpt(設計寸法);
    if pt <= 0.0 {
        return Err(エラー::新規("DVIの字体寸法が不正です"));
    }
    Ok(1000.0 / pt)
}

/// 字形の枠を描く。MFの点描字形を実装したら、この内容を差し替える。
fn 仮字形を書く(pdf: &mut Pdf, 参照: Ref, 寸法: 字形寸法, 倍率: f64) {
    let 幅 = (spをpt(寸法.幅) * 倍率).max(0.0) as f32;
    let 高さ = (spをpt(寸法.高さ) * 倍率).max(0.0) as f32;
    let 深さ = (spをpt(寸法.深さ) * 倍率).max(0.0) as f32;
    let mut content = Content::new();
    content.start_color_glyph(幅);
    if 幅 > 0.0 && 高さ + 深さ > 0.0 {
        content.set_fill_rgb(0.82, 0.82, 0.82);
        content.rect(0.0, -深さ, 幅, 高さ + 深さ);
        content.fill_nonzero();
        content.set_stroke_rgb(0.35, 0.35, 0.35);
        content.set_line_width(1.0);
        content.rect(0.0, -深さ, 幅, 高さ + 深さ);
        content.stroke();
    }
    pdf.stream(参照, &content.finish());
}

/// 点描データをType3のCharProcへ書く。画素の水平連続を矩形にまとめる。
fn 実字形を書く(
    pdf: &mut Pdf,
    参照: Ref,
    点描: &mf::点描,
    幅sp: i32,
    設計pt: f64,
) -> 結果<()> {
    let 倍率 = 1000.0 / 設計pt;
    let 文字幅 = spをpt(幅sp) * 倍率;
    let mut content = Content::new();
    content.start_color_glyph(文字幅 as f32);
    if 点描.幅 > 0 && 点描.高さ > 0 {
        content.set_fill_rgb(0.0, 0.0, 0.0);
        // 点描の座標は TeX pt。PDF の利用空間は bp なので換算する。
        let 画素幅 = 点描.画素寸法 * 倍率 * BP毎PT;
        for 行 in 0..点描.高さ {
            let mut 開始: Option<usize> = None;
            for 列 in 0..=点描.幅 {
                let 黒 = 列 < 点描.幅 && 点描.画素を得る(列, 行);
                match (開始, 黒) {
                    (None, true) => 開始 = Some(列),
                    (Some(始), false) => {
                        let x = (点描.最小x + 始 as f64 * 点描.画素寸法) * 倍率 * BP毎PT;
                        let y = (点描.最小y + 行 as f64 * 点描.画素寸法) * 倍率 * BP毎PT;
                        let 幅 = (列 - 始) as f64 * 画素幅;
                        content.rect(x as f32, y as f32, 幅 as f32, 画素幅 as f32);
                        content.fill_nonzero();
                        開始 = None;
                    }
                    _ => {}
                }
            }
        }
    }
    pdf.stream(参照, &content.finish());
    Ok(())
}

pub fn 書き出す(版面: &版面::文書) -> 結果<Vec<u8>> {
    書き出す内部(版面, None)
}

pub fn 実字形で書き出す(
    版面: &版面::文書,
    点描群: &BTreeMap<(u32, u8), mf::点描>,
) -> 結果<Vec<u8>> {
    書き出す内部(版面, Some(点描群))
}

fn 書き出す内部(
    版面: &版面::文書,
    点描群: Option<&BTreeMap<(u32, u8), mf::点描>>,
) -> 結果<Vec<u8>> {
    if 版面.ページ群.is_empty() {
        return Err(エラー::新規("PDFにするページがありません"));
    }
    let mut 字体群 = BTreeMap::<u32, 字体>::new();
    for ページ in &版面.ページ群 {
        for 文字 in &ページ.文字群 {
            let 定義 = 版面
                .字体群
                .get(&文字.字体)
                .ok_or_else(|| エラー::新規("DVIの字体定義がありません"))?
                .clone();
            字体群.entry(文字.字体).or_insert_with(|| 字体 {
                dvi_id: 文字.字体,
                資源名: format!("F{}", 文字.字体),
                名前: format!("Knutex{}", 文字.字体),
                参照: Ref::new(1),
                字形群: BTreeMap::new(),
                定義,
            });
            字体群
                .get_mut(&文字.字体)
                .unwrap()
                .字形群
                .entry(文字.文字)
                .or_insert(字形 {
                    寸法: 字形寸法 {
                        幅: 文字.幅,
                        高さ: 文字.高さ,
                        深さ: 文字.深さ,
                    },
                    参照: Ref::new(1),
                    使用: true,
                });
        }
    }

    // 文字番号の範囲に空きがあってもCharProcsとWidthsを連続させる。
    for 字体 in 字体群.values_mut() {
        if let (Some(&最小), Some(&最大)) =
            (字体.字形群.keys().next(), 字体.字形群.keys().next_back())
        {
            for 番号 in 最小..=最大 {
                字体.字形群.entry(番号).or_insert(字形 {
                    寸法: 字形寸法 {
                        幅: 0,
                        高さ: 0,
                        深さ: 0,
                    },
                    参照: Ref::new(1),
                    使用: false,
                });
            }
        }
    }

    // 1:カタログ、2:ページ木。以降を字体・字形・ページ・内容へ決定的に割り当てる。
    let mut 次の参照 = 3_i32;
    for 字体 in 字体群.values_mut() {
        字体.参照 = Ref::new(次の参照);
        次の参照 += 1;
        for 字形 in 字体.字形群.values_mut() {
            字形.参照 = Ref::new(次の参照);
            次の参照 += 1;
        }
    }
    let ページ数 = i32::try_from(版面.ページ群.len())
        .map_err(|_| エラー::新規("PDFのページ数が多すぎます"))?;
    let ページ参照群: Vec<Ref> = (0..ページ数)
        .map(|_| {
            let 参照 = Ref::new(次の参照);
            次の参照 += 1;
            参照
        })
        .collect();
    let 内容参照群: Vec<Ref> = (0..ページ数)
        .map(|_| {
            let 参照 = Ref::new(次の参照);
            次の参照 += 1;
            参照
        })
        .collect();

    let カタログ = Ref::new(1);
    let ページ木 = Ref::new(2);
    let mut pdf = Pdf::new();
    pdf.catalog(カタログ).pages(ページ木);
    pdf.pages(ページ木)
        .kids(ページ参照群.iter().copied())
        .count(ページ数);

    // 字体辞書を開く前に字形ストリームを書く。字体writerはpdfを借用するため、
    // 同じ借用中にpdf.streamを呼べない。
    for 字体 in 字体群.values() {
        let 倍率 = 字幅倍率(字体.定義.設計寸法)?;
        let 設計pt = spをpt(字体.定義.設計寸法);
        for (文字, 字形) in &字体.字形群 {
            if let Some(点描群) = 点描群 {
                if 字形.使用 {
                    let 点描 = 点描群.get(&(字体.dvi_id, *文字)).ok_or_else(|| {
                        エラー::新規(format!(
                            "PDFにする字形の点描がありません: 字体{} U+{文字:04X}",
                            字体.dvi_id
                        ))
                    })?;
                    実字形を書く(&mut pdf, 字形.参照, 点描, 字形.寸法.幅, 設計pt)?;
                } else {
                    仮字形を書く(&mut pdf, 字形.参照, 字形.寸法, 倍率);
                }
            } else {
                仮字形を書く(&mut pdf, 字形.参照, 字形.寸法, 倍率);
            }
        }
    }

    for 字体 in 字体群.values() {
        let 倍率 = 字幅倍率(字体.定義.設計寸法)?;
        let 最小 = *字体
            .字形群
            .keys()
            .next()
            .ok_or_else(|| エラー::新規("Type3字体に字形がありません"))?;
        let 最大 = *字体
            .字形群
            .keys()
            .next_back()
            .ok_or_else(|| エラー::新規("Type3字体に字形がありません"))?;
        let mut 幅群 = Vec::new();
        let (mut 最小x, mut 最小y, mut 最大x, mut 最大y) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for 番号 in 最小..=最大 {
            let 幅 = 字体
                .字形群
                .get(&番号)
                .map_or(0.0, |字形| spをpt(字形.寸法.幅).max(0.0) * 倍率);
            幅群.push(幅 as f32);
            if let Some(字形) = 字体.字形群.get(&番号) {
                if let Some(点描群) = 点描群
                    && 字形.使用
                {
                    let 点描 = 点描群.get(&(字体.dvi_id, 番号)).ok_or_else(|| {
                        エラー::新規(format!(
                            "PDFにする字形の点描がありません: 字体{} U+{番号:04X}",
                            字体.dvi_id
                        ))
                    })?;
                    最小x = 最小x.min(点描.最小x * 倍率);
                    最小y = 最小y.min(点描.最小y * 倍率);
                    最大x = 最大x.max(点描.最大x() * 倍率);
                    最大y = 最大y.max(点描.最大y() * 倍率);
                    continue;
                }
                最小y = 最小y.min(-spをpt(字形.寸法.深さ).max(0.0) * 倍率);
                最大x = 最大x.max(spをpt(字形.寸法.幅).max(0.0) * 倍率);
                最大y = 最大y.max(spをpt(字形.寸法.高さ).max(0.0) * 倍率);
            }
        }
        let 名前群: Vec<String> = (最小..=最大).map(|番号| format!("g{番号:02X}")).collect();
        let mut font = pdf.type3_font(字体.参照);
        font.name(Name(字体.名前.as_bytes()));
        font.bbox(Rect::new(
            最小x as f32,
            最小y as f32,
            最大x as f32,
            最大y as f32,
        ));
        font.matrix([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);
        font.first_char(最小)
            .last_char(最大)
            .widths(幅群.iter().copied());
        font.encoding_custom()
            .differences()
            .consecutive(最小, 名前群.iter().map(|名前| Name(名前.as_bytes())));
        {
            let mut 手続群 = font.char_procs();
            for (番号, 名前) in (最小..=最大).zip(名前群.iter()) {
                let 参照 = 字体
                    .字形群
                    .get(&番号)
                    .map(|字形| 字形.参照)
                    .ok_or_else(|| エラー::新規("Type3字形の参照がありません"))?;
                手続群.pair(Name(名前.as_bytes()), 参照);
            }
        }
        font.finish();
    }

    for (番号, ページ) in 版面.ページ群.iter().enumerate() {
        let mut 使う字体 = Vec::new();
        for 文字 in &ページ.文字群 {
            if !使う字体.contains(&文字.字体) {
                使う字体.push(文字.字体);
            }
        }
        let mut content = Content::new();
        content.begin_text();
        for 文字 in &ページ.文字群 {
            let 字体 = 字体群
                .get(&文字.字体)
                .ok_or_else(|| エラー::新規("PDFの字体がありません"))?;
            let サイズ = spをpt(字体.定義.設計寸法) as f32;
            let x = 原点 + spをbp(文字.位置.x);
            let y = A4高 - (原点 + spをbp(文字.位置.y));
            content.set_font(Name(字体.資源名.as_bytes()), サイズ);
            content.set_text_matrix([1.0, 0.0, 0.0, 1.0, x as f32, y as f32]);
            content.show(Str(&[文字.文字]));
        }
        content.end_text();
        pdf.stream(内容参照群[番号], &content.finish());

        let mut page = pdf.page(ページ参照群[番号]);
        page.parent(ページ木)
            .media_box(Rect::new(0.0, 0.0, A4幅 as f32, A4高 as f32))
            .contents(内容参照群[番号]);
        {
            let mut 資源 = page.resources();
            let mut fonts = 資源.fonts();
            for 字体番号 in 使う字体 {
                let 字体 = 字体群
                    .get(&字体番号)
                    .ok_or_else(|| エラー::新規("PDFの字体がありません"))?;
                fonts.pair(Name(字体.資源名.as_bytes()), 字体.参照);
            }
            fonts.finish();
            資源.finish();
        }
        page.finish();
    }

    Ok(pdf.finish())
}
