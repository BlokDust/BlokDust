//! Flat C API for the WebAssembly build (ARCHITECTURE-0004): one module that instantiates in Node,
//! the main thread and an AudioWorkletGlobalScope with no imports.
//!
//! A `&mut Host` parameter is the pointer `bd_create` returned. Audio pointers come from `bd_alloc`
//! and stay the caller's to free, once nothing plays them.
#![allow(unsafe_code)]
mod memory;
mod preview;
mod samples;
mod snapshots;

use blokdust_engine::config::{BlockId, MAX_BEAMS, MAX_BLOCKS, MAX_PARTICLES};
use blokdust_engine::preview::{Arrival, Preview};
use blokdust_engine::stages::EngineTree;
use blokdust_engine::{BlockType, Command, CommandKind, EngineConfig, EventKind, test_signal};
use blokdust_engine::{Monitor, Playhead};

const MAX_FRAMES: usize = 4096;
/// Playheads or monitors read at once.
const MAX_READOUTS: usize = 64;

/// An engine and the buffers its caller reads and writes in place.
pub struct Host {
    tree: EngineTree,
    sample_rate: i32,
    left: Vec<f32>,
    right: Vec<f32>,
    input_left: Vec<f32>,
    input_right: Vec<f32>,
    particles: Vec<f32>,
    pairs: Vec<[u32; 2]>,
    powered: Vec<u32>,
    beams: Vec<f32>,
    playheads: [Playhead; MAX_READOUTS],
    playheads_out: Vec<f32>,
    monitors: [Monitor; MAX_READOUTS],
    monitors_out: Vec<f32>,
    /// The Stage block whose world snapshots show; 0 is the outer world.
    view: BlockId,
    preview: Preview,
    arrival: Arrival,
}

impl Host {
    fn new(sample_rate: i32, seed: u64) -> Self {
        Self {
            tree: EngineTree::new(EngineConfig { sample_rate, seed, ..EngineConfig::default() })
                .expect("memory"),
            sample_rate,
            left: vec![0.0; MAX_FRAMES],
            right: vec![0.0; MAX_FRAMES],
            input_left: vec![0.0; MAX_FRAMES],
            input_right: vec![0.0; MAX_FRAMES],
            particles: vec![0.0; MAX_PARTICLES * 3],
            pairs: vec![[0; 2]; MAX_BLOCKS * 8],
            powered: vec![0; MAX_BLOCKS],
            beams: vec![0.0; MAX_BEAMS * 4],
            playheads: [Playhead::default(); MAX_READOUTS],
            playheads_out: vec![0.0; MAX_READOUTS * 2],
            monitors: [Monitor::default(); MAX_READOUTS],
            monitors_out: vec![0.0; MAX_READOUTS * 5],
            view: 0,
            preview: Preview::default(),
            arrival: Arrival::default(),
        }
    }
}

fn frame_count(frames: i32) -> usize {
    usize::try_from(frames).unwrap_or(0).min(MAX_FRAMES)
}

/// A command from its flat parts, or none if its kind or block type is unknown.
#[derive(Clone, Copy)]
struct Parts {
    kind: i32,
    id: BlockId,
    block_type: i32,
    x: f64,
    y: f64,
    param: i32,
    value: f64,
    at_sample: f64,
}

impl Parts {
    fn command(self) -> Option<Command> {
        Some(Command {
            kind: CommandKind::from_index(self.kind)?,
            id: self.id,
            block_type: BlockType::from_index(self.block_type.into())?,
            x: self.x,
            y: self.y,
            param: self.param as u8,
            value: self.value,
            at_sample: self.at_sample as i64,
            outside: false,
        })
    }
}

/// What a WASI reactor's caller runs first; nothing here needs it.
#[unsafe(no_mangle)]
pub extern "C" fn _initialize() {}

#[unsafe(no_mangle)]
pub extern "C" fn bd_create(sample_rate: i32, seed_low: u32, seed_high: u32) -> Box<Host> {
    Box::new(Host::new(sample_rate, u64::from(seed_high) << 32 | u64::from(seed_low)))
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_destroy(host: Option<Box<Host>>) {
    drop(host);
}

/// Queues a command. 1, or 0 if the queue is full.
#[unsafe(no_mangle)]
pub extern "C" fn bd_push(
    host: &mut Host,
    kind: i32,
    id: u32,
    block_type: i32,
    x: f64,
    y: f64,
    param: i32,
    value: f64,
    at_sample: f64,
) -> i32 {
    let parts = Parts { kind, id, block_type, x, y, param, value, at_sample };
    parts.command().is_some_and(|command| host.tree.sender().push(command)).into()
}

/// Applies a command now, between process calls, as the plugin applies host MIDI.
#[unsafe(no_mangle)]
pub extern "C" fn bd_apply_now(
    host: &mut Host,
    kind: i32,
    id: u32,
    block_type: i32,
    x: f64,
    y: f64,
    param: i32,
    value: f64,
) {
    let parts = Parts { kind, id, block_type, x, y, param, value, at_sample: -1.0 };
    if let Some(command) = parts.command() {
        host.tree.root().apply_now(command);
    }
}

/// Queues a command for the world inside Stage block `stage`. 0 if there is no such block, or its
/// queue is full.
#[unsafe(no_mangle)]
pub extern "C" fn bd_push_stage(
    host: &mut Host,
    stage: u32,
    kind: i32,
    id: u32,
    block_type: i32,
    x: f64,
    y: f64,
    param: i32,
    value: f64,
    at_sample: f64,
) -> i32 {
    let parts = Parts { kind, id, block_type, x, y, param, value, at_sample };
    let Ok(Some((_, sender))) = host.tree.stage(stage) else { return 0 };
    parts.command().is_some_and(|command| sender.push(command)).into()
}

/// Which world the snapshots show: Stage block `stage`'s, or 0 for the outer one.
#[unsafe(no_mangle)]
pub extern "C" fn bd_view(host: &mut Host, stage: u32) {
    host.view = stage;
    if stage != 0 {
        // Without a world, `viewed` shows the outer one.
        let _ = host.tree.stage(stage);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_process(host: &mut Host, frames: i32) {
    let n = frame_count(frames);
    host.tree.root().process([&[], &[]], &mut host.left[..n], &mut host.right[..n]);
}

/// The same with the audio in `bd_input_left` and `bd_input_right`.
#[unsafe(no_mangle)]
pub extern "C" fn bd_process_input(host: &mut Host, frames: i32) {
    let n = frame_count(frames);
    let input = [&host.input_left[..n], &host.input_right[..n]];
    host.tree.root().process(input, &mut host.left[..n], &mut host.right[..n]);
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_input_left(host: &mut Host) -> *mut f32 {
    host.input_left.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_input_right(host: &mut Host) -> *mut f32 {
    host.input_right.as_mut_ptr()
}

/// The golden fixtures' input, so WASM hears exactly what the native CLI does.
#[unsafe(no_mangle)]
pub extern "C" fn bd_fill_test_sine(
    host: &mut Host,
    start_sample: f64,
    frames: i32,
    sample_rate: i32,
    frequency: f64,
    gain: f64,
) {
    let input = host.input_left.iter_mut().zip(&mut host.input_right).take(frame_count(frames));
    for (sample, (left, right)) in (start_sample as i64..).zip(input) {
        *left = test_signal::sine(sample, sample_rate, frequency, gain);
        *right = *left;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_left(host: &mut Host) -> *mut f32 {
    host.left.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_right(host: &mut Host) -> *mut f32 {
    host.right.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_max_frames() -> i32 {
    MAX_FRAMES as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_event_count(host: &mut Host) -> i32 {
    host.tree.root().events().len() as i32
}

/// Field 0 is an event's sample, 1 its tick, 2 its type, 3 its block, 4 its other block.
#[unsafe(no_mangle)]
pub extern "C" fn bd_event_field(host: &mut Host, index: i32, field: i32) -> f64 {
    let Some(event) = host.tree.root().events().get(index as usize) else { return 0.0 };
    match field {
        0 => event.sample as f64,
        1 => event.tick.into(),
        2 => (event.kind as u8).into(),
        3 => event.block.into(),
        _ => event.other.into(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_clear_events(host: &mut Host) {
    host.tree.root().clear_events();
}

const _: () = assert!(EventKind::Split as u8 == 11);
