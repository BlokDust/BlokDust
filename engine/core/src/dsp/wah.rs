use super::biquad::{Biquad, Filter};
use super::delay::{QUANTUM, QuantumDelay};
use super::effects::EqualPower;
use super::{tone_db_to_gain, wave_shape};
use crate::dmath;
use crate::num::{clamp, max, min};
use crate::rng::Pcg32;

const WAH_LOWPASSES: usize = 3;

#[derive(Clone, Copy, Debug, Default)]
struct WahSide {
    follower: Biquad,
    held: QuantumDelay,
    lowpasses: [Biquad; WAH_LOWPASSES],
    peak: Biquad,
}

/// Tone.AutoWah as v1 builds it: a follower sweeping a three-stage lowpass and a +30 dB peak. The
/// follower's lowpass runs at the attack frequency while the input is at or under its output one
/// render quantum ago, else at the release frequency. AudioParams sum their input to mono, so both
/// sides share one sweep.
#[derive(Clone, Copy, Debug)]
pub struct AutoWah {
    sides: [WahSide; 2],
    mix: EqualPower,
    attack_hz: f64,
    release_hz: f64,
    base: f64,
    top: f64,
    boost: f64,
    sample_rate: f64,
}

impl Default for AutoWah {
    fn default() -> Self {
        Self {
            sides: Default::default(),
            mix: EqualPower::default(),
            attack_hz: 1.0,
            release_hz: 1.0,
            base: 100.0,
            top: 3200.0,
            boost: 1.0,
            sample_rate: 48000.0,
        }
    }
}

impl AutoWah {
    pub fn configure(
        &mut self,
        octaves: f64,
        base: f64,
        wet: f64,
        attack: f64,
        release: f64,
        sample_rate: f64,
    ) {
        self.sample_rate = sample_rate;
        self.mix = EqualPower::new(wet);
        self.boost = 1.0 / tone_db_to_gain(-10.0);
        // Tone compares a frequency with blockTime, in seconds; kept as v1 ran it.
        let block_time = QUANTUM as f64 / sample_rate;
        self.attack_hz = max(1.0 / max(attack, 1e-6), block_time);
        self.release_hz = max(1.0 / max(release, 1e-6), block_time);
        self.base = base;
        self.top = min(base * dmath::exp2(octaves), sample_rate / 2.0);
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let (attack_hz, release_hz) = (self.attack_hz, self.release_hz);
        let speed = |k: i32| {
            if (f64::from(k) * 2.0 / 1023.0) - 1.0 <= 0.0 { attack_hz } else { release_hz }
        };
        let square_root = |k: i32| (f64::from(k) * 2.0 / 8191.0 - 1.0).abs().sqrt();
        let rate = self.sample_rate;
        for (l, r) in left.iter_mut().zip(right) {
            let level = |x: f32| clamp(f64::from(x) * self.boost, -1.0, 1.0).abs();
            let levels = [level(*l), level(*r)];
            let follow = |side: usize| {
                let held = f64::from(self.sides[side].held.peek());
                wave_shape((levels[side] - held) * 10000.0, 1024, speed)
            };
            let mut follower = Biquad::default();
            follower.set(Filter::Lowpass, (follow(0) + follow(1)) * 0.5, -100.0, 0.0, rate);
            let mut target = |side: usize| {
                let state = &mut self.sides[side];
                state.follower.copy_response(&follower);
                let envelope = state.follower.process(levels[side] as f32);
                state.held.process(envelope);
                let root = wave_shape(f64::from(envelope), 8192, square_root);
                self.base + (self.top - self.base) * root
            };
            let sweep = (target(0) + target(1)) * 0.5;
            let (mut lowpass, mut peak) = (Biquad::default(), Biquad::default());
            lowpass.set(Filter::Lowpass, sweep, 2.0, 0.0, rate);
            peak.set(Filter::Peaking, sweep, 1.0, 30.0, rate);
            for (state, sample) in self.sides.iter_mut().zip([l, r]) {
                let filtered = state.lowpasses.iter_mut().fold(*sample, |x, stage| {
                    stage.copy_response(&lowpass);
                    stage.process(x)
                });
                state.peak.copy_response(&peak);
                let wet = state.peak.process(filtered);
                *sample = self.mix.mix(*sample, f64::from(wet));
            }
        }
    }
}

/// v1's Chomp: a peaking filter whose frequency a timer chain redraws every `rate` ms. Chrome clamps
/// nested timers to 4 ms, and a main-thread change lands on a render quantum. It starts where v1's
/// constructor puts it.
#[derive(Clone, Copy, Debug)]
pub struct Chomp {
    left: Biquad,
    right: Biquad,
    rng: Pcg32,
    hz: f64,
    q: f64,
    gain_db: f64,
    sample_rate: f64,
    time: i64,
    next: i64,
    interval: i64,
}

impl Default for Chomp {
    fn default() -> Self {
        Self {
            left: Biquad::default(),
            right: Biquad::default(),
            rng: Pcg32::default(),
            hz: 88.0,
            q: 0.6,
            gain_db: 15.0,
            sample_rate: 48000.0,
            time: 0,
            next: 0,
            interval: 624,
        }
    }
}

impl Chomp {
    pub fn configure(
        &mut self,
        rate_ms: f64,
        q: f64,
        gain_db: f64,
        sample_rate: f64,
        first: bool,
        seed: u64,
    ) {
        self.sample_rate = sample_rate;
        self.q = q;
        self.gain_db = gain_db;
        self.interval = (max(rate_ms, 4.0) * sample_rate / 1000.0) as i64;
        if first {
            self.rng = Pcg32::new(seed, 0xC40B);
            self.hz = (101.0 - rate_ms).round();
            self.time = 0;
            self.next = (max(rate_ms, 1.0) * sample_rate / 1000.0) as i64;
        }
        self.tune();
    }

    fn tune(&mut self) {
        self.left.set(Filter::Peaking, self.hz, self.q, self.gain_db, self.sample_rate);
        self.right.copy_response(&self.left);
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.time % QUANTUM as i64 == 0 && self.time >= self.next {
                self.hz = 100.0 + (f64::from(self.rng.next_f32()) * 10000.0).round();
                self.tune();
                self.next = self.time + self.interval;
            }
            *l = self.left.process(*l);
            *r = self.right.process(*r);
            self.time += 1;
        }
    }
}
