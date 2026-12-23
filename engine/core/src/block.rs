//! The engine-owned patch state (ARCHITECTURE-0002). Fixed capacity: nothing here allocates.
use crate::block_set::BlockSet;
use crate::config::{BlockId, INVALID_BLOCK, MAX_PULSE_DELAYS, MAX_PULSES_PER_BLOCK, VOICES};
use crate::dsp;
use crate::generated::{BlockInfo, BlockKind, BlockType, MAX_PARAMS};
use crate::host_audio::HostAudio;
use crate::rng::Pcg32;

/// v1 GrainsAmount.
pub const GRAINS: usize = 12;
pub const HELD_KEYS: usize = 16;

/// One of a source's voices. Voice 0 is every source's; a polyphonic controller adds more. Power and
/// mono controllers share the source's mono voice.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub active: bool,
    /// The controller playing it, or `INVALID_BLOCK` for power.
    pub controller: BlockId,
    /// The key played, or −1 for power's default note.
    pub key: i32,
    pub freed_at: u64,
    pub active_at: u64,
    pub envelope: dsp::Envelope,
    pub oscillator: dsp::Oscillator,
    pub table_oscillator: dsp::TableOscillator,
    pub noise: dsp::Noise,
    /// Frames into the sample.
    pub playhead: f64,
    pub sample_playing: bool,
    /// Hz for an oscillator, playback rate for a sampler.
    pub pitch: f64,
    /// Semitones on top of the note: a Chord's interval, an Arpeggiator's octave.
    pub offset: f64,
    pub glide_to: f64,
    pub glide_step: f64,
    pub glide_left: i32,
    // Per-note expression (PLUGIN-0004).
    pub channel: i32,
    pub bend: f64,
    pub expression_gain: f64,
    /// Its level before, or without, pressure.
    pub pressure_floor: f64,
    /// `expression_gain`, glided so pressure steps do not crackle.
    pub gain_now: f64,
    /// Slide to brightness: a one-pole low-pass coefficient (1 is open), and its state.
    pub brightness: f64,
    pub brightness_state: f64,
    /// A slide in the tick the voice was triggered sets a Sample's start.
    pub trigger_tick: u32,
    /// The last slide (0–1), or −1.
    pub slide: f64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            controller: INVALID_BLOCK,
            key: -1,
            freed_at: 0,
            active_at: 0,
            envelope: dsp::Envelope::default(),
            oscillator: dsp::Oscillator::default(),
            table_oscillator: dsp::TableOscillator::default(),
            noise: dsp::Noise::default(),
            playhead: 0.0,
            sample_playing: false,
            pitch: 0.0,
            offset: 0.0,
            glide_to: 0.0,
            glide_step: 0.0,
            glide_left: 0,
            channel: 0,
            bend: 0.0,
            expression_gain: 1.0,
            pressure_floor: 1.0,
            gain_now: 1.0,
            brightness: 1.0,
            brightness_state: 0.0,
            trigger_tick: 0,
            slide: -1.0,
        }
    }
}

impl Voice {
    /// One sample of its glide (Tone's linearRampToValue). True if the pitch moved.
    #[inline(always)]
    pub(crate) fn glide(&mut self) -> bool {
        if self.glide_left <= 0 {
            return false;
        }
        self.glide_left -= 1;
        self.pitch = if self.glide_left > 0 { self.pitch + self.glide_step } else { self.glide_to };
        true
    }

    /// The pressure gain this sample: exactly `expression_gain` once settled.
    #[inline(always)]
    pub(crate) fn expression(&mut self, glide: f64) -> f64 {
        if self.gain_now != self.expression_gain {
            self.gain_now += (self.expression_gain - self.gain_now) * glide;
            if (self.expression_gain - self.gain_now).abs() < 1e-7 {
                self.gain_now = self.expression_gain;
            }
        }
        self.gain_now
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldKey {
    pub key: i16,
    pub channel: i16,
    pub controller: BlockId,
}

/// A Chord's notes for one note in, kept while its root and chord stay, so re-arranging never moves
/// them.
#[derive(Clone, Copy, Debug)]
pub struct Voicing {
    pub root: i16,
    pub quality: i8,
    pub count: u8,
    pub offsets: [i8; 4],
}

impl Default for Voicing {
    fn default() -> Self {
        Self { root: -1000, quality: -1, count: 0, offsets: [0; 4] }
    }
}

/// A key held on an arranged source.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArrangedKey {
    pub held: HeldKey,
    pub pitch_only: bool,
    pub poly: bool,
    /// A slide, in semitones.
    pub bend: f64,
    /// What Random Note picked for it.
    pub random: Option<i16>,
    pub voicing: Voicing,
}

/// A note an arranged source should be sounding.
#[derive(Clone, Copy, Debug)]
pub struct ArrangedNote {
    pub controller: BlockId,
    pub key: i32,
    pub channel: i32,
    pub offset: f64,
    pub bend: f64,
    /// The held key it came from, or none for the source's own note.
    pub source: Option<u8>,
}

impl Default for ArrangedNote {
    fn default() -> Self {
        Self { controller: 0, key: -1, channel: 0, offset: 0.0, bend: 0.0, source: None }
    }
}

/// An arranged source (AUDIO-0002) has a note effect in its chain, or a keyboard whose keys only set
/// its pitch: it takes its notes from here instead of v1's voice rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arrangement {
    pub on: bool,
    /// Sounding when last arranged.
    pub gate: bool,
    /// Oldest first.
    pub keys: [ArrangedKey; HELD_KEYS],
    pub key_count: usize,
    /// Random Note's pick for the source's own note this trigger.
    pub random_note: Option<ArrangedNote>,
    pub own_voicing: Voicing,
    /// The newest chord's notes, which Smooth leads the next one from.
    pub last_chord: [f64; 4],
    pub last_chord_count: usize,
    pub arp_step: i32,
    pub arp_random: u32,
    pub arp_ticks: i32,
    pub arp_slot: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub on: bool,
    pub position: f64,
    pub rate: f64,
    pub age: i32,
    pub length: i32,
}

impl Default for Grain {
    fn default() -> Self {
        Self { on: false, position: 0.0, rate: 1.0, age: 0, length: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub left: HostAudio,
    pub right: HostAudio,
    pub frames: u32,
    pub rate: f64,
}

impl Default for Sample {
    fn default() -> Self {
        Self { left: HostAudio::EMPTY, right: HostAudio::EMPTY, frames: 0, rate: 48000.0 }
    }
}

impl Sample {
    pub fn seconds(&self) -> f64 {
        f64::from(self.frames) / self.rate
    }
}

/// The running DSP of a block's own type.
#[derive(Clone, Copy, Debug, Default)]
#[expect(clippy::large_enum_variant, reason = "a block cannot allocate on the audio thread")]
pub enum Effect {
    #[default]
    None,
    Filter {
        chain: dsp::BiquadChain<1>,
        level: f32,
    },
    Eq(dsp::BiquadChain<4>),
    Volume(dsp::Volume),
    Distortion(dsp::Distortion),
    BitCrusher(dsp::BitCrusher),
    Phaser(dsp::Phaser),
    Chorus(dsp::Chorus),
    Reverb(dsp::Freeverb),
    PingPong(dsp::PingPong),
    AutoWah(dsp::AutoWah),
    Chomp(dsp::Chomp),
    Chopper(dsp::Chopper),
    PitchShift(dsp::PitchShift),
    /// Vibrato and Scuzz: oscillator detune in cents.
    Detune(dsp::Lfo),
    Compressor,
    Convolver {
        user_impulse: bool,
    },
    /// What a Sound Laser hears through its Band.
    Hearing([dsp::Biquad; 2]),
}

impl Effect {
    fn for_type(block_type: BlockType) -> Self {
        match block_type {
            BlockType::FxFilter => Self::Filter { chain: Default::default(), level: 1.0 },
            BlockType::FxEq => Self::Eq(Default::default()),
            BlockType::FxVolume => Self::Volume(Default::default()),
            BlockType::FxDistortion => Self::Distortion(Default::default()),
            BlockType::FxBitCrusher => Self::BitCrusher(Default::default()),
            BlockType::FxPhaser => Self::Phaser(Default::default()),
            BlockType::FxChorus => Self::Chorus(Default::default()),
            BlockType::FxReverb => Self::Reverb(Default::default()),
            BlockType::FxStereoDelay => Self::PingPong(Default::default()),
            BlockType::FxAutoWah => Self::AutoWah(Default::default()),
            BlockType::FxChomp => Self::Chomp(Default::default()),
            BlockType::FxChopper => Self::Chopper(Default::default()),
            BlockType::FxPitchShifter => Self::PitchShift(Default::default()),
            BlockType::FxVibrato | BlockType::FxScuzz => Self::Detune(Default::default()),
            BlockType::FxCompressor => Self::Compressor,
            BlockType::FxConvolver => Self::Convolver { user_impulse: false },
            BlockType::PowerSoundLaser => Self::Hearing(Default::default()),
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub alive: bool,
    pub id: BlockId,
    pub block_type: BlockType,
    pub kind: BlockKind,
    pub x: f64,
    pub y: f64,
    pub params: [f64; MAX_PARAMS],

    // Power, by what gives it.
    /// Connected Power blocks, and Toggles, Counters and Chances that are on.
    pub static_power: i32,
    pub default_envelope_power: i32,
    pub pulse_power: usize,
    pub pulse_end_tick: [u32; MAX_PULSES_PER_BLOCK],
    /// Lasers hitting it now.
    pub laser_power: i32,
    /// A connected controller holds a note on this source; display only.
    pub note_power: i32,
    pub press_power: i32,
    /// An Emitter or Laser whose keyboard holds a key.
    pub key_power: i32,

    /// A Pulse's hits waiting out its Delay (SIMULATION-0010).
    pub pulse_delay_count: usize,
    pub pulse_fire_tick: [u32; MAX_PULSE_DELAYS],
    /// Oldest first.
    pub keys_held: [u8; HELD_KEYS],
    pub key_count: usize,
    /// A key was pressed since the last tick: an Emitter fires once.
    pub key_pressed: bool,
    pub emit_counter: i32,
    /// The beat-grid slot a synced Emitter last saw.
    pub beat_slot: i64,
    /// The Angle as set, where a synced Laser points at beat 0.
    pub laser_angle: f64,
    pub laser_turning: bool,
    pub laser_beat: f64,
    /// Power, not notes, is holding a voice.
    pub power_on: bool,
    /// A Power cut by a particle gives none until this tick (0: not cut) …
    pub gap_until: u32,
    /// … nor while a beam touches it.
    pub beam_cut: bool,
    /// Struck again while hits held it (SIMULATION-0008, SIMULATION-0012).
    pub restrike: bool,
    pub laser_hits: BlockSet,
    pub beam_on: bool,

    /// The params an LFO is moving, a bit each, and what they are set to (AUDIO-0003).
    pub modulated: u32,
    pub modulation_base: [f64; MAX_PARAMS],
    pub lfo_phase: f64,
    /// The level a Sound Laser hears.
    pub listen_level: f64,
    pub hold_until: u32,
    pub listen_on: bool,
    pub counter_step: i32,
    pub counter_heard_step: i32,
    /// A Counter or Chance that is on.
    pub counter_fired: bool,

    pub voices: [Voice; VOICES],
    pub voice_count: usize,
    pub mono_voice: Option<usize>,
    /// A key pressed soon after the mono voice ended glides from it.
    pub last_mono_voice: Option<usize>,
    pub last_mono_off: Option<i64>,
    /// Oldest first; letting go of the sounding key returns to the newest left.
    pub mono_held: [HeldKey; HELD_KEYS],
    pub mono_held_count: usize,
    pub voice_clock: u64,
    pub peak_voices: usize,
    pub voice_steals: u32,
    pub arrangement: Arrangement,

    pub sample: Sample,
    pub grains: [Grain; GRAINS],
    pub grain_timer: i32,
    pub grain_index: usize,
    /// Seeded by block id, so the patch seed stays visual-only.
    pub rng: Pcg32,
    /// The website's Microphone: 0 muted to 1 open, ramped.
    pub mic_gate: f64,

    pub effect: Effect,
    /// Its place in the engine pool for its type; none bypasses it.
    pub pool: Option<usize>,
    /// Readouts for the open panel: what each holds depends on the type.
    pub monitor: [f32; 4],
    pub added_at: i64,
    /// The param the latest change was for.
    pub last_param: Option<usize>,
    pub configured: bool,
}

impl Default for Block {
    fn default() -> Self {
        let block_type = BlockType::ALL[0];
        Self {
            alive: false,
            id: INVALID_BLOCK,
            block_type,
            kind: block_type.info().kind,
            x: 0.0,
            y: 0.0,
            params: [0.0; MAX_PARAMS],
            static_power: 0,
            default_envelope_power: 0,
            pulse_power: 0,
            pulse_end_tick: [0; MAX_PULSES_PER_BLOCK],
            laser_power: 0,
            note_power: 0,
            press_power: 0,
            key_power: 0,
            pulse_delay_count: 0,
            pulse_fire_tick: [0; MAX_PULSE_DELAYS],
            keys_held: [0; HELD_KEYS],
            key_count: 0,
            key_pressed: false,
            emit_counter: 0,
            beat_slot: -1,
            laser_angle: 0.0,
            laser_turning: false,
            laser_beat: 0.0,
            power_on: false,
            gap_until: 0,
            beam_cut: false,
            restrike: false,
            laser_hits: BlockSet::EMPTY,
            beam_on: false,
            modulated: 0,
            modulation_base: [0.0; MAX_PARAMS],
            lfo_phase: 0.0,
            listen_level: 0.0,
            hold_until: 0,
            listen_on: false,
            counter_step: 0,
            counter_heard_step: -1,
            counter_fired: false,
            voices: [Voice::default(); VOICES],
            voice_count: 1,
            mono_voice: None,
            last_mono_voice: None,
            last_mono_off: None,
            mono_held: [HeldKey::default(); HELD_KEYS],
            mono_held_count: 0,
            voice_clock: 0,
            peak_voices: 0,
            voice_steals: 0,
            arrangement: Arrangement { arp_step: -1, ..Arrangement::default() },
            sample: Sample::default(),
            grains: [Grain::default(); GRAINS],
            grain_timer: 0,
            grain_index: 0,
            rng: Pcg32::default(),
            mic_gate: 0.0,
            effect: Effect::None,
            pool: None,
            monitor: [0.0; 4],
            added_at: 0,
            last_param: None,
            configured: false,
        }
    }
}

impl Block {
    /// A new block at its defaults.
    pub(crate) fn added(id: BlockId, block_type: BlockType, x: f64, y: f64, at: i64) -> Self {
        let info = block_type.info();
        let mut block = Self {
            alive: true,
            id,
            block_type,
            kind: info.kind,
            x,
            y,
            added_at: at,
            rng: Pcg32::new(0x6A1A_5EED ^ u64::from(id), u64::from(id)),
            effect: Effect::for_type(block_type),
            ..Self::default()
        };
        for (value, param) in block.params.iter_mut().zip(info.params) {
            *value = param.default;
        }
        block
    }

    #[inline(always)]
    pub fn info(&self) -> &'static BlockInfo {
        self.block_type.info()
    }

    pub fn power(&self) -> i32 {
        self.source_power() + self.note_power + self.key_power
    }

    /// The power that holds a source's power voice: everything but controller notes.
    pub fn source_power(&self) -> i32 {
        self.static_power + self.pulse_power as i32 + self.laser_power + self.press_power
    }

    /// Any voice is held on.
    pub fn gated(&self) -> bool {
        self.voices.iter().any(|voice| voice.active)
    }

    /// Sample, Recorder and SampleGen, which share v1's SamplerBase params.
    pub fn is_sampler(&self) -> bool {
        use BlockType::{SourceRecorder, SourceSample, SourceSampleGen};
        matches!(self.block_type, SourceSample | SourceRecorder | SourceSampleGen)
    }

    /// Tone and Wavetable, which share pitch and expression rules.
    pub fn is_oscillator(&self) -> bool {
        matches!(self.block_type, BlockType::SourceTone | BlockType::SourceWavetable)
    }

    pub(crate) fn on(&self, param: usize) -> bool {
        self.params[param] != 0.0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    /// Grid units per tick.
    pub vx: f64,
    pub vy: f64,
    /// Ticks left.
    pub life: i32,
    pub size: f32,
    /// Not moved since it was born: an Emitter catches only particles that enter it (R5b).
    pub fresh: bool,
}

impl BlockKind {
    /// Is it on the source side of a proximity connection?
    pub fn is_source_side(self) -> bool {
        matches!(self, Self::AudioSource | Self::PowerSource)
    }

    /// Does a power block next to it power it?
    pub fn takes_power(self) -> bool {
        self.is_source_side() || self == Self::Gate
    }

    /// Does it have a catchment?
    pub fn is_effect_side(self) -> bool {
        self.is_power_effect_like() || matches!(self, Self::PreEffect | Self::PostEffect)
    }

    /// v1's PowerEffect classes, which stay out of audio chains.
    pub fn is_power_effect_like(self) -> bool {
        use BlockKind::{Controller, Listener, Logic, Modulator, PowerEffect};
        matches!(self, PowerEffect | Logic | Controller | Listener | Modulator)
    }

    /// SPEC-CONNECTIONS-PROXIMITY R2 and R3.
    pub fn may_connect(source: Self, effect: Self) -> bool {
        if !source.takes_power() || !effect.is_effect_side() {
            return false;
        }
        match (source, effect) {
            (Self::Gate, _) => matches!(effect, Self::PowerEffect | Self::Logic),
            (_, Self::Listener) => source == Self::AudioSource,
            (Self::PowerSource, _) => {
                matches!(effect, Self::PowerEffect | Self::Logic | Self::Controller)
            }
            _ => true,
        }
    }
}
