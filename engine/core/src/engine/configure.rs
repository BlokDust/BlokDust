//! Each block's DSP, set from its params, and the pooled memory behind it.
use super::{Engine, SampleBuffer};
use crate::block::{Block, Effect, Sample};
use crate::config::{BlockId, MAX_DELAY_SECONDS, VOICES};
use crate::dmath;
use crate::dsp::{Adsr, Filter, TableBank, Waveform};
use crate::generated::BlockType;
use crate::generated::param::*;
use crate::num::{choice, clamp, min};

/// Decorrelates the random streams of a patch's blocks.
fn block_seed(seed: u64, id: BlockId) -> u64 {
    seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(u64::from(id))
}

fn waveform(value: f64) -> Waveform {
    Waveform::from_index(value as i32)
}

impl Engine {
    pub(super) fn configure_dsp(&mut self, slot: usize) {
        let rate = self.rate();
        let (tempo, seed, now) = (self.tempo, self.seed, self.sample);
        let block = &mut self.blocks[slot];
        // Load-time params arrive at the block's creation sample: they initialise, never glide.
        let loading = now == block.added_at;
        let first = !block.configured || loading;
        block.configured = true;
        let p = &block.params;
        match &mut block.effect {
            Effect::None | Effect::Convolver { .. } => self.configure_source(slot, first),
            Effect::Filter { chain, level } => {
                use fx_filter::{FREQUENCY, GAIN, Q, TYPE};
                let (hz, gain) = (p[FREQUENCY], p[GAIN]);
                *level = 1.0;
                // Low and High pass take Gain as resonance; a Web Audio band pass has none, so
                // there it is the level.
                match (p[TYPE] as i32).clamp(0, 3) {
                    0 => chain.set(0, Filter::Peaking, hz, p[Q], gain, rate),
                    1 => chain.set(0, Filter::Lowpass, hz, gain, 0.0, rate),
                    2 => chain.set(0, Filter::Highpass, hz, gain, 0.0, rate),
                    _ => {
                        chain.set(0, Filter::Bandpass, hz, p[Q], gain, rate);
                        *level = dmath::exp10(gain / 20.0) as f32;
                    }
                }
            }
            Effect::Eq(eq) => {
                use Filter::{Highshelf, Lowshelf, Peaking};
                let bands = p[fx_eq::FREQUENCY_1..=fx_eq::GAIN_4].chunks_exact(3);
                for (i, (band, filter)) in
                    bands.zip([Lowshelf, Peaking, Peaking, Highshelf]).enumerate()
                {
                    eq.set(i, filter, band[0], band[1], band[2], rate);
                }
            }
            Effect::Volume(volume) => volume.set(p[fx_volume::GAIN]),
            Effect::Distortion(distortion) => {
                distortion.set(p[fx_distortion::DRIVE], p[fx_distortion::MIX]);
            }
            Effect::BitCrusher(crusher) => {
                crusher.set(p[fx_bit_crusher::BITS], p[fx_bit_crusher::MIX]);
            }
            Effect::Phaser(phaser) => {
                use fx_phaser::{BASE_FREQUENCY, DEPTH, MIX, RATE};
                phaser.configure(p[RATE], p[DEPTH], p[BASE_FREQUENCY], p[MIX], rate, first);
            }
            Effect::Chorus(chorus) => {
                use fx_chorus::{DELAY_TIME, DEPTH, FEEDBACK, RATE};
                chorus.configure(p[RATE], p[DELAY_TIME], p[DEPTH], p[FEEDBACK], rate, first);
            }
            Effect::Reverb(reverb) => {
                use fx_reverb::{DAMPENING, MIX, ROOM_SIZE};
                reverb.configure(p[MIX], rate);
                // v1's Reverb.Init passes the two in the wrong order, so a new or loaded one runs
                // with them swapped until a slider moves (SPEC-AUDIO-V1-PARITY).
                if loading {
                    reverb.set_room_size(p[DAMPENING]);
                    reverb.set_dampening(p[ROOM_SIZE]);
                } else if block.last_param == Some(ROOM_SIZE) {
                    reverb.set_room_size(p[ROOM_SIZE]);
                } else if block.last_param == Some(DAMPENING) {
                    reverb.set_dampening(p[DAMPENING]);
                }
            }
            Effect::PingPong(delay) => {
                use fx_stereo_delay::{DELAY_BEATS, DELAY_TIME, FEEDBACK, MIX, SYNC};
                let seconds = if p[SYNC] != 0.0 {
                    min(p[DELAY_BEATS] * 60.0 / tempo, MAX_DELAY_SECONDS)
                } else {
                    clamp(p[DELAY_TIME], 0.0, 0.5)
                };
                delay.configure(seconds, p[FEEDBACK], p[MIX], rate, first);
            }
            Effect::AutoWah(wah) => {
                use fx_auto_wah::{ATTACK, BASE_FREQUENCY, MIX, OCTAVES, RELEASE};
                wah.configure(p[OCTAVES], p[BASE_FREQUENCY], p[MIX], p[ATTACK], p[RELEASE], rate);
            }
            Effect::Chomp(chomp) => {
                use fx_chomp::{GAIN, Q, RATE};
                chomp.configure(p[RATE], p[Q], p[GAIN], rate, first, block_seed(seed, block.id));
            }
            Effect::Chopper(chopper) => {
                use fx_chopper::{DEPTH, MIX, RATE, SPREAD, WAVEFORM};
                let shape = p[WAVEFORM] as i32;
                chopper.configure(p[RATE], p[DEPTH], p[SPREAD], shape, p[MIX], rate, first);
            }
            Effect::PitchShift(shifter) => {
                use fx_pitch_shifter::{MIX, PITCH_OFFSET};
                shifter.configure(p[PITCH_OFFSET], p[MIX], rate, first);
            }
            Effect::Detune(lfo) => {
                let (hz, depth, shape) = if block.block_type == BlockType::FxVibrato {
                    (p[fx_vibrato::RATE], p[fx_vibrato::DEPTH], p[fx_vibrato::WAVEFORM])
                } else {
                    (p[fx_scuzz::RATE], p[fx_scuzz::DEPTH], p[fx_scuzz::WAVEFORM])
                };
                lfo.set(hz, waveform(shape), 0.0, -depth, depth, rate);
            }
            Effect::Hearing(filters) => {
                let [first, second] = match choice(p[power_sound_laser::BAND], 0, 3) {
                    1 => [(Filter::Lowpass, 250.0), (Filter::Lowpass, 250.0)],
                    2 => [(Filter::Highpass, 250.0), (Filter::Lowpass, 2500.0)],
                    3 => [(Filter::Highpass, 2500.0), (Filter::Highpass, 2500.0)],
                    _ => return,
                };
                filters[0].set(first.0, first.1, 0.0, 0.0, rate);
                filters[1].set(second.0, second.1, 0.0, 0.0, rate);
            }
            Effect::Compressor => {
                use fx_compressor::{ATTACK, KNEE, RATIO, RELEASE, THRESHOLD};
                if let Some(place) = block.pool {
                    self.compressors[place].set_params(
                        clamp(p[THRESHOLD], -100.0, 0.0),
                        clamp(p[KNEE], 0.0, 40.0),
                        clamp(p[RATIO], 1.0, 20.0),
                        clamp(p[ATTACK], 0.0, 1.0),
                        clamp(p[RELEASE], 0.01, 1.0),
                    );
                }
            }
        }
    }

    fn configure_source(&mut self, slot: usize, first: bool) {
        let rate = self.rate();
        let block = &mut self.blocks[slot];
        let block_type = block.block_type;
        let pitched =
            block.is_sampler() || block.is_oscillator() || block_type == BlockType::SourceGranular;
        if !pitched && block_type != BlockType::SourceNoise {
            return;
        }
        // Position only moves the read point: no re-pitch, so an LFO on it never cuts a glide short.
        let moves_position = block_type == BlockType::SourceWavetable
            && block.last_param == Some(source_wavetable::POSITION);
        for index in 0..VOICES {
            let block = &mut self.blocks[slot];
            let voice = &mut block.voices[index];
            let p = &block.params;
            if first {
                voice.envelope.configure(Adsr::default(), rate);
            }
            match block_type {
                BlockType::SourceTone => {
                    voice.oscillator.set_waveform(waveform(p[source_tone::WAVEFORM]));
                }
                BlockType::SourceWavetable => {
                    let oscillator = &mut voice.table_oscillator;
                    let last = TableBank::TABLES as i32 - 1;
                    oscillator.set_table(choice(p[source_wavetable::TABLE], 0, last));
                    oscillator.set_glide(self.gain_glide);
                    oscillator.set_position(p[source_wavetable::POSITION], first);
                }
                BlockType::SourceNoise => {
                    voice.noise.set_colour(p[source_noise::WAVEFORM] as i32);
                }
                _ => {}
            }
            if pitched && !moves_position {
                self.set_pitch(slot, index, 0.0);
            }
        }
    }

    /// The ADSR the source's chain gives it: its last Envelope's, or the default.
    pub(super) fn envelope_for(&self, slot: usize) -> Adsr {
        let Some(envelope) = self.last_in_chain(slot, BlockType::FxEnvelope) else {
            return Adsr::default();
        };
        let p = &self.blocks[envelope].params;
        Adsr {
            attack: p[fx_envelope::ATTACK],
            decay: p[fx_envelope::DECAY],
            sustain: p[fx_envelope::SUSTAIN],
            release: p[fx_envelope::RELEASE],
        }
    }

    pub(super) fn acquire_dsp(&mut self, slot: usize) {
        let block = &mut self.blocks[slot];
        match block.block_type {
            BlockType::SourceNoise => {
                let seed = block_seed(self.seed, block.id);
                for (index, voice) in (0u64..).zip(&mut block.voices) {
                    voice.noise.seed(seed.wrapping_add(index * 0x0100_0193));
                }
            }
            BlockType::FxReverb => block.pool = self.reverb_pool.acquire(slot),
            BlockType::FxStereoDelay => block.pool = self.delay_pool.acquire(slot),
            BlockType::FxChorus => block.pool = self.chorus_pool.acquire(slot),
            BlockType::FxPitchShifter => block.pool = self.pitch_pool.acquire(slot),
            BlockType::PowerSoundLaser => block.pool = self.listener_places.acquire(slot),
            BlockType::FxConvolver => {
                block.pool = self.convolver_places.acquire(slot);
                if let Some(place) = block.pool {
                    self.convolvers[place].reset();
                }
            }
            BlockType::FxCompressor => {
                block.pool = self.compressor_places.acquire(slot);
                if let Some(place) = block.pool {
                    self.compressors[place].reset();
                    block.monitor[0] = -100.0;
                }
            }
            BlockType::SourceStage => {
                block.pool = self.stage_places.acquire(slot);
                if let Some(place) = block.pool {
                    self.stages[place] = None;
                    self.stage_notes[place].clear();
                }
            }
            _ => {}
        }
    }

    pub(super) fn release_dsp(&mut self, slot: usize) {
        let block = &mut self.blocks[slot];
        let Some(place) = block.pool.take() else { return };
        match block.block_type {
            BlockType::FxReverb => self.reverb_pool.release(place),
            BlockType::FxStereoDelay => self.delay_pool.release(place),
            BlockType::FxChorus => self.chorus_pool.release(place),
            BlockType::FxPitchShifter => self.pitch_pool.release(place),
            BlockType::PowerSoundLaser => self.listener_places.release(place),
            BlockType::FxConvolver => self.convolver_places.release(place),
            BlockType::FxCompressor => self.compressor_places.release(place),
            BlockType::SourceStage => {
                self.stage_places.release(place);
                self.stages[place] = None;
            }
            _ => {}
        }
    }

    /// Between `process` calls: gives a sampler its audio, or a Convolver its impulse response,
    /// whose spectra take a few milliseconds to build here. Empty audio detaches. A new file gets
    /// v1's region defaults unless the patch has a region already.
    pub fn attach_sample(&mut self, id: BlockId, buffer: &SampleBuffer) -> bool {
        let engine_rate = self.rate();
        let Some(slot) = self.slot_of(id) else { return false };
        let rate = if buffer.sample_rate > 0.0 { buffer.sample_rate } else { engine_rate };
        let block = &mut self.blocks[slot];
        if let Effect::Convolver { user_impulse } = &mut block.effect {
            let Some(place) = block.pool else { return false };
            let right = buffer.right.samples();
            let right = (!right.is_empty()).then_some(right);
            let kernel = &mut self.user_impulses[place];
            kernel.build(buffer.left.samples(), right, rate, engine_rate);
            *user_impulse = kernel.valid();
            return true;
        }
        if !block.is_sampler() && block.block_type != BlockType::SourceGranular {
            return false;
        }
        block.set_sample(buffer, rate);
        if block.is_sampler() {
            self.configure_dsp(slot);
            self.blocks[slot].restart_samples();
        }
        true
    }
}

impl Block {
    fn set_sample(&mut self, buffer: &SampleBuffer, rate: f64) {
        let mono = buffer.right.samples().is_empty();
        let right = if mono { buffer.left } else { buffer.right };
        let frames = buffer.left.samples().len() as u32;
        self.sample = Sample { left: buffer.left, right, frames, rate };
        for voice in &mut self.voices {
            voice.sample_playing = false;
        }
        for grain in &mut self.grains {
            grain.on = false;
        }
        if frames == 0 {
            return;
        }
        let seconds = self.sample.seconds();
        if self.block_type == BlockType::SourceGranular {
            if self.params[source_granular::REGION] <= 0.0 {
                self.params[source_granular::REGION] = seconds / 2.0;
            }
        } else if self.params[source_sample::END_POSITION] <= 0.0 {
            self.params[source_sample::START_POSITION] = 0.0;
            self.params[source_sample::END_POSITION] = seconds;
            self.params[source_sample::LOOP_START] = seconds * 0.5;
            self.params[source_sample::LOOP_END] = seconds;
        }
    }
}

const _: () = {
    use source_sample as sample;
    assert!(source_recorder::PLAYBACK_RATE == sample::PLAYBACK_RATE);
    assert!(source_recorder::REVERSE == sample::REVERSE);
    assert!(source_recorder::START_POSITION == sample::START_POSITION);
    assert!(source_recorder::LOOP_END == sample::LOOP_END);
    assert!(source_recorder::VOLUME == sample::VOLUME);
    assert!(source_sample_gen::PLAYBACK_RATE == sample::PLAYBACK_RATE);
    assert!(source_sample_gen::REVERSE == sample::REVERSE);
    assert!(source_sample_gen::LOOP_END == sample::LOOP_END);
    assert!(source_granular::PLAYBACK_RATE == sample::PLAYBACK_RATE);
    assert!(source_granular::DETUNE == sample::DETUNE);
    assert!(source_tone::TRANSPOSE + 1 == source_tone::FINE);
    assert!(source_wavetable::TRANSPOSE + 1 == source_wavetable::FINE);
    assert!(source_audio_in::GAIN == source_microphone::GAIN);
    assert!(power_sound_laser::ANGLE == power_laser::ANGLE);
    assert!(power_sound_laser::RANGE == power_laser::RANGE);
    assert!(input_touchpad::TRANSPOSE == input_computer_keyboard::TRANSPOSE);
    assert!(input_touchpad::GLIDE == input_computer_keyboard::GLIDE);
    assert!(input_touchpad::IS_POLYPHONIC == input_computer_keyboard::IS_POLYPHONIC);
    assert!(input_touchpad::POLYPHONIC == input_computer_keyboard::POLYPHONIC);
    assert!(input_midi_controller::TRANSPOSE == input_computer_keyboard::TRANSPOSE);
    assert!(input_midi_controller::GLIDE == input_computer_keyboard::GLIDE);
    assert!(input_midi_controller::IS_POLYPHONIC == input_computer_keyboard::IS_POLYPHONIC);
    assert!(input_midi_controller::POLYPHONIC == input_computer_keyboard::POLYPHONIC);
};
