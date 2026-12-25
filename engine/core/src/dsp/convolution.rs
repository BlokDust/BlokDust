//! The impulse responses of fx.convolver, a Chromium ConvolverNode with its normalisation: taps
//! [0, 128) run in direct form, [128, 1024) as 128-sample FFT partitions, the rest as 1024-sample
//! ones. A stage whose taps start at or after its block size is always on time, so the sum has no
//! latency.
use super::spectra::bit_reversed_pairs;
use crate::dmath;
use crate::memory::{OutOfMemory, zeros};
use crate::num::min;
use crate::rng::Pcg32;
use std::sync::LazyLock;

pub(super) const FFT_MAX: usize = 2048;
pub(super) const DIRECT: usize = 128;
pub(super) const HEAD: usize = 128;
pub(super) const HEAD_END: usize = 1024;
pub(super) const TAIL: usize = 1024;
pub(super) const HEAD_PARTS: usize = (HEAD_END - DIRECT) / HEAD;
pub(super) const HEAD_BINS: usize = HEAD + 1;
pub(super) const TAIL_BINS: usize = TAIL + 1;

/// Cosines and sines for every power-of-two length, the len/2 values of each starting at len/2 − 1.
#[derive(Debug)]
pub(super) struct Twiddles {
    cos: [f32; FFT_MAX - 1],
    sin: [f32; FFT_MAX - 1],
}

/// Forced by `reserve`, so the audio thread only ever reads it.
static TWIDDLES: LazyLock<Twiddles> = LazyLock::new(|| {
    let mut twiddles = Twiddles { cos: [0.0; FFT_MAX - 1], sin: [0.0; FFT_MAX - 1] };
    let mut half = 1;
    while half < FFT_MAX {
        for k in 0..half {
            let step = k * (FFT_MAX / (2 * half));
            let angle = dmath::TWO_PI * step as f64 / FFT_MAX as f64;
            twiddles.cos[half - 1 + k] = dmath::cos(angle) as f32;
            twiddles.sin[half - 1 + k] = dmath::sin(angle) as f32;
        }
        half *= 2;
    }
    twiddles
});

pub(super) fn twiddles() -> &'static Twiddles {
    &TWIDDLES
}

/// A spectrum or complex signal, real and imaginary parts apart.
#[derive(Clone, Debug, Default)]
pub(super) struct Split {
    pub re: Vec<f32>,
    pub im: Vec<f32>,
}

impl Split {
    pub fn zeros(len: usize) -> Result<Self, OutOfMemory> {
        Ok(Self { re: zeros(len)?, im: zeros(len)? })
    }

    pub fn clear(&mut self) {
        self.re.fill(0.0);
        self.im.fill(0.0);
    }

    pub fn part(&self, index: usize, bins: usize) -> (&[f32], &[f32]) {
        let range = index * bins..(index + 1) * bins;
        (&self.re[range.clone()], &self.im[range])
    }

    pub fn part_mut(&mut self, index: usize, bins: usize) -> (&mut [f32], &mut [f32]) {
        let range = index * bins..(index + 1) * bins;
        (&mut self.re[range.clone()], &mut self.im[range])
    }

    /// self += a · b
    pub fn accumulate(&mut self, a: (&[f32], &[f32]), b: (&[f32], &[f32])) {
        let bins = self.re.len();
        let (re, im) = (&mut self.re[..bins], &mut self.im[..bins]);
        let (a_re, a_im, b_re, b_im) = (&a.0[..bins], &a.1[..bins], &b.0[..bins], &b.1[..bins]);
        for k in 0..bins {
            re[k] += a_re[k] * b_re[k] - a_im[k] * b_im[k];
            im[k] += a_re[k] * b_im[k] + a_im[k] * b_re[k];
        }
    }
}

/// In place, radix-2, unscaled. Forward uses e^(−iωk).
fn fft(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    let im = &mut im[..n];
    for (i, j) in bit_reversed_pairs(n) {
        re.swap(i, j);
        im.swap(i, j);
    }
    let twiddles = twiddles();
    let mut half = 1;
    while half < n {
        let cos = &twiddles.cos[half - 1..2 * half - 1];
        let sin = &twiddles.sin[half - 1..2 * half - 1];
        let groups = re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half));
        for (group_re, group_im) in groups {
            let (a_re, b_re) = group_re.split_at_mut(half);
            let (a_im, b_im) = group_im.split_at_mut(half);
            let (b_re, a_im, b_im) = (&mut b_re[..half], &mut a_im[..half], &mut b_im[..half]);
            let a_re = &mut a_re[..half];
            for k in 0..half {
                let wr = cos[k];
                let wi = if inverse { sin[k] } else { -sin[k] };
                let vr = b_re[k] * wr - b_im[k] * wi;
                let vi = b_re[k] * wi + b_im[k] * wr;
                b_re[k] = a_re[k] - vr;
                b_im[k] = a_im[k] - vi;
                a_re[k] += vr;
                a_im[k] += vi;
            }
        }
        half *= 2;
    }
}

/// Bins 0 to n/2 of the real `signal`, zero-padded to n, where `out` holds n/2 + 1 bins.
pub(super) fn half_spectrum(signal: &[f32], out: (&mut [f32], &mut [f32]), scratch: &mut Split) {
    let bins = out.0.len();
    let n = 2 * (bins - 1);
    let (re, im) = (&mut scratch.re[..n], &mut scratch.im[..n]);
    re[..signal.len()].copy_from_slice(signal);
    re[signal.len()..].fill(0.0);
    im.fill(0.0);
    fft(re, im, false);
    out.0.copy_from_slice(&re[..bins]);
    out.1.copy_from_slice(&im[..bins]);
}

/// The second half of the real signal whose half spectrum this is, into `out` (n/2 samples).
pub(super) fn inverse_second_half(spectrum: &Split, out: &mut [f32], scratch: &mut Split) {
    let half = out.len();
    let n = 2 * half;
    let (re, im) = (&mut scratch.re[..n], &mut scratch.im[..n]);
    re[..=half].copy_from_slice(&spectrum.re[..=half]);
    im[..=half].copy_from_slice(&spectrum.im[..=half]);
    for k in half + 1..n {
        re[k] = spectrum.re[n - k];
        im[k] = -spectrum.im[n - k];
    }
    fft(re, im, true);
    let scale = 1.0 / n as f32;
    for (sample, value) in out.iter_mut().zip(&re[half..]) {
        *sample = value * scale;
    }
}

/// One channel of a response, ready to convolve with.
#[derive(Clone, Debug, Default)]
pub(super) struct KernelChannel {
    response: Vec<f32>,
    pub direct: Vec<f32>,
    pub head: Split,
    pub tail: Split,
}

/// The spectra of one stereo impulse response.
#[derive(Clone, Debug, Default)]
pub struct ConvolutionKernel {
    pub(super) taps: usize,
    pub(super) tail_parts: usize,
    pub(super) channels: [KernelChannel; 2],
    max_taps: usize,
    max_tail_parts: usize,
    scratch: Split,
}

/// Chromium's Reverb::CalculateNormalizationScale.
fn normalisation(channels: &[&[f32]], sample_rate: f64) -> f64 {
    let samples = channels.iter().copied().flatten();
    let energy = samples.fold(0.0, |sum, &x| sum + f64::from(x) * f64::from(x));
    let count = channels.len() as f64 * channels[0].len() as f64;
    let power = (energy / count).sqrt();
    let power = if power >= 0.000125 { power } else { 0.000125 };
    (1.0 / power) * dmath::exp10(-58.0 * 0.05) * (44100.0 / sample_rate)
}

impl ConvolutionKernel {
    /// Allocates room for responses up to `max_taps`.
    pub fn with_capacity(max_taps: usize) -> Result<Self, OutOfMemory> {
        LazyLock::force(&TWIDDLES);
        let max_taps = max_taps.max(HEAD_END);
        let max_tail_parts = (max_taps - HEAD_END).div_ceil(TAIL);
        // Padded to whole tail partitions, as the last one reads a full block.
        let channel = || -> Result<KernelChannel, OutOfMemory> {
            Ok(KernelChannel {
                response: zeros(HEAD_END + max_tail_parts * TAIL)?,
                direct: zeros(DIRECT)?,
                head: Split::zeros(HEAD_PARTS * HEAD_BINS)?,
                tail: Split::zeros(max_tail_parts * TAIL_BINS)?,
            })
        };
        Ok(Self {
            channels: [channel()?, channel()?],
            max_taps,
            max_tail_parts,
            scratch: Split::zeros(FFT_MAX)?,
            ..Self::default()
        })
    }

    pub fn valid(&self) -> bool {
        self.taps > 0
    }

    pub fn max_tail_parts(&self) -> usize {
        self.max_tail_parts
    }

    /// Resampled linearly to `sample_rate` and cut to the capacity; mono without `right`. Does not
    /// allocate.
    pub fn build(&mut self, left: &[f32], right: Option<&[f32]>, rate: f64, sample_rate: f64) {
        self.taps = 0;
        self.tail_parts = 0;
        let frames = left.len();
        if frames == 0 || self.max_taps == 0 {
            return;
        }
        let step = rate / sample_rate;
        let resampled = (frames as f64 / step).floor() as i32;
        let taps = resampled.min(self.max_taps as i32);
        if taps <= 0 {
            return;
        }
        let taps = taps as usize;
        let sources = [left, right.unwrap_or(left)];
        let scale = normalisation(&sources[..1 + usize::from(right.is_some())], sample_rate);
        let tail_parts = taps.saturating_sub(HEAD_END).div_ceil(TAIL);
        for (channel, source) in self.channels.iter_mut().zip(sources) {
            channel.response[taps..].fill(0.0);
            for (n, sample) in channel.response[..taps].iter_mut().enumerate() {
                let position = n as f64 * step;
                let index = position as u32;
                let fraction = position - f64::from(index);
                let at = |i: usize| source.get(i).map_or(0.0, |&x| f64::from(x));
                let (a, b) = (at(index as usize), at(index as usize + 1));
                *sample = ((a + fraction * (b - a)) * scale) as f32;
            }
            channel.transform(tail_parts, &mut self.scratch);
        }
        self.tail_parts = tail_parts;
        self.taps = taps;
    }
}

impl KernelChannel {
    fn transform(&mut self, tail_parts: usize, scratch: &mut Split) {
        let (direct, rest) = self.response.split_at(DIRECT);
        let (head, tail) = rest.split_at(HEAD_END - DIRECT);
        self.direct.copy_from_slice(direct);
        for (part, taps) in head.chunks_exact(HEAD).enumerate() {
            half_spectrum(taps, self.head.part_mut(part, HEAD_BINS), scratch);
        }
        for (part, taps) in tail.chunks_exact(TAIL).take(tail_parts).enumerate() {
            half_spectrum(taps, self.tail.part_mut(part, TAIL_BINS), scratch);
        }
    }
}

/// The built-in response: a stereo hall of decorrelated noise with a 2.4 s RT60, its highs dying
/// faster.
pub fn make_default_impulse(left: &mut [f32], right: &mut [f32], sample_rate: f64) {
    let mut rng = Pcg32::new(0xB10C_D057, 0x1235);
    let (mut held_left, mut held_right) = (0.0, 0.0);
    let pre_delay = (0.012 * sample_rate) as i32;
    for (n, (l, r)) in left.iter_mut().zip(right).enumerate() {
        let n = n as i32;
        let t = f64::from(n) / sample_rate;
        let noise_left = f64::from(rng.next_f32()) * 2.0 - 1.0;
        let noise_right = f64::from(rng.next_f32()) * 2.0 - 1.0;
        let cutoff = 1500.0 + 9000.0 * dmath::exp(-t * 0.9);
        let c = dmath::exp(-dmath::TWO_PI * cutoff / sample_rate);
        held_left = (1.0 - c) * noise_left + c * held_left;
        held_right = (1.0 - c) * noise_right + c * held_right;
        let envelope = if n < pre_delay {
            0.0
        } else {
            let attack = min(1.0, f64::from(n - pre_delay) / (0.004 * sample_rate));
            dmath::exp(-6.907755 * t / 2.4) * attack
        };
        *l = (held_left * envelope) as f32;
        *r = (held_right * envelope) as f32;
    }
}
