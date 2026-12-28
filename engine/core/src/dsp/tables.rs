//! What each of the Wavetable block's tables sounds like: harmonic amplitudes and phases.
use super::spectra::{Complex, inverse_fft};
use crate::dmath;
use crate::num::{clamp, lround};

pub const PARTIALS: usize = 512;
pub const TWIDDLE_SIZE: usize = 4096;

pub const NAMES: [&str; 9] =
    ["BELL", "CHIME", "GLASS", "GONG", "VOICE", "SWEEP", "SYNC", "FOLD", "PULSE"];
/// Note cycles per table cycle: inharmonic tables put their partials at h / period of the note.
pub const PERIODS: [i32; NAMES.len()] = [20, 8, 48, 24, 1, 1, 1, 1, 1];

/// Harmonic amplitude · e^(iφ), in sine phase.
struct Partials<'a> {
    harmonics: &'a mut [Complex],
    cycle: &'a mut [Complex; TWIDDLE_SIZE],
    period: f64,
}

impl Partials<'_> {
    /// Adds one at `ratio` times the note.
    fn add(&mut self, ratio: f64, amplitude: f64, phase: f64) {
        let h = lround(ratio * self.period);
        if h < 1 || h > PARTIALS as i32 || amplitude == 0.0 {
            return;
        }
        self.harmonics[h as usize] += Complex::unit(phase).scale(amplitude);
    }

    fn whole(&self, ratio: f64) -> i32 {
        (ratio * self.period) as i32
    }

    /// The harmonics of a waveform drawn over one cycle.
    fn add_cycle(&mut self, twiddles: &[Complex], wave: impl Fn(f64) -> f64) {
        let m = TWIDDLE_SIZE as f64;
        for (i, value) in self.cycle.iter_mut().enumerate() {
            *value = Complex::new(wave(i as f64 / m), 0.0).conj();
        }
        inverse_fft(self.cycle, twiddles);
        for (harmonic, value) in self.harmonics.iter_mut().zip(&*self.cycle).skip(1) {
            *harmonic = value.conj() * Complex::new(0.0, 2.0 / m);
        }
    }
}

/// A fixed phase per harmonic (splitmix64), which spreads a dense spectrum's peaks so its level
/// holds up.
fn phase_of(harmonic: i32, salt: u64) -> f64 {
    let mut z = (harmonic as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(salt);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 * (1.0 / 9007199254740992.0) * dmath::TWO_PI
}

/// `p` (0–1) across evenly spaced keys.
fn across<const N: usize>(keys: [f64; N], p: f64) -> f64 {
    let x = clamp(p, 0.0, 1.0) * (N - 1) as f64;
    let i = (x as usize).min(N - 2);
    keys[i] + (x - i as f64) * (keys[i + 1] - keys[i])
}

/// A church bell's partials; `p` is the time after the strike, when higher ones die sooner.
fn bell(c: &mut Partials, p: f64) {
    const PARTS: [(f64, f64); 15] = [
        (0.5, 0.55),
        (1.0, 0.7),
        (1.2, 0.9),
        (1.5, 0.4),
        (2.0, 1.0),
        (2.5, 0.45),
        (2.65, 0.5),
        (3.0, 0.35),
        (4.0, 0.3),
        (4.2, 0.18),
        (5.35, 0.22),
        (6.0, 0.12),
        (6.65, 0.1),
        (8.0, 0.08),
        (9.35, 0.05),
    ];
    for (ratio, level) in PARTS {
        c.add(ratio, level * dmath::exp(-p * 2.2 * ratio), phase_of(c.whole(ratio), 11));
    }
}

/// A free metal bar's modes; `p` is the mallet, soft to hard.
fn chime(c: &mut Partials, p: f64) {
    let slope = 2.4 - 2.0 * p;
    for ratio in [1.0, 2.756, 5.404, 8.933, 13.344, 18.638] {
        c.add(ratio, dmath::pow(ratio, -slope), phase_of(c.whole(ratio), 23));
    }
}

/// A rubbed glass: each mode is a close pair, so it beats. `p` goes from a soft rub to a strike.
fn glass(c: &mut Partials, p: f64) {
    const MODES: [(f64, f64); 4] = [(1.0, 1.0), (2.71, 0.5), (5.15, 0.28), (8.27, 0.14)];
    for (i, (ratio, level)) in (0..).zip(MODES) {
        let amplitude = level * if i == 0 { 1.0 } else { 0.15 + 0.85 * p };
        let split = (f64::from(i) + 1.0) / c.period;
        let partner = 0.3 + 0.7 * p;
        c.add(ratio, amplitude, phase_of(i, 31));
        c.add(ratio + split, amplitude * partner, phase_of(i + 8, 31));
    }
}

/// A circular plate's modes. `p` goes from a drum to a gong, with a wash of close partials.
fn gong(c: &mut Partials, p: f64) {
    const MODES: [f64; 20] = [
        1.000, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.600, 3.652, 4.060, 4.154, 4.601,
        4.832, 4.903, 5.131, 5.412, 5.977, 6.209, 6.528,
    ];
    let slope = 2.6 - 2.0 * p;
    for ratio in MODES {
        c.add(ratio, dmath::pow(ratio, -slope), phase_of(c.whole(ratio), 41));
    }
    let period = c.period as i32;
    for h in (7 * period..=13 * period).step_by(3) {
        let ratio = f64::from(h) / f64::from(period);
        let amplitude = 0.12
            * p
            * p
            * (0.4 + 0.6 * phase_of(h, 43) / dmath::TWO_PI)
            * dmath::pow(ratio / 7.0, -1.5);
        c.add(ratio, amplitude, phase_of(h, 47));
    }
}

/// A sung vowel: a buzz shaped by the formants of U, O, A, E, I (Peterson & Barney's men), laid out
/// for a 110 Hz voice.
fn voice(c: &mut Partials, p: f64) {
    let formants = [
        across([300.0, 570.0, 730.0, 530.0, 270.0], p),
        across([870.0, 840.0, 1090.0, 1840.0, 2290.0], p),
        across([2240.0, 2410.0, 2440.0, 2480.0, 3010.0], p),
        3400.0,
    ];
    const WIDTHS: [f64; 4] = [80.0, 100.0, 150.0, 250.0];
    const LEVELS: [f64; 4] = [1.0, 0.7, 0.35, 0.15];
    for h in 1..=60 {
        let h = f64::from(h);
        let mut envelope = 0.0;
        for ((formant, width), level) in formants.iter().zip(WIDTHS).zip(LEVELS) {
            let d = (110.0 * h - formant) / width;
            envelope += level / (1.0 + d * d);
        }
        c.add(h, envelope * dmath::pow(h, -0.6), 0.0);
    }
}

/// One loud harmonic over a quiet buzz, climbing from the 2nd to the 32nd.
fn sweep(c: &mut Partials, p: f64) {
    let centre = 1.0 + 4.0 * p;
    for h in 1..=64 {
        let h = f64::from(h);
        let d = (dmath::log2(h) - centre) / 0.12;
        c.add(h, 0.3 / h + dmath::exp(-d * d), 0.0);
    }
}

/// A pulse narrowing from square to a click.
fn pulse(c: &mut Partials, p: f64) {
    let width = 0.5 - 0.48 * p;
    for h in 1..=PARTIALS as i32 {
        let h = f64::from(h);
        let amplitude = 2.0 / (dmath::PI * h) * dmath::sin(dmath::PI * h * width);
        c.add(h, amplitude, 0.5 * dmath::PI);
    }
}

/// Frame `p` (0–1) of `table`.
pub fn spectrum(
    table: usize,
    p: f64,
    harmonics: &mut [Complex],
    cycle: &mut [Complex; TWIDDLE_SIZE],
    twiddles: &[Complex],
) {
    harmonics.fill(Complex::ZERO);
    let mut c = Partials { harmonics, cycle, period: f64::from(PERIODS[table]) };
    match NAMES[table] {
        "BELL" => bell(&mut c, p),
        "CHIME" => chime(&mut c, p),
        "GLASS" => glass(&mut c, p),
        "GONG" => gong(&mut c, p),
        "VOICE" => voice(&mut c, p),
        "SWEEP" => sweep(&mut c, p),
        // A saw hard-synced to the note, its own pitch rising three octaves.
        "SYNC" => {
            let ratio = dmath::exp2(3.0 * p);
            c.add_cycle(twiddles, |t| {
                let s = t * ratio;
                2.0 * (s - s.floor()) - 1.0
            });
        }
        // A sine folded back on itself harder and harder.
        "FOLD" => {
            let gain = 1.0 + 9.0 * p;
            c.add_cycle(twiddles, |t| {
                dmath::sin(0.5 * dmath::PI * gain * dmath::sin(dmath::TWO_PI * t))
            });
        }
        _ => pulse(&mut c, p),
    }
}
