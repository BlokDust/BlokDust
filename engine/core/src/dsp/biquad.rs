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

/// Chromium's blink::Biquad: the Web Audio BiquadFilterNode formulas, with lowpass and highpass Q in
/// dB, and shelves that ignore Q. Direct form I.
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

fn pass_filter(low: bool, f: f64, q: f64) -> Coefficients {
    let cutoff = clamp(f, 0.0, 1.0);
    if cutoff == 1.0 {
        return if low { PASS } else { SILENCE };
    }
    if cutoff <= 0.0 {
        return if low { SILENCE } else { PASS };
    }
    let resonance = dmath::exp10(q / 20.0);
    let theta = dmath::PI * cutoff;
    let alpha = dmath::sin(theta) / (2.0 * resonance);
    let cw = dmath::cos(theta);
    let (beta, sign) = if low { ((1.0 - cw) / 2.0, 2.0) } else { ((1.0 + cw) / 2.0, -2.0) };
    normalised(beta, sign * beta, beta, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
}

fn shelf(low: bool, f: f64, gain_db: f64) -> Coefficients {
    let cutoff = clamp(f, 0.0, 1.0);
    let a = dmath::exp10(gain_db / 40.0);
    if cutoff == 1.0 {
        return if low { gain(a * a) } else { PASS };
    }
    if cutoff <= 0.0 {
        return if low { PASS } else { gain(a * a) };
    }
    let w0 = dmath::PI * cutoff;
    let alpha = 0.5 * dmath::sin(w0) * ((a + 1.0 / a) * 0.0 + 2.0).sqrt();
    let k = dmath::cos(w0);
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
fn resonant(filter: Filter, f: f64, q: f64, gain_db: f64) -> Coefficients {
    let centre = if filter == Filter::Bandpass { max(0.0, f) } else { clamp(f, 0.0, 1.0) };
    let q = max(0.0, q);
    if !(centre > 0.0 && centre < 1.0) {
        return if filter == Filter::Bandpass { SILENCE } else { PASS };
    }
    let a = if filter == Filter::Peaking { dmath::exp10(gain_db / 40.0) } else { 1.0 };
    if q <= 0.0 {
        return match filter {
            Filter::Peaking => gain(a * a),
            Filter::Allpass => gain(-1.0),
            Filter::Notch => SILENCE,
            _ => PASS,
        };
    }
    let w0 = dmath::PI * centre;
    let alpha = dmath::sin(w0) / (2.0 * q);
    let k = -2.0 * dmath::cos(w0);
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
        let f = hz / (sample_rate * 0.5);
        self.coefficients = match filter {
            Filter::Lowpass | Filter::Highpass => pass_filter(filter == Filter::Lowpass, f, q),
            Filter::Lowshelf | Filter::Highshelf => shelf(filter == Filter::Lowshelf, f, gain_db),
            _ => resonant(filter, f, q, gain_db),
        };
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
