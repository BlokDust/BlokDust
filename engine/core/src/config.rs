//! Engine-wide constants. See docs/specs/domains/simulation/power-and-particles.md.

pub type BlockId = u32;
pub const INVALID_BLOCK: BlockId = 0;

/// Simulation ticks per second (SIMULATION-0001).
pub const TICK_RATE: i32 = 240;
/// v1 per-frame quantities are converted at this reference (SIMULATION-0003).
pub const V1_FRAME_RATE: i32 = 60;
pub const TICKS_PER_V1_FRAME: i32 = TICK_RATE / V1_FRAME_RATE;
pub const V1_UNITS_PER_GRID: f64 = 15.0;
/// v1 Config.PulseLength.
pub const PULSE_SECONDS: f64 = 0.15;
pub const PULSE_TICKS: i32 = 36;
const _: () = assert!(PULSE_TICKS == (PULSE_SECONDS * TICK_RATE as f64 + 0.5) as i32);

pub const MAX_BLOCKS: usize = 512;
pub const MAX_PARTICLES: usize = 4096;
pub const MAX_PULSES_PER_BLOCK: usize = 64;
/// A Pulse's hits waiting out its Delay (R2b); more are dropped.
pub const MAX_PULSE_DELAYS: usize = 16;
pub const COMMAND_QUEUE_CAPACITY: usize = 1024;
pub const EVENT_LOG_CAPACITY: usize = 1 << 16;
/// The most samples rendered between tick boundaries in one pass.
pub const MAX_SEGMENT: usize = 1024;

// Effects with long memory are pooled at construction; beyond these an effect is bypassed.
pub const MAX_REVERBS: usize = 32;
pub const MAX_DELAYS: usize = 16;
/// A synced Stereo Delay's longest time (v1's own is ≤ 0.5 s).
pub const MAX_DELAY_SECONDS: f64 = 1.0;
pub const MAX_CHORUSES: usize = 32;
pub const MAX_PITCH_SHIFTERS: usize = 16;
pub const MAX_LISTENERS: usize = 8;
pub const MAX_COMPRESSORS: usize = 16;
pub const MAX_CONVOLVERS: usize = 4;
/// Longer impulse responses are truncated.
pub const MAX_IMPULSE_SECONDS: f64 = 2.5;

// Lasers through Prisms (SIMULATION-0006).
pub const MAX_PRISM_DEPTH: usize = 8;
pub const MAX_BEAM_SEGMENTS: usize = 64;
pub const MAX_BEAMS: usize = 1024;
/// Stage blocks with an inner world attached.
pub const MAX_STAGES: usize = 8;

/// v1's master fade-in stops at -12 dB, after the compressor; Tone r6 dB is 2^(dB/6).
pub const MASTER_GAIN: f64 = 0.25;
/// Every v1 source feeds its chain through Tone.Mono at -10 dB: 2^(-10/6).
pub const SOURCE_GAIN: f64 = 0.31498026247371826;

/// Voices a polyphonic controller adds to a source (v1 Config.PolyphonicVoices).
pub const DEFAULT_POLYPHONY: i32 = 8;
pub const MAX_POLYPHONY: i32 = 15;
pub const VOICES: usize = 1 + MAX_POLYPHONY as usize;
