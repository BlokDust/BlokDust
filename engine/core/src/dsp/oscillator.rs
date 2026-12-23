use super::wavetable::{Bands, Waveform, WavetableBank};
use crate::dmath;

/// v1's Tone.Oscillator, a Web Audio OscillatorNode: Chromium's band-limited tables, interpolated
/// inside a table and blended between the two bands around the pitch. Sine is computed directly.
/// Every call takes the bank the pitch was set with.
#[derive(Clone, Copy, Debug)]
pub struct Oscillator {
    bands: Bands,
    size: f64,
    index: f64,
    increment: f64,
    base_hz: f64,
    waveform: Waveform,
    tuned: bool,
}

impl Default for Oscillator {
    fn default() -> Self {
        Self {
            bands: Bands::default(),
            size: 4096.0,
            index: 0.0,
            increment: 0.0,
            base_hz: 0.0,
            waveform: Waveform::Triangle,
            tuned: false,
        }
    }
}

impl Oscillator {
    pub fn set_waveform(&mut self, waveform: Waveform) {
        self.waveform = waveform;
    }

    /// Must follow `set_waveform` when both change: it picks the bands for this pitch.
    pub fn set_frequency(&mut self, hz: f64, bank: &WavetableBank) {
        self.tuned = true;
        self.base_hz = hz;
        self.size = f64::from(bank.size());
        self.increment = bank.increment(hz);
        if self.waveform != Waveform::Sine {
            self.bands = bank.bands(self.waveform, hz);
        }
    }

    /// Detuned by `cents` this sample; the bands follow the instantaneous frequency, as in
    /// Chromium's a-rate path.
    #[inline]
    pub fn next_detuned(&mut self, cents: f64, bank: &WavetableBank) -> f64 {
        if cents == 0.0 || !self.tuned {
            return self.next(bank);
        }
        let hz = self.base_hz * dmath::exp2(cents / 1200.0);
        let bands = match self.waveform {
            Waveform::Sine => self.bands,
            shape => bank.bands(shape, hz),
        };
        let value = self.sample(bands, bank);
        self.advance(bank.increment(hz));
        value
    }

    #[inline]
    pub fn next(&mut self, bank: &WavetableBank) -> f64 {
        let value = self.sample(self.bands, bank);
        self.advance(self.increment);
        value
    }

    #[inline(always)]
    fn sample(&self, bands: Bands, bank: &WavetableBank) -> f64 {
        if self.waveform == Waveform::Sine || !self.tuned {
            return dmath::sin(dmath::TWO_PI * (self.index / self.size));
        }
        let high = bank.read(bands.higher, self.index);
        let low = bank.read(bands.lower, self.index);
        high + bands.mix * (low - high)
    }

    /// Advances without output, with exactly the arithmetic of `next`, so phase never depends on
    /// when the oscillator is heard.
    pub fn skip(&mut self, samples: usize) {
        for _ in 0..samples {
            self.advance(self.increment);
        }
    }

    pub fn reset(&mut self) {
        self.index = 0.0;
    }

    #[inline(always)]
    fn advance(&mut self, increment: f64) {
        self.index += increment;
        self.index -= (self.index / self.size).floor() * self.size;
    }
}
