use super::biquad::{Biquad, Filter};
use super::delay::{DelayLine, QuantumDelay, lines};
use super::{tone_db_to_gain, wave_shape};
use crate::dmath;
use crate::num::{clamp, max};

/// Tone.EqualPowerGain: CrossFade gains for a wet level.
#[derive(Clone, Copy, Debug)]
pub struct EqualPower {
    pub dry: f64,
    pub wet: f64,
}

impl Default for EqualPower {
    fn default() -> Self {
        Self { dry: 0.0, wet: 1.0 }
    }
}

impl EqualPower {
    pub fn new(wet: f64) -> Self {
        let wet = clamp(wet, 0.0, 1.0);
        let gain = |x: f64| if x.abs() < 0.001 { 0.0 } else { dmath::sin(x * dmath::PI / 2.0) };
        Self { dry: gain(1.0 - wet), wet: gain(wet) }
    }

    #[inline(always)]
    pub(super) fn mix(&self, dry: f32, wet: f64) -> f32 {
        (self.dry * f64::from(dry) + self.wet * wet) as f32
    }
}

/// Tone.Volume.
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    gain: f64,
}

impl Default for Volume {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

impl Volume {
    pub fn set(&mut self, db: f64) {
        self.gain = tone_db_to_gain(db);
    }

    pub fn process(&self, left: &mut [f32], right: &mut [f32]) {
        for side in [left, right] {
            for sample in side {
                *sample = (f64::from(*sample) * self.gain) as f32;
            }
        }
    }
}

/// Tone.Distortion: a 4096-point WaveShaper of (3+k)·x·20°/(π + k|x|), k = 100·amount.
#[derive(Clone, Copy, Debug)]
pub struct Distortion {
    k: f64,
    mix: EqualPower,
}

impl Default for Distortion {
    fn default() -> Self {
        Self { k: 65.0, mix: EqualPower::default() }
    }
}

impl Distortion {
    pub fn set(&mut self, amount: f64, wet: f64) {
        self.k = amount * 100.0;
        self.mix = EqualPower::new(wet);
    }

    #[inline(always)]
    fn shape(&self, x: f64) -> f64 {
        let k = self.k;
        wave_shape(x, 4096, |i| {
            let v = (f64::from(i) / 4096.0) * 2.0 - 1.0;
            if v.abs() < 0.001 {
                0.0
            } else {
                (3.0 + k) * v * 20.0 * (dmath::PI / 180.0) / (dmath::PI + k * v.abs())
            }
        })
    }

    pub fn process(&self, left: &mut [f32], right: &mut [f32]) {
        for side in [left, right] {
            for sample in side {
                *sample = self.mix.mix(*sample, self.shape(f64::from(*sample)));
            }
        }
    }
}

/// Tone.BitCrusher: x − Modulo(x), through Tone.Modulo's 65536-point floor WaveShaper.
#[derive(Clone, Copy, Debug)]
pub struct BitCrusher {
    step: f64,
    mix: EqualPower,
}

impl Default for BitCrusher {
    fn default() -> Self {
        Self { step: 1.0 / 64.0, mix: EqualPower::default() }
    }
}

impl BitCrusher {
    pub fn set(&mut self, bits: f64, wet: f64) {
        self.step = 1.0 / dmath::exp2(bits - 1.0);
        self.mix = EqualPower::new(wet);
    }

    #[inline(always)]
    fn crush(&self, x: f64) -> f64 {
        let step = self.step;
        let stairs = wave_shape(x, 65536, |i| {
            (((f64::from(i) / 65536.0) * 2.0 - 1.0 + 0.0001) / step).floor()
        });
        step * stairs
    }

    pub fn process(&self, left: &mut [f32], right: &mut [f32]) {
        for side in [left, right] {
            for sample in side {
                *sample = self.mix.mix(*sample, self.crush(f64::from(*sample)));
            }
        }
    }
}

const COMB_TUNINGS: [f64; 8] = [
    1557.0 / 44100.0,
    1617.0 / 44100.0,
    1491.0 / 44100.0,
    1422.0 / 44100.0,
    1277.0 / 44100.0,
    1356.0 / 44100.0,
    1188.0 / 44100.0,
    1116.0 / 44100.0,
];
const ALLPASS_HZ: [f64; 4] = [225.0, 556.0, 441.0, 341.0];

/// Tone.Freeverb: four lowpass feedback combs per side in parallel, then four allpasses in series.
/// A comb's feedback re-enters its lowpass one render quantum late, as Chromium pulls it.
#[derive(Clone, Copy, Debug)]
pub struct Freeverb {
    combs: [DelayLine; 8],
    lowpasses: [Biquad; 8],
    feedback: [QuantumDelay; 8],
    allpasses: [[Biquad; 4]; 2],
    mix: EqualPower,
    room: f64,
    sample_rate: f64,
}

impl Default for Freeverb {
    fn default() -> Self {
        Self {
            combs: Default::default(),
            lowpasses: Default::default(),
            feedback: Default::default(),
            allpasses: Default::default(),
            mix: EqualPower::default(),
            room: 0.5,
            sample_rate: 48000.0,
        }
    }
}

impl Freeverb {
    pub fn configure(&mut self, wet: f64, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.mix = EqualPower::new(wet);
        for side in &mut self.allpasses {
            for (allpass, hz) in side.iter_mut().zip(ALLPASS_HZ) {
                allpass.set(Filter::Allpass, hz, 1.0, 0.0, sample_rate);
            }
        }
    }

    pub fn set_room_size(&mut self, room: f64) {
        self.room = room;
    }

    /// Tone.ScaleExp(100, 8000, 0.5).
    pub fn set_dampening(&mut self, dampening: f64) {
        let cutoff = 100.0 + 7900.0 * dmath::pow(max(0.0, dampening), 0.5);
        let mut response = Biquad::default();
        response.set(Filter::Lowpass, cutoff, 0.0, 0.0, self.sample_rate);
        for lowpass in &mut self.lowpasses {
            lowpass.copy_response(&response);
        }
    }

    pub fn attach(&mut self) {
        self.combs.iter_mut().for_each(DelayLine::reset);
    }

    /// `memory`: eight delay lines; empty bypasses the effect.
    pub fn process(&mut self, memory: &mut [f32], left: &mut [f32], right: &mut [f32]) {
        if memory.is_empty() {
            return;
        }
        let memory = lines::<8>(memory);
        let delays = COMB_TUNINGS.map(|seconds| seconds * self.sample_rate);
        for (l, r) in left.iter_mut().zip(right) {
            let mut sums = [0.0f32; 2];
            for c in 0..8 {
                let side = c / 4;
                let delayed = self.combs[c].read(memory[c], delays[c]);
                let y = self.lowpasses[c].process(delayed);
                let input = if side == 0 { *l } else { *r };
                let fed_back = self.room * f64::from(self.feedback[c].process(y));
                self.combs[c].write(memory[c], input + fed_back as f32);
                sums[side] += y;
            }
            for (sum, allpasses) in sums.iter_mut().zip(&mut self.allpasses) {
                *sum = allpasses.iter_mut().fold(*sum, |x, allpass| allpass.process(x));
            }
            *l = self.mix.mix(*l, f64::from(sums[0]));
            *r = self.mix.mix(*r, f64::from(sums[1]));
        }
    }
}

/// Tone.PingPongDelay, with v1's delay time changes as a glide. Chromium pulls the left return
/// first, so the left-to-right feedback carries one extra render quantum.
#[derive(Clone, Copy, Debug)]
pub struct PingPong {
    left: DelayLine,
    right: DelayLine,
    pre: DelayLine,
    left_to_right: QuantumDelay,
    mix: EqualPower,
    feedback: f64,
    delay: f64,
    target: f64,
    glide: f64,
    sample_rate: f64,
}

impl Default for PingPong {
    fn default() -> Self {
        Self {
            left: DelayLine::default(),
            right: DelayLine::default(),
            pre: DelayLine::default(),
            left_to_right: QuantumDelay::default(),
            mix: EqualPower::default(),
            feedback: 0.4,
            delay: 0.25,
            target: 0.25,
            glide: 0.0,
            sample_rate: 48000.0,
        }
    }
}

impl PingPong {
    /// `first`: jump to the delay time instead of gliding.
    pub fn configure(&mut self, seconds: f64, feedback: f64, wet: f64, rate: f64, first: bool) {
        self.sample_rate = rate;
        self.feedback = feedback;
        self.mix = EqualPower::new(wet);
        self.target = seconds;
        if first {
            self.delay = seconds;
        }
        self.glide = 1.0 - dmath::exp(-1.0 / (0.05 * rate));
    }

    pub fn attach(&mut self) {
        self.left.reset();
        self.right.reset();
        self.pre.reset();
    }

    /// `memory`: three delay lines; empty bypasses the effect.
    pub fn process(&mut self, memory: &mut [f32], left: &mut [f32], right: &mut [f32]) {
        if memory.is_empty() {
            return;
        }
        let [left_memory, right_memory, pre_memory] = lines(memory);
        for (l, r) in left.iter_mut().zip(right) {
            self.delay += (self.target - self.delay) * self.glide;
            let delay = self.delay * self.sample_rate;
            let out_left = self.left.read(left_memory, delay);
            let out_right = self.right.read(right_memory, delay);
            let pre = self.pre.read(pre_memory, delay);
            let fed_right = self.left_to_right.process(out_left);
            self.left.write(left_memory, *l + (self.feedback * f64::from(out_right)) as f32);
            self.pre.write(pre_memory, *r);
            self.right.write(right_memory, pre + (self.feedback * f64::from(fed_right)) as f32);
            *l = self.mix.mix(*l, f64::from(out_left));
            *r = self.mix.mix(*r, f64::from(out_right));
        }
    }
}
