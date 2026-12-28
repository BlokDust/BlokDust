use crate::dmath;
use crate::num::{clamp, flush, max};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Lowpass,
    Highpass,
    Bandpass,
    Lowshelf,
    Highshelf,
    Peaking,
    Notch,
    Allpass,
}

/// [b0, b1, b2, a1, a2], normalised.
type Coefficients = [f64; 5];

const PASS: Coefficients = [1.0, 0.0, 0.0, 0.0, 0.0];
const SILENCE: Coefficients = [0.0; 5];

/// Chromium's blink::Biquad, Web Audio's BiquadFilterNode: lowpass and highpass Q are in dB, and
/// shelves ignore Q. Direct form I.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    coefficients: Coefficients,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self { coefficients: PASS, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }
}

fn normalised(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Coefficients {
    let i = 1.0 / a0;
    [b0 * i, b1 * i, b2 * i, a1 * i, a2 * i]
}

fn gain(value: f64) -> Coefficients {
    normalised(value, 0.0, 0.0, 1.0, 0.0, 0.0)
}

/// A frequency on the unit circle; Nyquist is 1.
#[derive(Clone, Copy, Debug)]
pub struct Angle {
    /// Unclamped.
    frequency: f64,
    sin: f64,
    cos: f64,
}

impl Angle {
    #[inline]
    pub fn new(hz: f64, sample_rate: f64) -> Self {
        let frequency = hz / (sample_rate * 0.5);
        let angle = dmath::PI * clamp(frequency, 0.0, 1.0);
        Self { frequency, sin: dmath::sin(angle), cos: dmath::cos(angle) }
    }
}

pub fn resonance(q_db: f64) -> f64 {
    dmath::exp10(q_db / 20.0)
}

pub fn amplitude(gain_db: f64) -> f64 {
    dmath::exp10(gain_db / 40.0)
}

fn pass_filter(low: bool, angle: Angle, resonance: f64) -> Coefficients {
    let cutoff = clamp(angle.frequency, 0.0, 1.0);
    if cutoff == 1.0 {
        return if low { PASS } else { SILENCE };
    }
    if cutoff <= 0.0 {
        return if low { SILENCE } else { PASS };
    }
    let alpha = angle.sin / (2.0 * resonance);
    let cw = angle.cos;
    let (beta, sign) = if low { ((1.0 - cw) / 2.0, 2.0) } else { ((1.0 + cw) / 2.0, -2.0) };
    normalised(beta, sign * beta, beta, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
}

fn shelf(low: bool, angle: Angle, a: f64) -> Coefficients {
    let cutoff = clamp(angle.frequency, 0.0, 1.0);
    if cutoff == 1.0 {
        return if low { gain(a * a) } else { PASS };
    }
    if cutoff <= 0.0 {
        return if low { PASS } else { gain(a * a) };
    }
    let alpha = 0.5 * angle.sin * ((a + 1.0 / a) * 0.0 + 2.0).sqrt();
    let k = angle.cos;
    let k2 = 2.0 * a.sqrt() * alpha;
    let (ap, am) = (a + 1.0, a - 1.0);
    if low {
        normalised(
            a * (ap - am * k + k2),
            2.0 * a * (am - ap * k),
            a * (ap - am * k - k2),
            ap + am * k + k2,
            -2.0 * (am + ap * k),
            ap + am * k - k2,
        )
    } else {
        normalised(
            a * (ap + am * k + k2),
            -2.0 * a * (am + ap * k),
            a * (ap + am * k - k2),
            ap - am * k + k2,
            2.0 * (am - ap * k),
            ap - am * k - k2,
        )
    }
}

/// Bandpass, notch, allpass and peaking.
fn resonant(filter: Filter, angle: Angle, q: f64, a: f64) -> Coefficients {
    let f = angle.frequency;
    let centre = if filter == Filter::Bandpass { max(0.0, f) } else { clamp(f, 0.0, 1.0) };
    let q = max(0.0, q);
    if !(centre > 0.0 && centre < 1.0) {
        return if filter == Filter::Bandpass { SILENCE } else { PASS };
    }
    if q <= 0.0 {
        return match filter {
            Filter::Peaking => gain(a * a),
            Filter::Allpass => gain(-1.0),
            Filter::Notch => SILENCE,
            _ => PASS,
        };
    }
    let alpha = angle.sin / (2.0 * q);
    let k = -2.0 * angle.cos;
    match filter {
        Filter::Peaking => {
            normalised(1.0 + alpha * a, k, 1.0 - alpha * a, 1.0 + alpha / a, k, 1.0 - alpha / a)
        }
        Filter::Allpass => normalised(1.0 - alpha, k, 1.0 + alpha, 1.0 + alpha, k, 1.0 - alpha),
        Filter::Notch => normalised(1.0, k, 1.0, 1.0 + alpha, k, 1.0 - alpha),
        _ => normalised(alpha, 0.0, -alpha, 1.0 + alpha, k, 1.0 - alpha),
    }
}

impl Biquad {
    #[inline]
    pub fn set(&mut self, filter: Filter, hz: f64, q: f64, gain_db: f64, sample_rate: f64) {
        let angle = Angle::new(hz, sample_rate);
        self.coefficients = match filter {
            Filter::Lowpass | Filter::Highpass => {
                pass_filter(filter == Filter::Lowpass, angle, resonance(q))
            }
            Filter::Lowshelf | Filter::Highshelf => {
                shelf(filter == Filter::Lowshelf, angle, amplitude(gain_db))
            }
            Filter::Peaking => resonant(filter, angle, q, amplitude(gain_db)),
            _ => resonant(filter, angle, q, 1.0),
        };
    }

    /// `set` for a filter swept every sample: the caller keeps what does not move.
    #[inline(always)]
    pub fn set_lowpass(&mut self, angle: Angle, resonance: f64) {
        self.coefficients = pass_filter(true, angle, resonance);
    }

    #[inline(always)]
    pub fn set_peaking(&mut self, angle: Angle, q: f64, amplitude: f64) {
        self.coefficients = resonant(Filter::Peaking, angle, q, amplitude);
    }

    #[inline(always)]
    pub fn process(&mut self, input: f32) -> f32 {
        let x = f64::from(input);
        let [b0, b1, b2, a1, a2] = self.coefficients;
        let y = b0 * x + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = flush(y);
        self.y1 as f32
    }

    /// One AudioParam drives every channel of a node: the same response, with its own state.
    #[inline(always)]
    pub fn copy_response(&mut self, other: &Self) {
        self.coefficients = other.coefficients;
    }
}

/// Biquads in series per channel: Tone.Filter (one) or Tone.EQMultiband (several).
#[derive(Clone, Copy, Debug)]
pub struct BiquadChain<const N: usize> {
    left: [Biquad; N],
    right: [Biquad; N],
}

impl<const N: usize> Default for BiquadChain<N> {
    fn default() -> Self {
        Self { left: [Biquad::default(); N], right: [Biquad::default(); N] }
    }
}

impl<const N: usize> BiquadChain<N> {
    pub fn set(&mut self, i: usize, filter: Filter, hz: f64, q: f64, gain_db: f64, rate: f64) {
        self.left[i].set(filter, hz, q, gain_db, rate);
        self.right[i].copy_response(&self.left[i]);
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            for (biquad_l, biquad_r) in self.left.iter_mut().zip(&mut self.right) {
                *l = biquad_l.process(*l);
                *r = biquad_r.process(*r);
            }
        }
    }
}
