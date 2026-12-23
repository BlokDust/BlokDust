//! v1's Source voices: Source.NoteOn, NoteOff, GetVoice, RemoveVoice and SetPitch.
use super::{BASE_NOTE_HZ, Engine};
use crate::block::{Block, HeldKey, Voice};
use crate::config::{BlockId, INVALID_BLOCK, VOICES};
use crate::dmath::exp2;
use crate::dsp::{Adsr, TableBank, WavetableBank};
use crate::events::EventKind;
use crate::generated::BlockType;
use crate::generated::param::{
    input_computer_keyboard as keyboard, source_sample, source_tone, source_wavetable,
};
use crate::num::lround;

#[derive(Clone, Copy, Debug)]
pub(super) struct NoteOn {
    /// `INVALID_BLOCK` for power.
    pub controller: BlockId,
    /// −1 for power's default note.
    pub key: i32,
    pub channel: i32,
    pub poly: bool,
    pub glide: f64,
    pub envelope_from_chain: bool,
    pub offset: f64,
}

impl Voice {
    fn plays(&self, controller: BlockId, key: i32, channel: i32) -> bool {
        self.active && self.key == key && self.controller == controller && self.channel == channel
    }

    #[inline(always)]
    pub(super) fn apply_pitch(
        &mut self,
        block_type: BlockType,
        wavetables: &WavetableBank,
        tables: &TableBank,
        sample_rate: f64,
    ) {
        match block_type {
            BlockType::SourceTone => self.oscillator.set_frequency(self.pitch, wavetables),
            BlockType::SourceWavetable => {
                self.table_oscillator.set_frequency(self.pitch, tables, sample_rate);
            }
            _ => {}
        }
    }
}

impl Block {
    /// The free voice let go longest ago.
    fn free_voice(&self) -> Option<usize> {
        let voices = self.voices[..self.voice_count].iter().enumerate();
        voices.filter(|(_, voice)| !voice.active).min_by_key(|(_, v)| v.freed_at).map(|(i, _)| i)
    }

    fn oldest_voice(&self) -> Option<usize> {
        let voices = self.voices[..self.voice_count].iter().enumerate();
        voices.filter(|(_, voice)| voice.active).min_by_key(|(_, v)| v.active_at).map(|(i, _)| i)
    }

    fn release_mono_key(&mut self, released: HeldKey) {
        let mut kept = 0;
        for i in 0..self.mono_held_count {
            if self.mono_held[i] != released {
                self.mono_held[kept] = self.mono_held[i];
                kept += 1;
            }
        }
        self.mono_held_count = kept;
    }

    fn hold_mono_key(&mut self, key: HeldKey) {
        self.release_mono_key(key);
        if self.mono_held_count == self.mono_held.len() {
            self.mono_held.copy_within(1.., 0);
            self.mono_held_count -= 1;
        }
        self.mono_held[self.mono_held_count] = key;
        self.mono_held_count += 1;
    }

    /// The mono voice, if its last key ended recently enough to glide from.
    fn recent_mono_voice(&self, now: i64, window: i64) -> Option<usize> {
        let voice = self.last_mono_voice.filter(|&voice| voice < self.voice_count)?;
        let recent = self.last_mono_off.is_some_and(|off| now - off <= window);
        (recent && !self.voices[voice].active).then_some(voice)
    }
}

/// How a note got its voice.
enum Start {
    Cold,
    /// The envelope plays again, and the pitch glides from the last note's.
    FromRelease,
    /// The voice was sounding: nothing is triggered.
    Legato,
}

impl Engine {
    /// Mono takes or keeps the mono voice; poly takes the first free one, or steals the oldest
    /// without retriggering it.
    fn voice_for(&mut self, slot: usize, note: &NoteOn) -> Option<(usize, Start)> {
        let (now, window) = (self.sample, i64::from(self.sample_rate / 4));
        let block = &mut self.blocks[slot];
        if !note.poly {
            if let Some(voice) = block.mono_voice {
                return Some((voice, Start::Legato));
            }
            if note.controller != INVALID_BLOCK
                && let Some(voice) = block.recent_mono_voice(now, window)
            {
                block.mono_voice = Some(voice);
                return Some((voice, Start::FromRelease));
            }
        }
        let found = match block.free_voice() {
            Some(voice) => (voice, Start::Cold),
            None => {
                let voice = block.oldest_voice()?;
                block.voice_clock += 1;
                block.voices[voice].active_at = block.voice_clock;
                block.voice_steals += 1;
                (voice, Start::Legato)
            }
        };
        if !note.poly {
            block.mono_voice = Some(found.0);
        }
        Some(found)
    }

    pub(super) fn voice_on(&mut self, slot: usize, note: &NoteOn) {
        if !note.poly && note.controller != INVALID_BLOCK {
            let &NoteOn { controller, key, channel, .. } = note;
            let held = HeldKey { key: key as i16, channel: channel as i16, controller };
            self.blocks[slot].hold_mono_key(held);
        }
        let Some((index, start)) = self.voice_for(slot, note) else { return };
        let tick = self.tick;
        let block = &mut self.blocks[slot];
        if !note.poly {
            block.last_mono_voice = Some(index);
        }
        let voice = &mut block.voices[index];
        voice.key = note.key;
        voice.controller = note.controller;
        voice.offset = note.offset;
        // Neutral expression (PLUGIN-0004); the controller sends any initial values right after.
        voice.channel = note.channel;
        voice.bend = 0.0;
        voice.expression_gain = 1.0;
        voice.gain_now = 1.0;
        voice.pressure_floor = 1.0;
        voice.brightness = 1.0;
        voice.trigger_tick = tick;
        voice.slide = -1.0;
        if !voice.active {
            voice.active = true;
            block.voice_clock += 1;
            voice.active_at = block.voice_clock;
        }
        let active = block.voices[..block.voice_count].iter().filter(|v| v.active).count();
        block.peak_voices = block.peak_voices.max(active);
        let glides = !matches!(start, Start::Cold) && active <= 1;
        self.set_pitch(slot, index, if glides { note.glide } else { 0.0 });
        if !matches!(start, Start::Legato) {
            self.trigger(slot, index, note.envelope_from_chain);
        }
        self.blocks[slot].update_note_power();
    }

    /// Starts a voice's envelope, and a sampler from its region's start.
    pub(super) fn trigger(&mut self, slot: usize, index: usize, envelope_from_chain: bool) {
        let envelope = if envelope_from_chain { self.envelope_for(slot) } else { Adsr::default() };
        let rate = self.rate();
        let block = &mut self.blocks[slot];
        let sampler = block.is_sampler();
        let voice = &mut block.voices[index];
        voice.envelope.configure(envelope, rate);
        voice.envelope.gate_on();
        if sampler {
            voice.playhead = block.params[source_sample::START_POSITION] * block.sample.rate;
            voice.sample_playing = block.sample.frames > 0;
        }
        self.log(EventKind::GateOn, self.blocks[slot].id, INVALID_BLOCK);
    }

    /// Releases the voice playing this key for this controller. A mono voice goes back to the newest
    /// key still held, or to power.
    pub(super) fn voice_off(&mut self, slot: usize, controller: BlockId, key: i32, channel: i32) {
        let released = HeldKey { key: key as i16, channel: channel as i16, controller };
        self.blocks[slot].release_mono_key(released);
        for index in 0..VOICES {
            let block = &mut self.blocks[slot];
            if !block.voices[index].plays(controller, key, channel) {
                continue;
            }
            if block.mono_voice == Some(index) {
                if block.mono_held_count > 0 {
                    self.return_to_held_key(slot, index);
                    continue;
                }
                if block.source_power() > 0 && controller != INVALID_BLOCK {
                    self.give_to_power(slot, index);
                    continue;
                }
                block.mono_voice = None;
                block.last_mono_off = Some(self.sample);
            }
            self.release_voice(slot, index);
        }
        self.blocks[slot].update_note_power();
    }

    fn return_to_held_key(&mut self, slot: usize, index: usize) {
        let block = &mut self.blocks[slot];
        let held = block.mono_held[block.mono_held_count - 1];
        let voice = &mut block.voices[index];
        voice.key = i32::from(held.key);
        voice.controller = held.controller;
        voice.channel = i32::from(held.channel);
        voice.bend = 0.0;
        let controller = self.block(held.controller);
        let glide = controller.map_or(0.0, |controller| self.glide_of(controller));
        self.set_pitch(slot, index, glide);
    }

    pub(super) fn release_voice(&mut self, slot: usize, index: usize) {
        let block = &mut self.blocks[slot];
        block.voice_clock += 1;
        let voice = &mut block.voices[index];
        voice.active = false;
        voice.freed_at = block.voice_clock;
        voice.envelope.gate_off();
        self.log(EventKind::GateOff, self.blocks[slot].id, INVALID_BLOCK);
    }

    pub(super) fn release_all_voices(&mut self, slot: usize) {
        for index in 0..VOICES {
            if self.blocks[slot].voices[index].active {
                self.release_voice(slot, index);
            }
        }
    }

    /// Semitones its connected controllers transpose a source by.
    fn controller_transpose(&self, slot: usize) -> f64 {
        self.controllers(slot).fold(0.0, |sum, controller| {
            sum + 12.0 * controller.params[keyboard::TRANSPOSE].round()
        })
    }

    /// The frequency of an oscillator or the playback rate of a sampler, reached in `glide` seconds.
    pub(super) fn set_pitch(&mut self, slot: usize, index: usize, glide: f64) {
        let rate = self.rate();
        let block = &self.blocks[slot];
        let voice = &block.voices[index];
        let p = &block.params;
        let target = if block.is_oscillator() {
            let note = if block.block_type == BlockType::SourceTone {
                source_tone::TRANSPOSE
            } else {
                source_wavetable::TRANSPOSE
            };
            let semitones = p[note] + p[note + 1];
            let hz = if voice.key >= 0 {
                let key = f64::from(voice.key) + self.controller_transpose(slot);
                440.0 * exp2((key + semitones + voice.bend - 69.0) / 12.0)
            } else {
                BASE_NOTE_HZ * exp2(semitones / 12.0)
            };
            if voice.offset != 0.0 { hz * exp2(voice.offset / 12.0) } else { hz }
        } else if block.is_sampler() || block.block_type == BlockType::SourceGranular {
            let played = if voice.key >= 0 {
                f64::from(voice.key) + self.controller_transpose(slot) + voice.bend - 60.0
            } else {
                0.0
            };
            let tuning = p[source_sample::PLAYBACK_RATE] + p[source_sample::DETUNE];
            exp2((tuning + played + voice.offset) / 12.0) * (block.sample.rate / rate)
        } else {
            return;
        };
        let samples = lround(glide * rate);
        let block = &mut self.blocks[slot];
        let voice = &mut block.voices[index];
        if samples > 0 && voice.pitch > 0.0 {
            voice.glide_to = target;
            voice.glide_left = samples;
            voice.glide_step = (target - voice.pitch) / f64::from(samples);
        } else {
            voice.pitch = target;
            voice.glide_left = 0;
            let (wavetables, tables) = (&self.shared.wavetables, &self.shared.tables);
            voice.apply_pitch(block.block_type, wavetables, tables, rate);
        }
    }
}
