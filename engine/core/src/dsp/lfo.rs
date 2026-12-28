use super::wavetable::{Waveform, WavetableBank};
use crate::dmath;
use crate::num::max;

/// Tone.LFO: a Tone.Oscillator scaled to a range, starting at phase 0 when created.
#[derive(Clone, Copy, Debug)]
pub struct Lfo {
    hz: f64,
    phase: f64,
    low: f64,
    high: f64,
    sample_rate: f64,
    position: f64,
    waveform: Waveform,
    table: Option<usize>,
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            hz: 1.0,
            phase: 0.0,
            low: 0.0,
            high: 1.0,
            sample_rate: 48000.0,
            position: 0.0,
            waveform: Waveform::Sine,
            table: None,
        }
    }
}

impl Lfo {
    /// Everything but where it is in its cycle.
    pub fn set(
        &mut self,
        hz: f64,
        waveform: Waveform,
        phase_degrees: f64,
        low: f64,
        high: f64,
        sample_rate: f64,
    ) {
        let position = self.position;
        let phase = phase_degrees / 360.0;
        *self = Self { hz, phase, low, high, sample_rate, position, waveform, table: None };
    }

    pub fn set_range(&mut self, low: f64, high: f64) {
        self.low = low;
        self.high = high;
    }

    pub fn set_rate(&mut self, hz: f64) {
        self.hz = hz;
        self.table = None;
    }

    #[inline]
    pub fn next(&mut self, bank: &WavetableBank) -> f64 {
        let mut p = self.position - self.phase;
        p -= p.floor();
        let v = if self.waveform == Waveform::Sine {
            dmath::sin(dmath::TWO_PI * p)
        } else {
            let (waveform, hz) = (self.waveform, max(self.hz, 1e-3));
            let table = *self.table.get_or_insert_with(|| bank.bands(waveform, hz).higher);
            bank.read(table, p * f64::from(bank.size()))
        };
        self.advance();
        self.low + (self.high - self.low) * (v + 1.0) * 0.5
    }

    pub fn skip(&mut self, samples: usize) {
        for _ in 0..samples {
            self.advance();
        }
    }

    #[inline(always)]
    fn advance(&mut self) {
        self.position += self.hz / self.sample_rate;
        self.position -= self.position.floor();
    }
}
