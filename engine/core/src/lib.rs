//! The BlokDust engine (ARCHITECTURE-0002): it owns the patch, derives proximity connections, runs
//! the fixed-tick simulation and renders audio. No dependencies, no OS calls, and nothing on the
//! audio thread allocates, locks or blocks.
pub mod block;
pub mod block_set;
pub mod command;
mod command_queue;
pub mod config;
pub mod connections;
pub mod dmath;
pub mod dsp;
pub mod engine;
pub mod events;
#[rustfmt::skip]
pub mod generated;
pub mod geometry;
pub mod hash;
pub mod host_audio;
pub mod memory;
pub mod midi;
mod num;
pub mod preview;
pub mod rng;
mod sort;
pub mod stages;
pub mod test_signal;

pub use block::{Block, Particle, Voice};
pub use command::{Command, CommandKind, Expression};
pub use config::{BlockId, INVALID_BLOCK};
pub use engine::{CommandSender, Engine, EngineConfig, SampleBuffer};
pub use events::{Beam, Event, EventKind, Monitor, Playhead};
pub use generated::{BlockInfo, BlockKind, BlockType, param};
