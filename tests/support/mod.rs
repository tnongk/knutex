/// A deliberately small, independently serialized TFM for A..Z at 1pt.
/// All glyphs have width 1pt, height 1/2pt, depth 0; kern[0] = -1/4pt.
/// Programs specify each character's tag=lig and first instruction index.
#[allow(dead_code)]
pub fn 試験字体を作る(programs: &[(u8, u8)], steps: &[[u8; 4]]) -> Vec<u8> {
    let nc = 26;
    let nl = steps.len();
    let lengths = [
        6 + 2 + nc + 2 + 2 + 1 + 1 + nl + 1 + 2,
        2,
        65,
        90,
        2,
        2,
        1,
        1,
        nl,
        1,
        0,
        2,
    ];
    let mut out = Vec::new();
    for n in lengths {
        out.extend((n as u16).to_be_bytes());
    }
    out.extend(0_u32.to_be_bytes()); // checksum
    out.extend((1_i32 << 20).to_be_bytes()); // design size = 1pt
    for c in b'A'..=b'Z' {
        let (tag, remainder) = programs
            .iter()
            .find(|&&(文字, _)| 文字 == c)
            .map_or((0, 0), |&(_, i)| (1, i));
        out.extend([1, 0x10, tag, remainder]);
    }
    for n in [0, 1 << 20, 0, 1 << 19, 0, 0] {
        out.extend(i32::to_be_bytes(n));
    }
    for step in steps {
        out.extend(step);
    }
    out.extend((-(1_i32 << 18)).to_be_bytes()); // kern
    for n in [0, 1_i32 << 18] {
        out.extend(n.to_be_bytes());
    } // slant, space
    out
}

/// A minimal TFM for the first METAFONT raster test: A..Z at 6pt wide,
/// 7pt high, 0 depth. No ligatures or kerns.
#[allow(dead_code)]
pub fn 六pt字体を作る() -> Vec<u8> {
    let nc = 26_u16;
    let lengths = [
        6 + 2 + nc + 2 + 2 + 1 + 1 + 2,
        2,
        65,
        90,
        2,
        2,
        1,
        1,
        0,
        0,
        0,
        2,
    ];
    let mut out = Vec::new();
    for n in lengths {
        out.extend(n.to_be_bytes());
    }
    out.extend(0x1234_5678_u32.to_be_bytes()); // checksum
    out.extend((10_i32 << 20).to_be_bytes()); // design size = 10pt
    for _ in b'A'..=b'Z' {
        out.extend([1, 0x10, 0, 0]); // width 1, height 1, depth 0, no lig
    }
    for n in [0_i32, 6 << 16, 0, 7 << 16, 0, 0] {
        out.extend(n.to_be_bytes()); // widths, heights, depths, italic
    }
    for n in [0_i32, 3 << 16] {
        out.extend(n.to_be_bytes()); // slant, space = 3pt
    }
    out
}
