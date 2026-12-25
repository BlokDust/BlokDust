//! Deterministic transcendental functions (SIMULATION-0001): only exactly specified IEEE-754 basic
//! operations, so every platform produces the same bits. Accuracy is about 1 ulp.

use std::f64::consts;

pub const PI: f64 = consts::PI;
pub const TWO_PI: f64 = consts::TAU;

/// fdlibm minimax coefficients, valid for |x| <= pi/4.
#[inline(always)]
fn kernel_sin(x: f64) -> f64 {
    const S1: f64 = -1.66666666666666324348e-01;
    const S2: f64 = 8.33333333332248946124e-03;
    const S3: f64 = -1.98412698298579493134e-04;
    const S4: f64 = 2.75573137070700676789e-06;
    const S5: f64 = -2.50507602534068634195e-08;
    const S6: f64 = 1.58969099521155010221e-10;
    let z = x * x;
    x + x * z * (S1 + z * (S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)))))
}

#[inline(always)]
fn kernel_cos(x: f64) -> f64 {
    const C1: f64 = 4.16666666666666019037e-02;
    const C2: f64 = -1.38888888888741095749e-03;
    const C3: f64 = 2.48015872894767294178e-05;
    const C4: f64 = -2.75573143513906633035e-07;
    const C5: f64 = 2.08757232129817482790e-09;
    const C6: f64 = -1.13596475577881948265e-11;
    let z = x * x;
    1.0 - 0.5 * z + z * z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))))
}

/// Cody–Waite reduction: x = n·(π/2) + r, |r| <= π/4. Accurate for |x| < ~1e6.
#[inline(always)]
fn reduce(x: f64) -> (f64, i64) {
    const INV_PIO2: f64 = consts::FRAC_2_PI;
    const PIO2_HI: f64 = 1.57079632673412561417e+00;
    const PIO2_LO: f64 = 6.07710050650619224932e-11;
    let n = (x * INV_PIO2 + 0.5).floor();
    ((x - n * PIO2_HI) - n * PIO2_LO, n as i64 & 3)
}

#[inline]
pub fn sin(x: f64) -> f64 {
    let (r, quadrant) = reduce(x);
    match quadrant {
        0 => kernel_sin(r),
        1 => kernel_cos(r),
        2 => -kernel_sin(r),
        _ => -kernel_cos(r),
    }
}

#[inline]
pub fn cos(x: f64) -> f64 {
    let (r, quadrant) = reduce(x);
    match quadrant {
        0 => kernel_cos(r),
        1 => -kernel_sin(r),
        2 => -kernel_cos(r),
        _ => kernel_sin(r),
    }
}

#[inline(always)]
fn power_of_two(n: i32) -> f64 {
    f64::from_bits(((n + 1023) as u64) << 52)
}

/// x · 2^n, rounded once. `x` is near 1, so only extreme `n` leaves the normal range.
#[inline(always)]
fn ldexp(x: f64, n: i32) -> f64 {
    if (-1021..=1023).contains(&n) {
        x * power_of_two(n)
    } else if n > 0 {
        x * power_of_two(1023) * power_of_two((n - 1023).min(1023))
    } else {
        x * power_of_two(-1000) * power_of_two((n.max(-2000) + 1000).max(-1022))
    }
}

/// x = m · 2^e with |m| in [0.5, 1); zero, infinities and NaN come back as they are.
#[inline(always)]
fn frexp(x: f64) -> (f64, i32) {
    let bits = x.to_bits();
    let exponent = (bits >> 52 & 0x7ff) as i32;
    if exponent == 0x7ff || x == 0.0 {
        return (x, 0);
    }
    if exponent == 0 {
        let (m, e) = frexp(x * power_of_two(64));
        return (m, e - 64);
    }
    (f64::from_bits(bits & !(0x7ff << 52) | 1022 << 52), exponent - 1022)
}

/// 2^x: nearest integer n, then a Taylor series of e^(f·ln2) for f in [-0.5, 0.5].
#[inline]
pub fn exp2(x: f64) -> f64 {
    const LN2: f64 = consts::LN_2;
    const INVERSE_FACTORIALS: [f64; 13] = [
        1.0 / 479001600.0,
        1.0 / 39916800.0,
        1.0 / 3628800.0,
        1.0 / 362880.0,
        1.0 / 40320.0,
        1.0 / 5040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ];
    let n = (x + 0.5).floor();
    let t = (x - n) * LN2;
    let mut p = 1.0 / 6227020800.0;
    for c in INVERSE_FACTORIALS {
        p = p * t + c;
    }
    ldexp(p, n as i32)
}

#[inline]
pub fn exp10(x: f64) -> f64 {
    exp2(x * consts::LOG2_10)
}

#[inline]
pub fn exp(x: f64) -> f64 {
    exp2(x * consts::LOG2_E)
}

/// log2(x) for x > 0: the mantissa folded into [√½, √2), then a 2·atanh(s) series.
#[inline]
pub fn log2(x: f64) -> f64 {
    const INVERSE_ODDS: [f64; 10] = [
        1.0 / 19.0,
        1.0 / 17.0,
        1.0 / 15.0,
        1.0 / 13.0,
        1.0 / 11.0,
        1.0 / 9.0,
        1.0 / 7.0,
        1.0 / 5.0,
        1.0 / 3.0,
        1.0,
    ];
    let (mut m, mut e) = frexp(x);
    if m < consts::FRAC_1_SQRT_2 {
        m *= 2.0;
        e -= 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut p = 1.0 / 21.0;
    for c in INVERSE_ODDS {
        p = p * s2 + c;
    }
    f64::from(e) + 2.0 * s * p * consts::LOG2_E
}

#[inline]
pub fn log10(x: f64) -> f64 {
    log2(x) * consts::LOG10_2
}

/// x^y for x > 0 (0 for x == 0).
#[inline]
pub fn pow(x: f64, y: f64) -> f64 {
    if x > 0.0 { exp2(y * log2(x)) } else { 0.0 }
}

/// asin(x) for x in [-1, 1]: Newton iterations on `sin`, folded near |x| = 1.
pub fn asin(x: f64) -> f64 {
    if x < 0.0 {
        return -asin(-x);
    }
    if x >= 1.0 {
        return PI / 2.0;
    }
    if x > 0.5 {
        return PI / 2.0 - 2.0 * asin(((1.0 - x) * 0.5).sqrt());
    }
    let mut y = x + x * x * x / 6.0;
    for _ in 0..6 {
        y -= (sin(y) - x) / cos(y);
    }
    y
}
