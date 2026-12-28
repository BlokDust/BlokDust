//! v1's Granular: `density` grain players take turns, one starting every grainlength × 3 / density
//! seconds while the block plays, through the envelope of the note played last. MPE slide places the
//! grains (PLUGIN-0004).
use super::sources::Bus;
use crate::block::{Block, GRAINS, Grain, Voice};
use crate::config::SOURCE_GAIN;
use crate::generated::param::source_granular::{DENSITY, GRAINLENGTH, REGION, SPREAD};
use crate::num::{choice, clamp, lround, max, min};

/// A grain's fades and spacing, in samples.
struct Shape {
    seconds: f64,
    length: i32,
    attack: i32,
    release_at: i32,
    interval: i32,
    density: i32,
}

impl Shape {
    fn new(params: &[f64], rate: f64) -> Self {
        let seconds = clamp(params[GRAINLENGTH], 0.01, 2.0);
        let density = choice(params[DENSITY], 1, GRAINS as i32);
        // v1 sets a timer in whole milliseconds.
        let milliseconds = (seconds * 2.0 / f64::from(density) * 1500.0).round();
        Self {
            seconds,
            length: lround(seconds * rate).max(4),
            attack: lround(seconds * 0.4 * rate).max(1),
            release_at: lround(seconds * 0.6 * rate),
            interval: lround(milliseconds / 1000.0 * rate).max(1),
            density,
        }
    }

    fn level(&self, age: i32) -> f64 {
        if age < self.attack {
            f64::from(age) / f64::from(self.attack)
        } else if age < self.release_at {
            1.0
        } else {
            let release = (self.length - self.release_at).max(1);
            max(0.0, 1.0 - f64::from(age - self.release_at) / f64::from(release))
        }
    }
}

/// The voice struck last of those sounding.
fn lead_voice(voices: &[Voice]) -> Option<usize> {
    let mut lead: Option<usize> = None;
    for (index, voice) in voices.iter().enumerate() {
        let newer = lead.is_none_or(|lead| voice.active_at > voices[lead].active_at);
        if voice.envelope.active() && newer {
            lead = Some(index);
        }
    }
    lead
}

impl Block {
    pub(super) fn play_grains(&mut self, bus: &mut Bus, rate: f64, gain_glide: f64) {
        let lead = lead_voice(&self.voices);
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if lead != Some(index) {
                voice.run_envelope(bus.left.len());
            }
        }
        let Some(lead) = lead else {
            for grain in &mut self.grains {
                grain.on = false;
            }
            return;
        };
        let shape = Shape::new(&self.params, rate);
        let sample = self.sample;
        let (left, right) = (sample.left.samples(), sample.right.samples());
        let seconds = if sample.frames > 0 { sample.seconds() } else { 0.0 };
        let last = f64::from(sample.frames) - 1.0;
        for (out_left, out_right) in bus.left.iter_mut().zip(bus.right.iter_mut()) {
            if self.voices[lead].active && !left.is_empty() && seconds > shape.seconds {
                self.grain_timer -= 1;
                if self.grain_timer <= 0 {
                    self.grain_timer = shape.interval;
                    self.start_grain(lead, &shape, seconds);
                }
            }
            // Sounding grains keep their rate, but the voice's own glide still has to arrive.
            for voice in &mut self.voices {
                voice.glide();
            }
            let (mut sum_left, mut sum_right) = (0.0, 0.0);
            for grain in self.grains.iter_mut().filter(|grain| grain.on) {
                let level = shape.level(grain.age);
                let position = min(grain.position, last);
                let at = position as usize;
                let next = (at + 1).min(left.len() - 1);
                let f = position - at as f64;
                let (l, r) = (left[at], right[at]);
                sum_left += (f64::from(l) + f * f64::from(left[next] - l)) * level;
                sum_right += (f64::from(r) + f * f64::from(right[next] - r)) * level;
                grain.position += grain.rate;
                grain.age += 1;
                grain.on = grain.age < grain.length && grain.position < last;
            }
            let voice = &mut self.voices[lead];
            let (level, gain) = (voice.envelope.tick(), voice.expression(gain_glide));
            *out_left += (sum_left * level * SOURCE_GAIN * gain) as f32;
            *out_right += (sum_right * level * SOURCE_GAIN * gain) as f32;
        }
    }

    /// Around Region, or where MPE slide points, within Spread.
    fn start_grain(&mut self, lead: usize, shape: &Shape, seconds: f64) {
        let voice = &self.voices[lead];
        let centre = if voice.slide >= 0.0 { voice.slide * seconds } else { self.params[REGION] };
        let spread = max(0.0, self.params[SPREAD]);
        let scatter = f64::from(self.rng.next_f32()) * spread;
        let at = clamp(centre - spread * 0.5 + scatter, 0.0, seconds - shape.seconds);
        self.grains[self.grain_index] = Grain {
            on: true,
            position: at * self.sample.rate,
            rate: if voice.glide_left > 0 { voice.glide_to } else { voice.pitch },
            age: 0,
            length: shape.length,
        };
        self.grain_index = (self.grain_index + 1) % shape.density as usize;
    }
}
