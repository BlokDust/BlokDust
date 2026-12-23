use crate::dmath;
use crate::num::{clamp, flush, max, min};

const MAX_PRE_DELAY: usize = 1024;

fn db_to_linear(db: f64) -> f64 {
    dmath::exp10(0.05 * db)
}

fn linear_to_db(x: f64) -> f64 {
    if x > 0.0 { 20.0 * dmath::log10(x) } else { -1000.0 }
}

/// v1's master bus compressor, a Web Audio DynamicsCompressorNode: a port of Chromium's
/// blink::DynamicsCompressor (BSD licence, © 2011 Google Inc.; see NOTICE.md) with stereo-linked
/// detection. It differs in using doubles, and in keeping the phase of its 32-frame division across
/// calls, so output does not depend on buffer segmentation.
#[derive(Clone, Debug)]
pub struct Compressor {
    sample_rate: f64,
    linear_threshold: f64,
    slope: f64,
    knee: f64,
    db_knee_threshold: f64,
    knee_threshold: f64,
    db_y_knee_threshold: f64,
    post_gain: f64,
    attack_frames: f64,
    sat_release_frames: f64,
    release: [f64; 5],
    detector_average: f64,
    compressor_gain: f64,
    max_attack_diff_db: f64,
    envelope_rate: f64,
    scaled_desired_gain: f64,
    pre_delay: usize,
    read: usize,
    write: usize,
    division: u32,
    makeup_gain: bool,
    delay: Box<[[f32; 2]; MAX_PRE_DELAY]>,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            linear_threshold: 0.0,
            slope: 0.0,
            knee: 0.0,
            db_knee_threshold: 0.0,
            knee_threshold: 0.0,
            db_y_knee_threshold: 0.0,
            post_gain: 1.0,
            attack_frames: 1.0,
            sat_release_frames: 1.0,
            release: [0.0; 5],
            detector_average: 0.0,
            compressor_gain: 1.0,
            max_attack_diff_db: -1.0,
            envelope_rate: 1.0,
            scaled_desired_gain: 0.0,
            pre_delay: 0,
            read: 0,
            write: 0,
            division: 0,
            makeup_gain: true,
            delay: Box::new([[0.0; 2]; MAX_PRE_DELAY]),
        }
    }
}

impl Compressor {
    /// The master bus: v1's settings.
    pub fn configure(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.pre_delay = ((0.006 * sample_rate) as i32).min(MAX_PRE_DELAY as i32 - 1) as usize;
        self.set_params(-8.0, 10.0, 8.0, 0.0, 0.05);
        self.reset();
    }

    /// Keeps the gain envelope running, so a block can change these while it sounds. Decibels and
    /// seconds.
    pub fn set_params(&mut self, threshold: f64, knee: f64, ratio: f64, attack: f64, release: f64) {
        let sample_rate = self.sample_rate;
        self.linear_threshold = db_to_linear(threshold);
        self.slope = 1.0 / ratio;
        self.knee = self.knee_at_slope(threshold, knee, 1.0 / ratio);
        self.db_knee_threshold = threshold + knee;
        self.knee_threshold = db_to_linear(self.db_knee_threshold);
        self.db_y_knee_threshold = linear_to_db(self.knee_curve(self.knee_threshold, self.knee));
        self.set_makeup_gain(self.makeup_gain);
        self.attack_frames = max(0.001, attack) * sample_rate;
        let frames = sample_rate * release;
        const ZONES: [f64; 4] = [0.09, 0.16, 0.42, 0.98];
        let [z1, z2, z3, z4] = ZONES;
        self.release = [
            frames
                * (0.9999999999999998 * z1 + 1.8432219684323923e-16 * z2
                    - 1.9373394351676423e-16 * z3
                    + 8.824516011816245e-18 * z4),
            frames
                * (-1.5788320352845888 * z1 + 2.3305837032074286 * z2 - 0.9141194204840429 * z3
                    + 0.1623677525612032 * z4),
            frames
                * (0.5334142869106424 * z1 - 1.272736789213631 * z2 + 0.9258856042207512 * z3
                    - 0.18656310191776226 * z4),
            frames
                * (0.08783463138207234 * z1 - 0.1694162967925622 * z2 + 0.08588057951595272 * z3
                    - 0.00429891410546283 * z4),
            frames
                * (-0.042416883008123074 * z1 + 0.1115693827987602 * z2 - 0.09764676325265872 * z3
                    + 0.028494263462021576 * z4),
        ];
        self.sat_release_frames = 0.0025 * sample_rate;
    }

    pub fn set_makeup_gain(&mut self, on: bool) {
        self.makeup_gain = on;
        self.post_gain =
            if on { dmath::pow(1.0 / self.saturate(1.0, self.knee), 0.6) } else { 1.0 };
    }

    /// How far the gain is turned down right now, in dB (≤ 0).
    pub fn reduction_db(&self) -> f64 {
        linear_to_db(dmath::sin(dmath::PI / 2.0 * self.compressor_gain))
    }

    pub fn reset(&mut self) {
        self.detector_average = 0.0;
        self.compressor_gain = 1.0;
        self.max_attack_diff_db = -1.0;
        self.division = 0;
        self.delay.fill([0.0; 2]);
        self.read = 0;
        self.write = self.pre_delay;
    }

    #[inline]
    pub fn process(&mut self, left: &mut f32, right: &mut f32) {
        if self.division == 0 {
            self.update_envelope_rate();
        }
        self.division = (self.division + 1) & 31;
        self.delay[self.write & (MAX_PRE_DELAY - 1)] = [*left, *right];
        let input = max(f64::from(*left).abs(), f64::from(*right).abs());
        let attenuation =
            if input <= 0.0001 { 1.0 } else { self.saturate(input, self.knee) / input };
        let rate = if attenuation > self.detector_average {
            let db_attenuation = max(2.0, -linear_to_db(attenuation));
            db_to_linear(db_attenuation / self.sat_release_frames) - 1.0
        } else {
            1.0
        };
        self.detector_average += (attenuation - self.detector_average) * rate;
        self.detector_average = min(1.0, self.detector_average);
        if self.envelope_rate < 1.0 {
            self.compressor_gain +=
                (self.scaled_desired_gain - self.compressor_gain) * self.envelope_rate;
        } else {
            self.compressor_gain = min(1.0, self.compressor_gain * self.envelope_rate);
        }
        self.detector_average = flush(self.detector_average);
        self.compressor_gain = flush(self.compressor_gain);
        let total = self.post_gain * dmath::sin(dmath::PI / 2.0 * self.compressor_gain);
        let [delayed_left, delayed_right] = self.delay[self.read & (MAX_PRE_DELAY - 1)];
        *left = (f64::from(delayed_left) * total) as f32;
        *right = (f64::from(delayed_right) * total) as f32;
        self.read = (self.read + 1) & (MAX_PRE_DELAY - 1);
        self.write = (self.write + 1) & (MAX_PRE_DELAY - 1);
    }

    fn knee_curve(&self, x: f64, k: f64) -> f64 {
        if x < self.linear_threshold {
            x
        } else {
            self.linear_threshold + (1.0 - dmath::exp(-k * (x - self.linear_threshold))) / k
        }
    }

    fn saturate(&self, x: f64, k: f64) -> f64 {
        if x < self.knee_threshold {
            return self.knee_curve(x, k);
        }
        db_to_linear(
            self.db_y_knee_threshold + self.slope * (linear_to_db(x) - self.db_knee_threshold),
        )
    }

    fn knee_at_slope(&self, db_threshold: f64, db_knee: f64, desired_slope: f64) -> f64 {
        let db_x = db_threshold + db_knee;
        let x = db_to_linear(db_x);
        let below = x < self.linear_threshold;
        let x2 = x * 1.001;
        let db_x2 = linear_to_db(x2);
        let (mut min_k, mut max_k, mut k) = (0.1, 10000.0, 5.0f64);
        for _ in 0..15 {
            let slope = if below {
                1.0
            } else {
                (linear_to_db(self.knee_curve(x2, k)) - linear_to_db(self.knee_curve(x, k)))
                    / (db_x2 - db_x)
            };
            if slope < desired_slope {
                max_k = k;
            } else {
                min_k = k;
            }
            k = f64::sqrt(min_k * max_k);
        }
        k
    }

    /// Chromium recomputes this at the start of every 32-frame division.
    fn update_envelope_rate(&mut self) {
        self.scaled_desired_gain = dmath::asin(self.detector_average) / (dmath::PI / 2.0);
        let releasing = self.scaled_desired_gain > self.compressor_gain;
        let diff_db = if self.scaled_desired_gain != 0.0 {
            linear_to_db(self.compressor_gain / self.scaled_desired_gain)
        } else if releasing {
            -1.0
        } else {
            1.0
        };
        if releasing {
            self.max_attack_diff_db = -1.0;
            let x = 0.25 * (clamp(diff_db, -12.0, 0.0) + 12.0);
            let x2 = x * x;
            let (x3, x4) = (x2 * x, x2 * x2);
            let [a, b, c, d, e] = self.release;
            let release_frames = a + b * x + c * x2 + d * x3 + e * x4;
            self.envelope_rate = db_to_linear(5.0 / release_frames);
        } else {
            if self.max_attack_diff_db == -1.0 || self.max_attack_diff_db < diff_db {
                self.max_attack_diff_db = diff_db;
            }
            let effective = max(0.5, self.max_attack_diff_db);
            self.envelope_rate = 1.0 - dmath::pow(0.25 / effective, 1.0 / self.attack_frames);
        }
    }
}

/// Two compressors in series that keep the output comfortable: one for loudness, one for peaks.
#[derive(Clone, Debug, Default)]
pub struct SafetyLimit {
    slow: Compressor,
    peak: Compressor,
}

impl SafetyLimit {
    pub fn configure(&mut self, sample_rate: f64) {
        self.slow.configure(sample_rate);
        self.slow.set_makeup_gain(false);
        self.slow.set_params(-10.0, 6.0, 4.0, 0.25, 1.0);
        self.peak.configure(sample_rate);
        self.peak.set_makeup_gain(false);
        self.peak.set_params(-3.0, 0.0, 20.0, 0.001, 0.1);
    }

    pub fn reset(&mut self) {
        self.slow.reset();
        self.peak.reset();
    }

    pub fn process(&mut self, left: &mut f32, right: &mut f32) {
        self.slow.process(left, right);
        self.peak.process(left, right);
    }
}
