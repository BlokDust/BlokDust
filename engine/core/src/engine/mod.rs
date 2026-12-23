//! The engine, split by job. Threading: a `CommandSender` belongs to one control thread; everything
//! else to the audio thread, or to a single offline one.
mod arrange;
mod commands;
mod configure;
mod effects;
mod granular;
mod lasers;
mod lookups;
mod modulators;
mod notes;
mod particles;
mod pools;
mod power;
mod render;
mod routing;
mod snapshots;
mod sources;
mod stage_notes;
mod tick;
mod topology;
mod voices;

pub use snapshots::map_automation;

use crate::block::{Block, Particle};
use crate::block_set::BlockSet;
use crate::command::Command;
use crate::command_queue::{Receiver, Sender, channel};
use crate::config::*;
use crate::connections::{Chains, ConnectionGraph};
use crate::dmath;
use crate::dsp;
use crate::events::{Beam, Event};
use crate::host_audio::HostAudio;
use crate::memory::{OutOfMemory, boxed, each, filled, room, zeros};
use crate::rng::Pcg32;
use crate::stages::StageLink;
use lasers::Ray;
use particles::{Obstacle, Split};
use pools::{DelayPool, Places, Stereo};
use stage_notes::{OutsideKeys, StageNotes};
use std::sync::Arc;

const BASE_NOTE_HZ: f64 = 261.6;
const DEGREES: f64 = dmath::PI / 180.0;

#[derive(Clone, Copy, Debug)]
pub struct EngineConfig {
    pub sample_rate: i32,
    pub seed: u64,
    /// v1's master bus compressor; off only where tests measure raw levels.
    pub master_compressor: bool,
    /// Plugins: v1's Microphone is the DAW track, so it is passed through like Audio In.
    pub host_input: bool,
    /// The voices a polyphonic controller adds to a source, 1 to `MAX_POLYPHONY`. A host setting,
    /// never in a patch.
    pub polyphony: i32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            seed: 1,
            master_compressor: true,
            host_input: false,
            polyphony: DEFAULT_POLYPHONY,
        }
    }
}

/// Decoded audio for a sampler, or an impulse response for a Convolver. It is the user's own file
/// (DATA-0005), decoded and owned by the host.
#[derive(Clone, Copy, Debug)]
pub struct SampleBuffer {
    pub left: HostAudio,
    /// Empty for mono.
    pub right: HostAudio,
    pub sample_rate: f64,
}

/// The control thread's end of an engine's command queue.
pub struct CommandSender(Sender<Command>);

impl CommandSender {
    /// False when the queue is full.
    pub fn push(&mut self, command: Command) -> bool {
        self.0.push(command)
    }
}

/// What every engine in a tree reads and none changes.
#[derive(Clone, Debug)]
struct Shared {
    wavetables: Arc<dsp::WavetableBank>,
    tables: Arc<dsp::TableBank>,
    impulse: Arc<dsp::ConvolutionKernel>,
}

impl Shared {
    fn new(sample_rate: f64, impulse_taps: usize) -> Result<Self, OutOfMemory> {
        let mut kernel = dsp::ConvolutionKernel::with_capacity(impulse_taps)?;
        let (mut left, mut right) = (zeros(impulse_taps)?, zeros(impulse_taps)?);
        dsp::make_default_impulse(&mut left, &mut right, sample_rate);
        kernel.build(&left, Some(&right), sample_rate, sample_rate);
        Ok(Self {
            wavetables: Arc::new(dsp::WavetableBank::new(sample_rate)?),
            tables: Arc::new(dsp::TableBank::new(sample_rate)?),
            impulse: Arc::new(kernel),
        })
    }
}

/// What an engine's inner worlds take from it. Holding this, one can be made while the engine runs
/// on another thread.
#[derive(Clone, Debug)]
pub struct Inheritance {
    shared: Shared,
    poly_voices: usize,
}

/// Which way the chains that changed are fading (SPEC-CONNECTIONS-PROXIMITY R5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fade {
    Idle,
    Out,
    In,
}

pub struct Engine {
    sample_rate: i32,
    seed: u64,
    inner: bool,
    use_compressor: bool,
    host_input: bool,
    /// Per source with a polyphonic controller.
    poly_voices: usize,
    /// Per-sample one-pole step of about 5 ms.
    gain_glide: f64,
    listen_decay: f64,
    shared: Shared,

    commands: Receiver<Command>,
    rng: Pcg32,
    sample: i64,
    tick: u32,
    /// The tick grid restarts at the DAW transport's start: this tick fell on this sample.
    grid_sample: i64,
    grid_tick: u32,
    tempo: f64,
    /// In quarter notes, at the current tick.
    beat: f64,
    world_power: bool,
    master_gain: f64,
    safety_limit_on: bool,
    /// Set while an Arpeggiator's own step re-arranges its source.
    arp_stepping: bool,
    outside_keys: OutsideKeys,

    blocks: Box<[Block]>,
    /// Alive slots by creation, which is also draw and hit order.
    order: Vec<u16>,
    graph: ConnectionGraph,
    chains: Box<Chains>,
    /// What the audio follows; it lags `chains` by the rewiring fade.
    audio_chains: Box<Chains>,
    fade: Fade,
    fade_position: i32,
    fade_length: i32,
    routing_dirty: bool,
    fading_chains: BlockSet,

    particles: Vec<Particle>,
    /// This tick's, by creation.
    obstacles: Vec<Obstacle>,
    caught: Vec<u16>,
    splits: Vec<Split>,
    rays: Vec<Ray>,
    beams: Vec<Beam>,
    events: Vec<Event>,
    dropped_events: u64,
    pair_ages: Vec<(u32, u16, u16)>,

    reverb_pool: DelayPool,
    delay_pool: DelayPool,
    chorus_pool: DelayPool,
    pitch_pool: DelayPool,
    convolver_places: Places,
    convolvers: Vec<dsp::Convolver>,
    user_impulses: Vec<dsp::ConvolutionKernel>,
    compressor_places: Places,
    compressors: Vec<dsp::Compressor>,
    listener_places: Places,
    listener_mix: Vec<Box<[f32; MAX_SEGMENT]>>,
    stage_places: Places,
    stages: [Option<StageLink>; MAX_STAGES],
    stage_notes: [StageNotes; MAX_STAGES],
    stage_output: Vec<Stereo>,

    input: Stereo,
    has_input: bool,
    chain: Stereo,
    chain_host: Stereo,
    chain_stage: Stereo,
    mix: Stereo,
    direct: Stereo,
    detune: Box<[f64; MAX_SEGMENT]>,
    compressor: dsp::Compressor,
    safety_limit: dsp::SafetyLimit,
}

impl Engine {
    pub fn new(config: &EngineConfig) -> Result<(Box<Self>, CommandSender), OutOfMemory> {
        Self::standalone(config, false)
    }

    /// An inner world made before the engine it will be attached to, with tables of its own.
    pub fn orphan(config: &EngineConfig) -> Result<(Box<Self>, CommandSender), OutOfMemory> {
        Self::standalone(config, true)
    }

    fn standalone(
        config: &EngineConfig,
        inner: bool,
    ) -> Result<(Box<Self>, CommandSender), OutOfMemory> {
        let sample_rate = f64::from(config.sample_rate);
        let taps = (MAX_IMPULSE_SECONDS * sample_rate) as usize;
        let poly_voices = 1 + config.polyphony.clamp(1, MAX_POLYPHONY) as usize;
        Self::build(config, Shared::new(sample_rate, taps)?, poly_voices, inner)
    }

    /// A Stage block's inner world (SCOPE-0006), to attach to the engine it inherits from: no
    /// master stage, a quarter of the effect pools, no Stages of its own.
    pub fn inner(
        inherited: &Inheritance,
        config: &EngineConfig,
    ) -> Result<(Box<Self>, CommandSender), OutOfMemory> {
        Self::build(config, inherited.shared.clone(), inherited.poly_voices, true)
    }

    pub fn inheritance(&self) -> Inheritance {
        Inheritance { shared: self.shared.clone(), poly_voices: self.poly_voices }
    }

    fn build(
        config: &EngineConfig,
        shared: Shared,
        poly_voices: usize,
        inner: bool,
    ) -> Result<(Box<Self>, CommandSender), OutOfMemory> {
        let sample_rate = f64::from(config.sample_rate);
        let taps = (MAX_IMPULSE_SECONDS * sample_rate) as usize;
        let share = if inner { 4 } else { 1 };
        let convolvers = MAX_CONVOLVERS / share;
        let compressors = MAX_COMPRESSORS / share;
        let configured_compressor = || {
            let mut compressor = dsp::Compressor::new()?;
            compressor.configure(sample_rate);
            Ok(compressor)
        };
        let mut safety_limit = dsp::SafetyLimit::new()?;
        safety_limit.configure(sample_rate);
        let tail_parts = shared.impulse.max_tail_parts();
        let (sender, commands) = channel(COMMAND_QUEUE_CAPACITY)?;
        let engine = boxed(Self {
            sample_rate: config.sample_rate,
            seed: config.seed,
            inner,
            use_compressor: config.master_compressor && !inner,
            host_input: config.host_input,
            poly_voices,
            gain_glide: 1.0 - dmath::exp(-1.0 / (0.005 * sample_rate)),
            listen_decay: dmath::exp(-1.0 / (0.05 * sample_rate)),
            shared,
            commands,
            rng: Pcg32::seeded(config.seed),
            sample: 0,
            tick: 0,
            grid_sample: 0,
            grid_tick: 0,
            tempo: 120.0,
            beat: 0.0,
            world_power: true,
            master_gain: if inner { 1.0 } else { MASTER_GAIN },
            safety_limit_on: false,
            arp_stepping: false,
            outside_keys: OutsideKeys::default(),
            blocks: filled(Block::default(), MAX_BLOCKS)?.into(),
            order: room(MAX_BLOCKS)?,
            graph: ConnectionGraph::new()?,
            chains: boxed(Chains::default())?,
            audio_chains: boxed(Chains::default())?,
            fade: Fade::Idle,
            fade_position: 0,
            fade_length: (config.sample_rate / 200).max(1),
            routing_dirty: false,
            fading_chains: BlockSet::EMPTY,
            particles: room(MAX_PARTICLES)?,
            obstacles: room(MAX_BLOCKS)?,
            caught: room(MAX_PARTICLES)?,
            splits: room(particles::MAX_SPLITS)?,
            rays: room(MAX_BEAM_SEGMENTS)?,
            beams: room(MAX_BEAMS)?,
            events: room(EVENT_LOG_CAPACITY)?,
            dropped_events: 0,
            pair_ages: room(MAX_BLOCKS * 8)?,
            // The longest Freeverb comb; the longest delay; 16 ms and a quantum; a pitch window.
            reverb_pool: DelayPool::new(8, 0.0367 * sample_rate + 4.0, MAX_REVERBS / share)?,
            delay_pool: DelayPool::new(
                3,
                MAX_DELAY_SECONDS * sample_rate + 4.0,
                MAX_DELAYS / share,
            )?,
            chorus_pool: DelayPool::new(2, 0.0165 * sample_rate + 132.0, MAX_CHORUSES / share)?,
            pitch_pool: DelayPool::new(4, 0.1 * sample_rate + 4.0, MAX_PITCH_SHIFTERS / share)?,
            convolver_places: Places::new(convolvers)?,
            convolvers: each(convolvers, || dsp::Convolver::with_capacity(tail_parts))?,
            user_impulses: each(convolvers, || dsp::ConvolutionKernel::with_capacity(taps))?,
            compressor_places: Places::new(compressors)?,
            compressors: each(compressors, configured_compressor)?,
            listener_places: Places::new(MAX_LISTENERS)?,
            listener_mix: each(MAX_LISTENERS, || boxed([0.0; MAX_SEGMENT]))?,
            stage_places: Places::new(if inner { 0 } else { MAX_STAGES })?,
            stages: [None; MAX_STAGES],
            stage_notes: [StageNotes::default(); MAX_STAGES],
            stage_output: each(if inner { 0 } else { MAX_STAGES }, Stereo::new)?,
            input: Stereo::new()?,
            has_input: false,
            chain: Stereo::new()?,
            chain_host: Stereo::new()?,
            chain_stage: Stereo::new()?,
            mix: Stereo::new()?,
            direct: Stereo::new()?,
            detune: boxed([0.0; MAX_SEGMENT])?,
            compressor: configured_compressor()?,
            safety_limit,
        })?;
        Ok((engine, CommandSender(sender)))
    }

    /// Applies a command at once, after those already due (MIDI and host automation, on the audio
    /// thread, which must never be the queue's second producer).
    pub fn apply_now(&mut self, command: Command) {
        self.prime();
        self.apply(&command);
    }

    /// Applies the commands already due, so samples can be attached to a patch's blocks before the
    /// first `process`.
    pub fn prime(&mut self) {
        while let Some(command) = self.commands.pop_if(|next| next.at_sample <= self.sample) {
            self.apply(&command);
        }
    }

    fn rate(&self) -> f64 {
        f64::from(self.sample_rate)
    }

    fn tick_sample(&self, tick: u32) -> i64 {
        let ticks = i64::from(tick.wrapping_sub(self.grid_tick));
        self.grid_sample + ticks * i64::from(self.sample_rate) / i64::from(TICK_RATE)
    }
}
