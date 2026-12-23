use crate::guard;
use crate::layout::{RawBlock, RawCommand, SIZES};
use blokdust_engine::config::{BlockId, MAX_BLOCKS, MAX_SEGMENT};
use blokdust_engine::engine::{Inheritance, map_automation};
use blokdust_engine::host_audio::HostAudio;
use blokdust_engine::memory;
use blokdust_engine::stages::StageLink;
use blokdust_engine::{
    Beam, BlockType, CommandSender, Engine, EngineConfig, Event, Monitor, Particle, Playhead,
    SampleBuffer,
};
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::slice;

/// The host uses the sender on one thread and the engine on another, never either on two at once.
/// Any thread may use the inheritance.
pub struct NativeEngine {
    /// Owned. Not a Box: a Stage in another engine holds this pointer too.
    engine: NonNull<Engine>,
    sender: UnsafeCell<CommandSender>,
    inheritance: Inheritance,
}

impl Drop for NativeEngine {
    fn drop(&mut self) {
        // SAFETY: leaked in `new` and freed only here; the host has detached it.
        drop(unsafe { Box::from_raw(self.engine.as_ptr()) });
    }
}

impl NativeEngine {
    fn new((engine, sender): (Box<Engine>, CommandSender)) -> Self {
        let inheritance = engine.inheritance();
        let engine = NonNull::from(Box::leak(engine));
        Self { engine, sender: UnsafeCell::new(sender), inheritance }
    }

    /// # Safety
    /// Only from the thread that runs the engine, and with no other use of it alive.
    #[expect(clippy::mut_from_ref, reason = "native.h gives the engine to one thread")]
    pub unsafe fn engine(&self) -> &mut Engine {
        // SAFETY: this function's own contract.
        unsafe { &mut *self.engine.as_ptr() }
    }
}

#[repr(C)]
pub struct Config {
    pub sample_rate: i32,
    pub polyphony: i32,
    pub seed: u64,
    pub master_compressor: bool,
    pub host_input: bool,
    pub child: bool,
}

/// # Safety
/// `out` holds as many sizes as `SIZES`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_layouts(out: *mut usize) {
    // SAFETY: this function's own contract.
    unsafe { out.copy_from_nonoverlapping(SIZES.as_ptr(), SIZES.len()) };
}

/// None when memory runs out. `parent` may be running on another thread.
#[unsafe(no_mangle)]
pub extern "C" fn bde_create(
    config: &Config,
    parent: Option<&NativeEngine>,
) -> Option<Box<NativeEngine>> {
    let options = EngineConfig {
        sample_rate: config.sample_rate,
        seed: config.seed,
        master_compressor: config.master_compressor,
        host_input: config.host_input,
        polyphony: config.polyphony,
    };
    guard(None, || {
        let made = match parent {
            Some(parent) if config.child => Engine::inner(&parent.inheritance, &options),
            _ if config.child => Engine::orphan(&options),
            _ => Engine::new(&options),
        };
        memory::boxed(NativeEngine::new(made.ok()?)).ok()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_destroy(engine: Option<Box<NativeEngine>>) {
    drop(engine);
}

/// # Safety
/// One thread at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_push(engine: &NativeEngine, command: &RawCommand) -> bool {
    // SAFETY: this function's own contract: no other use of the sender is alive.
    let sender = unsafe { &mut *engine.sender.get() };
    command.command().is_some_and(|command| sender.push(command))
}

/// Declares functions the audio thread calls: one use of the engine at a time.
macro_rules! audio_thread {
    ($($(#[$doc:meta])* fn $name:ident($engine:ident $(, $arg:ident: $type:ty)*)
        $(-> $result:ty = $otherwise:expr)?; $body:block)*) => {$(
        $(#[$doc])*
        /// # Safety
        /// The engine is in no other use, and the pointers are as native.h says.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($engine: &NativeEngine $(, $arg: $type)*) $(-> $result)? {
            // SAFETY: this function's own contract.
            let $engine = unsafe { $engine.engine() };
            guard(audio_thread!(@otherwise $($otherwise)?), || $body)
        }
    )*};
    (@otherwise) => { () };
    (@otherwise $otherwise:expr) => { $otherwise };
}

/// # Safety
/// `out` holds a count.
unsafe fn lend<T>(items: &[T], out: *mut usize) -> *const T {
    // SAFETY: this function's own contract.
    unsafe { out.write(items.len()) };
    items.as_ptr()
}

/// # Safety
/// `out` holds `max` items if that is more than 0.
unsafe fn places<'a, T>(out: *mut T, max: i32) -> &'a mut [T] {
    match usize::try_from(max) {
        // SAFETY: this function's own contract.
        Ok(max) if max > 0 => unsafe { slice::from_raw_parts_mut(out, max) },
        _ => &mut [],
    }
}

audio_thread! {
    fn bde_apply_now(engine, command: &RawCommand); {
        if let Some(command) = command.command() {
            engine.apply_now(command);
        }
    }

    fn bde_prime(engine); {
        engine.prime();
    }

    fn bde_attach_sample(
        engine, id: BlockId, left: *const f32, right: *const f32, frames: u32, sample_rate: f64
    ) -> bool = false; {
        // SAFETY: the host keeps the samples until they are detached or replaced.
        let [left, right] =
            [left, right].map(|channel| unsafe { HostAudio::new(channel, frames as usize) });
        engine.attach_sample(id, &SampleBuffer { left, right, sample_rate })
    }

    fn bde_attach_stage(engine, id: BlockId, inner: Option<&NativeEngine>) -> bool = false; {
        // SAFETY: the host keeps the inner engine while it is attached, and only edits it then
        // with the outer one held.
        let link = inner.map(|inner| unsafe { StageLink::new(inner.engine) });
        engine.attach_stage(id, link)
    }

    fn bde_stage(engine, id: BlockId) -> *const c_void = std::ptr::null(); {
        engine.stage(id).map_or(std::ptr::null(), |link| link.address().cast_const().cast())
    }

    fn bde_sample_clock(engine) -> i64 = 0; { engine.sample_clock() }
    fn bde_tick_count(engine) -> u32 = 0; { engine.tick_count() }
    fn bde_master_gain(engine) -> f64 = 0.0; { engine.master_gain() }
    fn bde_dropped_events(engine) -> u64 = 0; { engine.dropped_events() }
    fn bde_clear_events(engine); { engine.clear_events(); }

    fn bde_particles(engine, count: *mut usize) -> *const Particle = std::ptr::null(); {
        // SAFETY: native.h's contract.
        unsafe { lend(engine.particles(), count) }
    }

    fn bde_beams(engine, count: *mut usize) -> *const Beam = std::ptr::null(); {
        // SAFETY: native.h's contract.
        unsafe { lend(engine.beams(), count) }
    }

    fn bde_events(engine, count: *mut usize) -> *const Event = std::ptr::null(); {
        // SAFETY: native.h's contract.
        unsafe { lend(engine.events(), count) }
    }

    fn bde_blocks(engine, out: *mut RawBlock); {
        // SAFETY: native.h's contract.
        let out = unsafe { slice::from_raw_parts_mut(out, MAX_BLOCKS) };
        for (out, block) in out.iter_mut().zip(engine.blocks()) {
            if block.alive {
                *out = RawBlock::of(block);
            } else {
                out.alive = false;
            }
        }
    }

    fn bde_slot(engine, id: BlockId) -> i32 = -1; {
        engine.slot_of(id).map_or(-1, |slot| slot as i32)
    }

    fn bde_connected(engine, a: BlockId, b: BlockId) -> bool = false; { engine.connected(a, b) }

    fn bde_connections(engine, pairs: *mut [u32; 2], max: i32) -> i32 = 0; {
        // SAFETY: native.h's contract.
        engine.connections(unsafe { places(pairs, max) }) as i32
    }

    fn bde_playheads(engine, out: *mut Playhead, max: i32) -> i32 = 0; {
        // SAFETY: native.h's contract.
        engine.playheads(unsafe { places(out, max) }) as i32
    }

    fn bde_monitors(engine, out: *mut Monitor, max: i32) -> i32 = 0; {
        // SAFETY: native.h's contract.
        engine.monitors(unsafe { places(out, max) }) as i32
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_identity(engine: &NativeEngine) -> *const c_void {
    engine.engine.as_ptr().cast_const().cast()
}

/// # Safety
/// The engine is in no other use. Each input is null or, as the outputs, holds `frames`; an input
/// may be an output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_process(
    engine: &NativeEngine,
    in_left: *const f32,
    in_right: *const f32,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
) {
    let frames = frames as usize;
    if frames == 0 {
        return;
    }
    // SAFETY: this function's own contract.
    let engine = unsafe { engine.engine() };
    let has = [in_left, in_right].map(|channel| !channel.is_null());
    let mut input = [[0.0f32; MAX_SEGMENT]; 2];
    for done in (0..frames).step_by(MAX_SEGMENT) {
        let n = MAX_SEGMENT.min(frames - done);
        for ((copy, from), has) in input.iter_mut().zip([in_left, in_right]).zip(has) {
            if has {
                // SAFETY: `done + n` is within the caller's `frames`. Copied before an output that
                // may be the same memory is borrowed.
                unsafe { copy.as_mut_ptr().copy_from_nonoverlapping(from.add(done), n) };
            }
        }
        let [a, b] = &input;
        let input = [if has[0] { &a[..n] } else { &[] }, if has[1] { &b[..n] } else { &[] }];
        // SAFETY: within `frames`, and the two outputs are different buffers.
        let (left, right) = unsafe {
            (
                slice::from_raw_parts_mut(left.add(done), n),
                slice::from_raw_parts_mut(right.add(done), n),
            )
        };
        if !guard(false, || {
            engine.process(input, left, right);
            true
        }) {
            left.fill(0.0);
            right.fill(0.0);
        }
    }
}

/// # Safety
/// `out` holds a value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_map_automation(
    block_type: u16,
    param: u8,
    value: f64,
    out: *mut f64,
) -> bool {
    let mapped = BlockType::from_index(block_type.into())
        .and_then(|block_type| map_automation(block_type, param.into(), value));
    if let Some(mapped) = mapped {
        // SAFETY: this function's own contract.
        unsafe { out.write(mapped) };
    }
    mapped.is_some()
}
