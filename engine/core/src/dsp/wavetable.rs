//! Band-limited oscillator tables, ported from Chromium's PeriodicWaveHandler (BSD licence, © The
//! Chromium Authors; see NOTICE.md): v1's square, triangle and saw are exactly these tables.
use super::spectra::{Complex, inverse_fft, twiddles};
use crate::dmath;
use crate::memory::{OutOfMemory, filled, room};
use crate::num::{clamp, max};

const BANDS_PER_OCTAVE: u32 = 3;
const CENTS_PER_BAND: f64 = 1200.0 / BANDS_PER_OCTAVE as f64;

/// v1 `App.Audio.WaveformTypeIndex`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Waveform {
    #[default]
    Sine,
    Square,
    Triangle,
    Saw,
}

impl Waveform {
    pub fn from_index(index: i32) -> Self {
        match index {
            ..=0 => Self::Sine,
            1 => Self::Square,
            2 => Self::Triangle,
            _ => Self::Saw,
        }
    }
}

/// The two tables around a pitch, by where they start, and how far to blend toward the lower one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bands {
    pub higher: usize,
    pub lower: usize,
    pub mix: f64,
}

/// Built once per sample rate and shared read-only by every oscillator.
#[derive(Debug)]
pub struct WavetableBank {
    sample_rate: f64,
    size: usize,
    ranges: usize,
    lowest_hz: f64,
    /// [shape][range][sample]
    tables: Vec<f32>,
}

/// Chromium's Fourier sine coefficient of partial `n`.
fn coefficient(shape: Waveform, n: usize) -> f64 {
    let factor = 2.0 / (n as f64 * dmath::PI);
    let odd = n & 1 == 1;
    match shape {
        Waveform::Square if odd => 2.0 * factor,
        Waveform::Triangle if odd => {
            2.0 * factor * factor * if ((n - 1) >> 1) & 1 == 1 { -1.0 } else { 1.0 }
        }
        Waveform::Square | Waveform::Triangle => 0.0,
        Waveform::Saw => factor * if odd { 1.0 } else { -1.0 },
        Waveform::Sine => f64::from(u8::from(n == 1)),
    }
}

fn band_spectrum(shape: Waveform, range: usize, spectrum: &mut [Complex]) {
    let size = spectrum.len();
    let half = size / 2;
    let culling = dmath::exp2(-(range as f64 * CENTS_PER_BAND) / 1200.0);
    let partials = (culling * half as f64) as usize;
    spectrum.fill(Complex::ZERO);
    for n in 1..half.min(partials + 1) {
        let b = coefficient(shape, n);
        spectrum[n] = Complex::new(0.0, -0.5 * b);
        spectrum[size - n] = Complex::new(0.0, 0.5 * b);
    }
}

impl WavetableBank {
    pub fn new(sample_rate: f64) -> Result<Self, OutOfMemory> {
        let size = match sample_rate {
            rate if rate <= 24000.0 => 2048,
            rate if rate <= 88200.0 => 4096,
            _ => 16384usize,
        };
        let ranges = (BANDS_PER_OCTAVE * size.ilog2()) as usize;
        let twiddles = twiddles(size)?;
        let mut tables = room(3 * ranges * size)?;
        let mut spectrum = filled(Complex::ZERO, size)?;
        for shape in [Waveform::Square, Waveform::Triangle, Waveform::Saw] {
            let mut scale = 1.0;
            for range in 0..ranges {
                if cfg!(miri) {
                    tables.resize(tables.len() + size, 0.0);
                    continue;
                }
                band_spectrum(shape, range, &mut spectrum);
                inverse_fft(&mut spectrum, &twiddles);
                if range == 0 {
                    let peak = spectrum.iter().fold(0.0, |peak, c| max(peak, c.re.abs()));
                    if peak > 0.0 {
                        scale = 1.0 / peak;
                    }
                }
                tables.extend(spectrum.iter().map(|c| (c.re * scale) as f32));
            }
        }
        Ok(Self { sample_rate, size, ranges, lowest_hz: sample_rate / size as f64, tables })
    }

    pub fn size(&self) -> u32 {
        self.size as u32
    }

    /// Table positions per sample at `hz`.
    #[inline(always)]
    pub fn increment(&self, hz: f64) -> f64 {
        hz * self.size as f64 / self.sample_rate
    }

    /// Chromium's WaveDataForFundamentalFrequency.
    #[inline]
    pub fn bands(&self, shape: Waveform, hz: f64) -> Bands {
        let hz = hz.abs();
        let ratio = if hz > 0.0 { hz / self.lowest_hz } else { 0.5 };
        let cents = dmath::log2(ratio) * 1200.0;
        let range = clamp(1.0 + cents / CENTS_PER_BAND, 0.0, (self.ranges - 1) as f64);
        let higher = range as usize;
        let lower = (higher + 1).min(self.ranges - 1);
        let shape = match shape {
            Waveform::Square => 0,
            Waveform::Triangle => 1,
            Waveform::Sine | Waveform::Saw => 2,
        };
        let start = |range: usize| (shape * self.ranges + range) * self.size;
        Bands { higher: start(higher), lower: start(lower), mix: range - higher as f64 }
    }

    /// The table starting at `start`, linearly interpolated at `index` (which wraps).
    #[inline(always)]
    pub fn read(&self, start: usize, index: f64) -> f64 {
        let table = &self.tables[start..start + self.size];
        let whole = index as u32;
        let fraction = index - f64::from(whole);
        let mask = table.len() - 1;
        let a = table[whole as usize & mask];
        let b = table[(whole as usize + 1) & mask];
        f64::from(a) + fraction * f64::from(b - a)
    }
}
