//! mf.web の固定小数点演算（fraction・angle）の移植。
//!
//! METAFONT は 32 ビットの整数で、scaled（1/65536 単位）と
//! fraction（2^-28 単位）を行き来しながら Hobby 曲線を解く。
//! ここでは mf.web の手続きを同じ順序・同じ丸めで写し、
//! f64 を経由しない。

pub const 単位: i64 = 1 << 16;
pub const 分数半: i64 = 1 << 27;
pub const 分数一: i64 = 1 << 28;
pub const 分数二: i64 = 1 << 29;
pub const 分数三: i64 = 3 << 28;
pub const 分数四: i64 = 1 << 30;

/// 2^31-1。mf.web の el_gordo。
pub const 最大: i64 = (1 << 31) - 1;

// mf.web の @'...' は八進表記。角度は 2^20 分の 1 度。
pub const 四十五度: i64 = 45 << 20;
pub const 九十度: i64 = 90 << 20;
pub const 百八十度: i64 = 180 << 20;
pub const 三百六十度: i64 = 360 << 20;

/// mf.web の spec_atan[k] = arctan(2^-k) を 2^20 度単位で表した近似。
const 規格反正接: [i64; 27] = [
    0,
    27_855_475,
    14_718_068,
    7_471_121,
    3_750_058,
    1_876_857,
    938_658,
    469_357,
    234_682,
    117_342,
    58_671,
    29_335,
    14_668,
    7_334,
    3_667,
    1_833,
    917,
    458,
    229,
    115,
    57,
    29,
    14,
    7,
    4,
    2,
    1,
];

fn 符号付き(値: i128, 負: bool) -> i64 {
    let 値 = if 負 { -値 } else { 値 };
    if 値 > i128::from(最大) {
        最大
    } else if 値 < -i128::from(最大) {
        -最大
    } else {
        値 as i64
    }
}

/// mf.web の make_fraction。p/q を 2^28 倍し、四捨五入した fraction を返す。
pub fn 分数を作る(p: i64, q: i64) -> i64 {
    assert!(q != 0, "make_fractionでゼロ除算");
    let 負 = (p < 0) != (q < 0);
    let p = i128::from(p).abs();
    let q = i128::from(q).abs();
    let 整数 = p / q;
    if 整数 >= 8 {
        return if 負 { -最大 } else { 最大 };
    }
    // floor(2^28 * p/q + 1/2) = floor((2^29 p + q) / (2 q))
    let 値 = (p * (1 << 29) + q).div_euclid(2 * q);
    符号付き(値, 負)
}

/// mf.web の take_fraction。q に fraction f を掛け、四捨五入して返す。
pub fn 分数を掛ける(q: i64, f: i64) -> i64 {
    let 負 = (q < 0) != (f < 0);
    let q = i128::from(q).abs();
    let f = i128::from(f).abs();
    // floor(q f / 2^28 + 1/2) = floor((2 q f + 2^28) / 2^29)
    let 値 = (2 * q * f + 分数一 as i128).div_euclid(1 << 29);
    符号付き(値, 負)
}

/// mf.web の make_scaled。p/q を 2^16 倍し、四捨五入した scaled を返す。
pub fn scaledを作る(p: i64, q: i64) -> i64 {
    assert!(q != 0, "make_scaledでゼロ除算");
    let 負 = (p < 0) != (q < 0);
    let p = i128::from(p).abs();
    let q = i128::from(q).abs();
    let 整数 = p / q;
    if 整数 >= 0x10000 {
        return if 負 { -最大 } else { 最大 };
    }
    let 値 = (p * (1 << 17) + q).div_euclid(2 * q);
    符号付き(値, 負)
}

/// mf.web の pythag_add。sqrt(a^2+b^2) を反復で求める。
pub fn ピタゴラス和(a: i64, b: i64) -> i64 {
    let mut a = a.abs();
    let mut b = b.abs();
    if a < b {
        std::mem::swap(&mut a, &mut b);
    }
    if b > 0 {
        let 大きい;
        if a < 分数二 {
            大きい = false;
        } else {
            a /= 4;
            b /= 4;
            大きい = true;
        }
        loop {
            let mut r = 分数を作る(b, a);
            r = 分数を掛ける(r, r);
            if r == 0 {
                break;
            }
            r = 分数を作る(r, 分数四 + r);
            a += 分数を掛ける(a + a, r);
            b = 分数を掛ける(b, r);
        }
        if 大きい {
            if a < 分数二 {
                a *= 4;
            } else {
                a = 最大;
            }
        }
    }
    a
}

fn 角度を還元(a: i64) -> i64 {
    if a.abs() > 百八十度 {
        if a > 0 { a - 三百六十度 } else { a + 三百六十度 }
    } else {
        a
    }
}

/// mf.web の n_arg。整数ベクトル (x,y) の向きを 2^20 度単位の angle で返す。
pub fn 角度を求める(x: i64, y: i64) -> i64 {
    let mut x = x;
    let mut y = y;
    let mut 八分円 = 1; // first_octant
    if x < 0 {
        x = -x;
        八分円 += 1; // negate_x
    }
    if y < 0 {
        y = -y;
        八分円 += 2; // negate_y
    }
    if x < y {
        std::mem::swap(&mut x, &mut y);
        八分円 += 4; // switch_x_and_y
    }
    if x == 0 {
        return 0;
    }
    while x >= 分数二 {
        x /= 2;
        y /= 2;
    }
    let mut z = 0;
    if y > 0 {
        while x < 分数一 {
            x *= 2;
            y *= 2;
        }
        let mut k = 0usize;
        loop {
            y *= 2;
            k += 1;
            if y > x {
                z += 規格反正接[k];
                let t = x;
                x += y / (1 << (k + k));
                y -= t;
            }
            if k == 15 {
                break;
            }
        }
        loop {
            y *= 2;
            k += 1;
            if y > x {
                z += 規格反正接[k];
                y -= x;
            }
            if k == 26 {
                break;
            }
        }
    }
    // 八分円は mf.web と同じ Gray code:
    // 1=第一, 5=第二, 6=第三, 2=第四, 4=第五, 8=第六, 7=第七, 3=第八。
    match 八分円 {
        1 => z,
        5 => 九十度 - z,
        6 => 九十度 + z,
        2 => 百八十度 - z,
        4 => z - 百八十度,
        8 => -z - 九十度,
        7 => z - 九十度,
        _ => -z,
    }
}

/// mf.web の n_sin_cos。(sin, cos) を fraction で返す。
pub fn 正弦余弦(z: i64) -> (i64, i64) {
    let mut z = z;
    while z < 0 {
        z += 三百六十度;
    }
    z %= 三百六十度;
    let 象限 = z / 四十五度;
    z %= 四十五度;
    let mut x = 分数一;
    let mut y = x;
    if 象限 % 2 == 0 {
        z = 四十五度 - z;
    }
    let mut k = 1usize;
    while z > 0 {
        if z >= 規格反正接[k] {
            z -= 規格反正接[k];
            let t = x;
            x = t + y / (1 << k);
            y -= t / (1 << k);
        }
        k += 1;
    }
    if y < 0 {
        y = 0;
    }
    match 象限 {
        0 => {}
        1 => std::mem::swap(&mut x, &mut y),
        2 => {
            let t = x;
            x = -y;
            y = t;
        }
        3 => x = -x,
        4 => {
            x = -x;
            y = -y;
        }
        5 => {
            let t = x;
            x = -y;
            y = -t;
        }
        6 => {
            let t = x;
            x = y;
            y = -t;
        }
        _ => y = -y,
    }
    let r = ピタゴラス和(x, y);
    let cos = 分数を作る(x, r);
    let sin = 分数を作る(y, r);
    (sin, cos)
}

/// mf.web の velocity。角度の正弦・余弦（fraction）と張力（scaled）から
/// 速度比を fraction で返す。
pub fn 速度(st: i64, ct: i64, sf: i64, cf: i64, 張力: i64) -> i64 {
    let mut acc = 分数を掛ける(st - sf / 16, sf - st / 16);
    acc = 分数を掛ける(acc, ct - cf);
    let mut num = 分数二 + 分数を掛ける(acc, 379_625_062);
    let denom = 分数三
        + 分数を掛ける(ct, 497_706_707)
        + 分数を掛ける(cf, 307_599_661);
    if 張力 != 単位 {
        num = scaledを作る(num, 張力);
    }
    if num / 4 >= denom {
        分数四
    } else {
        分数を作る(num, denom)
    }
}

/// mf.web の reduce_angle。
pub fn 角度を丸める(a: i64) -> i64 {
    角度を還元(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 分数の丸めは四捨五入になる() {
        assert_eq!(分数を作る(1, 2), 分数半);
        assert_eq!(分数を作る(1, 4), 分数一 / 4);
        assert_eq!(分数を作る(-1, 2), -分数半);
        assert_eq!(分数を作る(2, 3), 178_956_971);
        assert_eq!(分数を掛ける(分数一, 分数半), 分数半);
        assert_eq!(分数を掛ける(3, 分数一 / 3), 1);
    }

    #[test]
    fn 角度と三角関数は原典の表を使う() {
        assert_eq!(角度を求める(単位, 0), 0);
        assert_eq!(角度を求める(0, 単位), 九十度);
        assert_eq!(角度を求める(-単位, 0), 百八十度);
        let (sin, cos) = 正弦余弦(九十度);
        assert_eq!((sin, cos), (分数一, 0));
        let (sin, cos) = 正弦余弦(0);
        assert_eq!((sin, cos), (0, 分数一));
        let (sin, cos) = 正弦余弦(四十五度);
        assert!((sin - 189_812_531).abs() <= 1 && (sin - cos).abs() <= 1, "{sin} {cos}");
    }

    #[test]
    fn ピタゴラス和は平方根の近似になる() {
        assert_eq!(ピタゴラス和(3 * 単位, 4 * 単位), 5 * 単位);
        assert_eq!(ピタゴラス和(0, 0), 0);
    }
}
