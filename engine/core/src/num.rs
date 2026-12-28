//! Arithmetic whose NaN, tie and signed-zero results are pinned (SIMULATION-0001): `f64::max` and
//! `f64::min` leave them to the platform.

#[inline(always)]
pub fn max(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

#[inline(always)]
pub fn min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

#[inline(always)]
pub fn maxf(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

#[inline(always)]
pub fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if high < value {
        high
    } else {
        value
    }
}

/// Nearest integer, halves away from zero.
#[inline(always)]
pub fn lround(value: f64) -> i32 {
    value.round() as i64 as i32
}

/// Denormals never survive in filter state, so output is the same with and without FTZ.
#[inline(always)]
pub fn flush(value: f64) -> f64 {
    if value.abs() < 1e-30 { 0.0 } else { value }
}

/// `lround` clamped to a param's whole-number choices.
#[inline(always)]
pub fn choice(value: f64, low: i32, high: i32) -> i32 {
    lround(value).clamp(low, high)
}

/// Wraps an angle into v1's (−270, 90].
pub fn wrap_degrees(angle: f64) -> f64 {
    let angle = if angle > 90.0 { angle - 360.0 } else { angle };
    if angle < -270.0 { angle + 360.0 } else { angle }
}
