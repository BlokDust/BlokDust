//! Sources: each adds its voices to its chain, at the level Tone.Mono gave v1's.
use super::Shared;
use crate::block::{Block, Voice};
use crate::config::SOURCE_GAIN;
use crate::dsp::{Oscillator, TableBank, TableOscillator, WavetableBank, tone_db_to_gain};
use crate::generated::BlockType;
use crate::generated::param::{source_microphone, source_recorder, source_sample};
use crate::num::{clamp, max, min};

/// The segment of a chain that is being rendered.
pub(super) struct Bus<'a> {
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
}

impl Bus<'_> {
    fn mono(&mut self) -> impl Iterator<Item = (&mut f32, &mut f32)> {
        self.left.iter_mut().zip(self.right.iter_mut())
    }
}

/// An oscillator and the tables it reads.
trait Pitched: Copy {
    type Bank;
    fn next(&mut self, bank: &Self::Bank) -> f64;
    fn next_detuned(&mut self, cents: f64, bank: &Self::Bank) -> f64;
    /// By value, so the oscillator stays in registers while it renders.
    fn tuned(self, hz: f64, bank: &Self::Bank, rate: f64) -> Self;
    fn skip(&mut self, samples: usize);
}

impl Pitched for Oscillator {
    type Bank = WavetableBank;
    #[inline(always)]
    fn next(&mut self, bank: &WavetableBank) -> f64 {
        self.next(bank)
    }
    #[inline(always)]
    fn next_detuned(&mut self, cents: f64, bank: &WavetableBank) -> f64 {
        self.next_detuned(cents, bank)
    }
    fn tuned(mut self, hz: f64, bank: &WavetableBank, _: f64) -> Self {
        self.set_frequency(hz, bank);
        self
    }
    fn skip(&mut self, samples: usize) {
        self.skip(samples);
    }
}

impl Pitched for TableOscillator {
    type Bank = TableBank;
    #[inline(always)]
    fn next(&mut self, bank: &TableBank) -> f64 {
        self.next(bank)
    }
    #[inline(always)]
    fn next_detuned(&mut self, cents: f64, bank: &TableBank) -> f64 {
        self.next_detuned(cents, bank)
    }
    fn tuned(mut self, hz: f64, bank: &TableBank, rate: f64) -> Self {
        self.set_frequency(hz, bank, rate);
        self
    }
    fn skip(&mut self, samples: usize) {
        self.skip(samples);
    }
}

/// What a source's voices need while they render.
pub(super) struct Playing<'a> {
    pub shared: &'a Shared,
    /// Cents, from the chain's Vibratos and Scuzzes.
    pub detune: Option<&'a [f64]>,
    pub rate: f64,
    pub gain_glide: f64,
}

impl Voice {
    pub(super) fn run_envelope(&mut self, samples: usize) {
        for _ in 0..samples {
            if !self.envelope.active() {
                return;
            }
            self.envelope.tick();
        }
    }

    /// Adds the next sample of the voice's tone to the bus.
    #[inline(always)]
    fn sound(&mut self, x: f64, gain_glide: f64, left: &mut f32, right: &mut f32) {
        let mut x = x;
        if self.brightness < 1.0 {
            self.brightness_state += self.brightness * (x - self.brightness_state);
            x = self.brightness_state;
        }
        let gain = self.expression(gain_glide);
        let x = (x * self.envelope.tick() * SOURCE_GAIN * gain) as f32;
        *left += x;
        *right += x;
    }

    /// `free_running`: v1's oscillators never stop, so the phase of a source's first voice does not
    /// depend on when it is played.
    fn play<O: Pitched>(
        &mut self,
        mut oscillator: O,
        bank: &O::Bank,
        playing: &Playing,
        free_running: bool,
        bus: &mut Bus,
    ) -> O {
        let samples = bus.left.len();
        let mut from = 0;
        while from < samples && self.glide() {
            oscillator = oscillator.tuned(self.pitch, bank, playing.rate);
            if self.envelope.active() {
                let detune = playing.detune.map_or(0.0, |cents| cents[from]);
                let x = oscillator.next_detuned(detune, bank);
                self.sound(x, playing.gain_glide, &mut bus.left[from], &mut bus.right[from]);
            } else if self.glide_left <= 0 {
                break;
            }
            from += 1;
        }
        self.play_steady(oscillator, bank, playing, free_running, from, bus)
    }

    /// The rest of the segment, at one pitch: apart from `play` so the oscillator stays in
    /// registers.
    #[inline(always)]
    fn play_steady<O: Pitched>(
        &mut self,
        mut oscillator: O,
        bank: &O::Bank,
        playing: &Playing,
        free_running: bool,
        from: usize,
        bus: &mut Bus,
    ) -> O {
        let gain_glide = playing.gain_glide;
        let mut played = from;
        if let Some(detune) = playing.detune {
            for ((left, right), &cents) in bus.mono().zip(detune).skip(from) {
                if !self.envelope.active() {
                    break;
                }
                self.sound(oscillator.next_detuned(cents, bank), gain_glide, left, right);
                played += 1;
            }
        } else {
            for (left, right) in bus.mono().skip(from) {
                if !self.envelope.active() {
                    break;
                }
                self.sound(oscillator.next(bank), gain_glide, left, right);
                played += 1;
            }
        }
        if free_running {
            oscillator.skip(bus.left.len() - played);
        }
        oscillator
    }

    fn play_noise(&mut self, gain_glide: f64, free_running: bool, bus: &mut Bus) {
        for (left, right) in bus.mono() {
            if !free_running && !self.envelope.active() {
                return;
            }
            let x = self.noise.tick();
            if self.envelope.active() {
                let gain = self.expression(gain_glide);
                let x = (x * self.envelope.tick() * SOURCE_GAIN * gain) as f32;
                *left += x;
                *right += x;
            }
        }
    }
}

/// The voices with something to do, each with whether it is the first, which always runs.
fn rendering(voices: &mut [Voice]) -> impl Iterator<Item = (&mut Voice, bool)> {
    let voices = voices.iter_mut().enumerate().map(|(index, voice)| (voice, index == 0));
    voices.filter(|(voice, first)| *first || voice.envelope.active() || voice.glide_left > 0)
}

/// Tone.Simpler's region, in frames.
struct Region {
    frames: f64,
    end: f64,
    loop_start: f64,
    loop_end: f64,
    loops: bool,
    /// v1 plays a reversed copy of the file.
    reverse: bool,
}

impl Block {
    fn region(&self) -> Region {
        use source_sample::{END_POSITION, LOOP, LOOP_END, LOOP_START, REVERSE};
        let p = &self.params;
        let (frames, rate) = (f64::from(self.sample.frames), self.sample.rate);
        let end = if p[END_POSITION] > 0.0 { p[END_POSITION] * rate } else { frames };
        let end = clamp(end, 1.0, max(1.0, frames));
        let loop_start = clamp(p[LOOP_START] * rate, 0.0, end - 1.0);
        let loop_end = clamp(p[LOOP_END] * rate, 0.0, frames);
        Region {
            frames,
            end,
            loop_start,
            loop_end: if loop_end <= loop_start { end } else { loop_end },
            loops: self.on(LOOP),
            reverse: self.on(REVERSE),
        }
    }

    fn play_samples(&mut self, gain_glide: f64, bus: &mut Bus) {
        let region = self.region();
        // v1 sets Simpler's volume only for the Recorder.
        let gain = if self.block_type == BlockType::SourceRecorder {
            SOURCE_GAIN * tone_db_to_gain(self.params[source_recorder::VOLUME])
        } else {
            SOURCE_GAIN * 1.0
        };
        let sample = self.sample;
        let (left, right) = (sample.left.samples(), sample.right.samples());
        for voice in &mut self.voices {
            if !voice.sample_playing || left.is_empty() {
                voice.run_envelope(bus.left.len());
                continue;
            }
            for (out_left, out_right) in bus.mono() {
                voice.glide();
                if !voice.sample_playing {
                    break;
                }
                let last = region.frames - 1.0;
                let position = if region.reverse { last - voice.playhead } else { voice.playhead };
                let position = clamp(position, 0.0, last);
                let at = position as usize;
                let next = (at + 1).min(left.len() - 1);
                let f = position - at as f64;
                let (l, r) = (left[at], right[at]);
                let l = f64::from(l) + f * f64::from(left[next] - l);
                let r = f64::from(r) + f * f64::from(right[next] - r);
                let level = if voice.envelope.active() { voice.envelope.tick() } else { 0.0 };
                let expression = voice.expression(gain_glide);
                *out_left += (l * level * gain * expression) as f32;
                *out_right += (r * level * gain * expression) as f32;
                voice.playhead += voice.pitch;
                if region.loops && voice.playhead >= region.loop_end {
                    let length = max(1.0, region.loop_end - region.loop_start);
                    voice.playhead =
                        region.loop_start + (voice.playhead - region.loop_start) % length;
                } else if !region.loops && voice.playhead >= region.end {
                    voice.sample_playing = false;
                }
            }
        }
    }

    /// The website's Microphone, as v1's: muted until something plays it (R1a), with a short ramp
    /// each way.
    pub(super) fn play_microphone(
        &mut self,
        input: Option<(&[f32], &[f32])>,
        rate: f64,
        bus: &mut Bus,
    ) {
        let gain = SOURCE_GAIN * self.params[source_microphone::GAIN];
        let step = 1.0 / (0.005 * rate);
        for (i, (left, right)) in bus.mono().enumerate() {
            let mut open = false;
            for voice in self.voices.iter_mut().filter(|voice| voice.envelope.active()) {
                voice.envelope.tick();
                open = true;
            }
            self.mic_gate =
                if open { min(1.0, self.mic_gate + step) } else { max(0.0, self.mic_gate - step) };
            let Some((in_left, in_right)) = input.filter(|_| self.mic_gate != 0.0) else {
                continue;
            };
            let sum = f64::from(in_left[i]) + f64::from(in_right[i]);
            let x = (sum * 0.5 * gain * self.mic_gate) as f32;
            *left += x;
            *right += x;
        }
    }

    /// Adds a source that makes its own sound to the bus.
    pub(super) fn play_source(&mut self, playing: &Playing, bus: &mut Bus) {
        match self.block_type {
            BlockType::SourceTone => {
                let bank = &*playing.shared.wavetables;
                for (voice, first) in rendering(&mut self.voices) {
                    voice.oscillator = voice.play(voice.oscillator, bank, playing, first, bus);
                }
            }
            BlockType::SourceWavetable => {
                let bank = &*playing.shared.tables;
                for (voice, first) in rendering(&mut self.voices) {
                    voice.table_oscillator =
                        voice.play(voice.table_oscillator, bank, playing, first, bus);
                }
            }
            BlockType::SourceNoise => {
                for (voice, first) in rendering(&mut self.voices) {
                    voice.play_noise(playing.gain_glide, first, bus);
                }
            }
            BlockType::SourceGranular => self.play_grains(bus, playing.rate, playing.gain_glide),
            _ if self.is_sampler() => self.play_samples(playing.gain_glide, bus),
            _ => {}
        }
    }
}
