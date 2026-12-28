//! Effects swept by LFOs, which read the oscillators' tables.
use super::biquad::{Biquad, Filter};
use super::delay::{DelayLine, QuantumDelay, lines};
use super::effects::EqualPower;
use super::lfo::Lfo;
use super::wavetable::{Waveform, WavetableBank};
use crate::dmath;
use crate::num::{clamp, max};

const PHASER_STAGES: usize = 10;

/// Sets a left and a right LFO half a cycle apart; once running, only their rate and range change.
fn sweep(lfos: &mut [Lfo; 2], rate: f64, low: f64, high: f64, sample_rate: f64, first: bool) {
    for (lfo, phase) in lfos.iter_mut().zip([0.0, 180.0]) {
        if first {
            lfo.set(rate, Waveform::Sine, phase, low, high, sample_rate);
        } else {
            lfo.set_rate(rate);
            lfo.set_range(low, high);
        }
    }
}

/// Tone.Phaser: ten allpasses per side, their frequency swept from a base up `octaves`.
#[derive(Clone, Copy, Debug)]
pub struct Phaser {
    stages: [[Biquad; PHASER_STAGES]; 2],
    lfos: [Lfo; 2],
    mix: EqualPower,
    sample_rate: f64,
}

impl Default for Phaser {
    fn default() -> Self {
        Self {
            stages: Default::default(),
            lfos: Default::default(),
            mix: EqualPower::default(),
            sample_rate: 48000.0,
        }
    }
}

impl Phaser {
    pub fn configure(
        &mut self,
        rate: f64,
        octaves: f64,
        base: f64,
        wet: f64,
        sample_rate: f64,
        first: bool,
    ) {
        self.sample_rate = sample_rate;
        self.mix = EqualPower::new(wet);
        let top = base * dmath::exp2(octaves);
        sweep(&mut self.lfos, rate, base, top, sample_rate, first);
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], bank: &WavetableBank) {
        const Q: f64 = 1.0;
        for (l, r) in left.iter_mut().zip(right) {
            for (side, sample) in [l, r].into_iter().enumerate() {
                let hz = self.lfos[side].next(bank);
                let mut response = Biquad::default();
                response.set(Filter::Allpass, hz, Q, 0.0, self.sample_rate);
                let wet = self.stages[side].iter_mut().fold(*sample, |x, stage| {
                    stage.copy_response(&response);
                    stage.process(x)
                });
                *sample = self.mix.mix(*sample, f64::from(wet));
            }
        }
    }
}

/// Tone.Chorus with cross feedback. The cycle has no DelayNode on its direct path: Chromium breaks
/// it at the left return, which the right side reads one render quantum late.
#[derive(Clone, Copy, Debug)]
pub struct Chorus {
    left: DelayLine,
    right: DelayLine,
    left_to_right: QuantumDelay,
    lfos: [Lfo; 2],
    mix: EqualPower,
    feedback: f64,
    sample_rate: f64,
    stale_left: f32,
}

impl Default for Chorus {
    fn default() -> Self {
        Self {
            left: DelayLine::default(),
            right: DelayLine::default(),
            left_to_right: QuantumDelay::default(),
            lfos: Default::default(),
            mix: EqualPower::default(),
            feedback: 0.4,
            sample_rate: 48000.0,
            stale_left: 0.0,
        }
    }
}

impl Chorus {
    pub fn configure(
        &mut self,
        rate: f64,
        delay_ms: f64,
        depth: f64,
        feedback: f64,
        sample_rate: f64,
        first: bool,
    ) {
        self.sample_rate = sample_rate;
        self.feedback = feedback;
        self.mix = EqualPower::new(1.0);
        let delay = delay_ms / 1000.0;
        let deviation = delay * depth;
        let (low, high) = (max(delay - deviation, 0.0), delay + deviation);
        sweep(&mut self.lfos, rate, low, high, sample_rate, first);
    }

    pub fn attach(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// `memory`: two delay lines; empty bypasses the effect.
    pub fn process(
        &mut self,
        memory: &mut [f32],
        left: &mut [f32],
        right: &mut [f32],
        bank: &WavetableBank,
    ) {
        if memory.is_empty() {
            return;
        }
        let [left_memory, right_memory] = lines(memory);
        for (l, r) in left.iter_mut().zip(right) {
            let left_delay = self.lfos[0].next(bank) * self.sample_rate;
            let right_delay = self.lfos[1].next(bank) * self.sample_rate;
            let send_right = *r + (self.feedback * f64::from(self.stale_left)) as f32;
            let return_right = send_right + self.right.read(right_memory, max(1.0, right_delay));
            self.right.write(right_memory, send_right);
            let send_left = *l + (self.feedback * f64::from(return_right)) as f32;
            let return_left = send_left + self.left.read(left_memory, max(1.0, left_delay));
            self.left.write(left_memory, send_left);
            self.stale_left = self.left_to_right.process(return_left);
            *l = self.mix.mix(*l, f64::from(return_left));
            *r = self.mix.mix(*r, f64::from(return_right));
        }
    }
}

/// v1's Chopper, a Tone.Tremolo. v1 never applies a changed mix, so the wet level stays the one set
/// at creation.
#[derive(Clone, Copy, Debug)]
pub struct Chopper {
    lfos: [Lfo; 2],
    mix: EqualPower,
    depth: f64,
}

impl Default for Chopper {
    fn default() -> Self {
        Self { lfos: Default::default(), mix: EqualPower::default(), depth: 1.0 }
    }
}

impl Chopper {
    pub fn configure(
        &mut self,
        rate: f64,
        depth: f64,
        spread: f64,
        waveform: i32,
        wet: f64,
        sample_rate: f64,
        first: bool,
    ) {
        self.depth = depth;
        if first {
            self.mix = EqualPower::new(wet);
        }
        let waveform = Waveform::from_index(waveform);
        let phases = [90.0 - spread / 2.0, 90.0 + spread / 2.0];
        for (lfo, phase) in self.lfos.iter_mut().zip(phases) {
            lfo.set(rate, waveform, phase, -1.0, 1.0, sample_rate);
        }
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], bank: &WavetableBank) {
        for (l, r) in left.iter_mut().zip(right) {
            for (lfo, sample) in self.lfos.iter_mut().zip([l, r]) {
                let gain = 1.0 - (self.depth * lfo.next(bank) + 1.0) * 0.5;
                let x = f64::from(*sample);
                *sample = (self.mix.dry * x + self.mix.wet * x * gain) as f32;
            }
        }
    }
}

const PITCH_WINDOW_SECONDS: f64 = 0.1;

/// Tone.PitchShift: two delay lines swept by saw LFOs half a cycle apart, crossfaded by a triangle.
/// v1 never sets the window size, so it is Tone's default.
#[derive(Clone, Copy, Debug)]
pub struct PitchShift {
    lines: [DelayLine; 4],
    sweep_a: Lfo,
    sweep_b: Lfo,
    fade: Lfo,
    mix: EqualPower,
    sample_rate: f64,
}

impl Default for PitchShift {
    fn default() -> Self {
        Self {
            lines: Default::default(),
            sweep_a: Lfo::default(),
            sweep_b: Lfo::default(),
            fade: Lfo::default(),
            mix: EqualPower::default(),
            sample_rate: 48000.0,
        }
    }
}

impl PitchShift {
    pub fn configure(&mut self, semitones: f64, wet: f64, sample_rate: f64, first: bool) {
        self.sample_rate = sample_rate;
        self.mix = EqualPower::new(wet);
        let down = semitones < 0.0;
        let factor = if down {
            dmath::exp2((semitones - 1.0) / 12.0) + 1.0
        } else {
            dmath::exp2(semitones / 12.0) - 1.0
        };
        let hz = factor * (1.2 / PITCH_WINDOW_SECONDS);
        let (low, high) =
            if down { (0.0, PITCH_WINDOW_SECONDS) } else { (PITCH_WINDOW_SECONDS, 0.0) };
        if first {
            self.sweep_a.set(hz, Waveform::Saw, 0.0, low, high, sample_rate);
            self.sweep_b.set(hz, Waveform::Saw, 180.0, low, high, sample_rate);
            self.fade.set(hz, Waveform::Triangle, 90.0, 0.0, 1.0, sample_rate);
        } else {
            for lfo in [&mut self.sweep_a, &mut self.sweep_b] {
                lfo.set_rate(hz);
                lfo.set_range(low, high);
            }
            self.fade.set_rate(hz);
        }
    }

    pub fn attach(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::reset);
    }

    /// `memory`: four delay lines; empty bypasses the effect.
    pub fn process(
        &mut self,
        memory: &mut [f32],
        left: &mut [f32],
        right: &mut [f32],
        bank: &WavetableBank,
    ) {
        if memory.is_empty() {
            return;
        }
        let [left_a, right_a, left_b, right_b] = lines(memory);
        let gain = |x: f64| {
            if x.abs() < 0.001 { 0.0 } else { dmath::sin(clamp(x, 0.0, 1.0) * dmath::PI / 2.0) }
        };
        for (l, r) in left.iter_mut().zip(right) {
            let delay_a = self.sweep_a.next(bank) * self.sample_rate + 1.0;
            let delay_b = self.sweep_b.next(bank) * self.sample_rate + 1.0;
            let fade = self.fade.next(bank);
            let (gain_a, gain_b) = (gain(1.0 - fade), gain(fade));
            let [line_la, line_ra, line_lb, line_rb] = &mut self.lines;
            line_la.write(left_a, *l);
            line_lb.write(left_b, *l);
            line_ra.write(right_a, *r);
            line_rb.write(right_b, *r);
            let wet_left = gain_a * f64::from(line_la.read(left_a, delay_a))
                + gain_b * f64::from(line_lb.read(left_b, delay_b));
            let wet_right = gain_a * f64::from(line_ra.read(right_a, delay_a))
                + gain_b * f64::from(line_rb.read(right_b, delay_b));
            *l = self.mix.mix(*l, wet_left);
            *r = self.mix.mix(*r, wet_right);
        }
    }
}
