use super::tablebank::{BandMix, TableBank};
use crate::dmath;
use crate::num::clamp;

/// A Wavetable voice's oscillator. Its place in the table glides to where it is set, so an LFO's
/// steps never click.
#[derive(Clone, Copy, Debug)]
pub struct TableOscillator {
    table: i32,
    phase: f64,
    increment: f64,
    table_hz: f64,
    sample_rate: f64,
    position: f64,
    target: f64,
    glide: f64,
    bands: BandMix,
    tuned: bool,
}

impl Default for TableOscillator {
    fn default() -> Self {
        Self {
            table: 0,
            phase: 0.0,
            increment: 0.0,
            table_hz: 0.0,
            sample_rate: 48000.0,
            position: 0.0,
            target: 0.0,
            glide: 1.0,
            bands: BandMix::default(),
            tuned: false,
        }
    }
}

impl TableOscillator {
    pub fn set_table(&mut self, table: i32) {
        self.table = table;
    }

    /// Where in the table (0–1). `jump`: go there at once.
    pub fn set_position(&mut self, position: f64, jump: bool) {
        self.target = clamp(position, 0.0, 1.0);
        if jump {
            self.position = self.target;
        }
    }

    pub fn set_glide(&mut self, coefficient: f64) {
        self.glide = coefficient;
    }

    pub fn set_frequency(&mut self, note_hz: f64, bank: &TableBank, sample_rate: f64) {
        self.tuned = true;
        self.sample_rate = sample_rate;
        self.table_hz = note_hz.abs() / f64::from(TableBank::period(self.table));
        self.increment = self.table_hz / sample_rate;
        self.bands = bank.bands(self.table_hz);
    }

    /// Detuned by `cents` this sample, the bands following.
    #[inline]
    pub fn next_detuned(&mut self, cents: f64, bank: &TableBank) -> f64 {
        if cents == 0.0 || !self.tuned {
            return self.next(bank);
        }
        let hz = self.table_hz * dmath::exp2(cents / 1200.0);
        self.sample(bank.bands(hz), hz / self.sample_rate, bank)
    }

    #[inline]
    pub fn next(&mut self, bank: &TableBank) -> f64 {
        self.sample(self.bands, self.increment, bank)
    }

    pub fn skip(&mut self, samples: usize) {
        for _ in 0..samples {
            self.advance(self.increment);
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    #[inline(always)]
    fn sample(&mut self, bands: BandMix, increment: f64, bank: &TableBank) -> f64 {
        let value =
            if self.tuned { bank.read(self.table, self.position, bands, self.phase) } else { 0.0 };
        self.advance(increment);
        value
    }

    #[inline(always)]
    fn advance(&mut self, increment: f64) {
        self.phase += increment;
        self.phase -= self.phase as i64 as f64;
        self.position += self.glide * (self.target - self.position);
    }
}
