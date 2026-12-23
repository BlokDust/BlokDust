use super::tablebank::{BandMix, Cycles, TableBank};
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
    /// For `table`, `position` and `bands`, unless stale.
    cycles: Cycles,
    stale: bool,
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
            cycles: Cycles::default(),
            stale: true,
            tuned: false,
        }
    }
}

impl TableOscillator {
    pub fn set_table(&mut self, table: i32) {
        self.stale |= self.table != table;
        self.table = table;
    }

    /// Where in the table (0–1). `jump`: go there at once.
    pub fn set_position(&mut self, position: f64, jump: bool) {
        self.target = clamp(position, 0.0, 1.0);
        if jump {
            self.position = self.target;
            self.stale = true;
        }
    }

    pub fn set_glide(&mut self, coefficient: f64) {
        self.glide = coefficient;
    }

    #[inline(always)]
    pub fn set_frequency(&mut self, note_hz: f64, bank: &TableBank, sample_rate: f64) {
        self.tuned = true;
        self.sample_rate = sample_rate;
        self.table_hz = note_hz.abs() / f64::from(TableBank::period(self.table));
        self.increment = self.table_hz / sample_rate;
        self.bands = bank.bands(self.table_hz);
        self.stale = true;
    }

    /// Detuned by `cents` this sample, the bands following.
    #[inline]
    pub fn next_detuned(&mut self, cents: f64, bank: &TableBank) -> f64 {
        if cents == 0.0 || !self.tuned {
            return self.next(bank);
        }
        let hz = self.table_hz * dmath::exp2(cents / 1200.0);
        let cycles = bank.cycles(self.table, self.position, bank.bands(hz));
        let value = bank.read(&cycles, self.phase);
        self.advance(hz / self.sample_rate);
        value
    }

    #[inline(always)]
    pub fn next(&mut self, bank: &TableBank) -> f64 {
        if !self.tuned {
            self.advance(self.increment);
            return 0.0;
        }
        if self.stale {
            self.cycles = bank.cycles(self.table, self.position, self.bands);
            self.stale = false;
        }
        let value = bank.read(&self.cycles, self.phase);
        self.advance(self.increment);
        value
    }

    #[inline(always)]
    pub fn skip(&mut self, samples: usize) {
        for _ in 0..samples {
            self.advance(self.increment);
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    #[inline(always)]
    fn advance(&mut self, increment: f64) {
        self.phase += increment;
        if self.phase.abs() >= 1.0 {
            self.phase = wrap(self.phase);
        }
        if self.position != self.target {
            let before = self.position;
            self.position += self.glide * (self.target - self.position);
            self.stale |= self.position != before;
        }
    }
}

/// Its own function so it stays a branch, as an `Oscillator`'s does.
#[cold]
#[inline(never)]
fn wrap(phase: f64) -> f64 {
    phase - phase as i64 as f64
}
