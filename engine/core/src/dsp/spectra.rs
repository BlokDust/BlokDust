//! The inverse FFT both table banks are built with. Off the audio thread only.
use crate::dmath;
use crate::memory::{OutOfMemory, room};
use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn unit(angle: f64) -> Self {
        Self::new(dmath::cos(angle), dmath::sin(angle))
    }

    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::new(self.re * factor, self.im * factor)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
}

impl AddAssign for Complex {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self::new(self.re * other.re - self.im * other.im, self.re * other.im + self.im * other.re)
    }
}

/// For every power-of-two length from 2 to `max_size`, its len/2 values e^(2πik/len), starting at
/// index len/2 − 1.
pub fn twiddles(max_size: usize) -> Result<Vec<Complex>, OutOfMemory> {
    let lengths = std::iter::successors(Some(2), |len| Some(len * 2));
    let values = lengths.take_while(|&len| len <= max_size).flat_map(|len| {
        (0..len / 2).map(move |k| Complex::unit(dmath::TWO_PI * k as f64 / len as f64))
    });
    let mut twiddles = room(max_size - 1)?;
    twiddles.extend(values);
    Ok(twiddles)
}

pub(super) fn bit_reversed_pairs(n: usize) -> impl Iterator<Item = (usize, usize)> {
    let mut j = 0;
    (1..n).filter_map(move |i| {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        (i < j).then_some((i, j))
    })
}

/// In place, radix-2, unscaled.
pub fn inverse_fft(values: &mut [Complex], twiddles: &[Complex]) {
    let n = values.len();
    for (i, j) in bit_reversed_pairs(n) {
        values.swap(i, j);
    }
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let row = &twiddles[half - 1..len - 1];
        for group in values.chunks_exact_mut(len) {
            let (low, high) = group.split_at_mut(half);
            for ((a, b), &w) in low.iter_mut().zip(high).zip(row) {
                let (u, v) = (*a, *b * w);
                *a = u + v;
                *b = u - v;
            }
        }
        len *= 2;
    }
}
