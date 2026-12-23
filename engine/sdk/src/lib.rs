//! The engine SDK's C ABI (ARCHITECTURE-0005): `include/blokdust.h` is its contract.
#![allow(unsafe_code)]
mod held_midi;
mod instrument;

use blokdust_engine::config::{DEFAULT_POLYPHONY, MAX_POLYPHONY};
pub use instrument::Instrument;
use instrument::LoadError;
use std::ffi::{c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::slice;

const OK: c_int = 0;
const ERROR_ARGUMENT: c_int = -1;
const ERROR_PATCH: c_int = -2;
const ERROR_MEMORY: c_int = -3;
const MAX_SAMPLE_RATE: u32 = 384_000;

#[repr(C)]
pub struct Config {
    struct_size: u32,
    sample_rate: u32,
    max_block: u32,
    polyphony: u32,
}

/// One MIDI 1.0 channel message, at a frame of the process call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MidiEvent {
    pub offset: u32,
    pub data: [u8; 3],
    pub size: u8,
}

fn version_part(part: &str) -> u32 {
    part.parse().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_version() -> u32 {
    let mut parts = env!("BLOKDUST_VERSION").split('.').map(version_part);
    let mut next = || parts.next().unwrap_or(0);
    next() << 16 | next() << 8 | next()
}

/// # Safety
/// `config` is null or points to as many bytes as its `struct_size` says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_instrument_create(config: *const Config) -> Option<Box<Instrument>> {
    if config.is_null() {
        return None;
    }
    // SAFETY: `struct_size` comes first, and an older caller's config has at least that.
    let size = unsafe { (*config).struct_size };
    if (size as usize) < size_of::<Config>() {
        return None;
    }
    // SAFETY: the caller's config is at least as long as this one.
    let &Config { sample_rate, max_block, polyphony, .. } = unsafe { &*config };
    if !(1..=MAX_SAMPLE_RATE).contains(&sample_rate) || max_block == 0 {
        return None;
    }
    let polyphony =
        if polyphony == 0 { DEFAULT_POLYPHONY } else { polyphony.min(MAX_POLYPHONY as u32) as i32 };
    let make = || Instrument::new(sample_rate as i32, max_block as usize, polyphony);
    catch_unwind(make).ok()?.ok()
}

/// # Safety
/// `json` holds `json_size` bytes; `error` is null or holds `error_size`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_instrument_load(
    instrument: Option<&Instrument>,
    json: *const u8,
    json_size: usize,
    error: *mut c_char,
    error_size: usize,
) -> c_int {
    let (status, reason) = match instrument {
        Some(instrument) if !json.is_null() => {
            // SAFETY: this function's own contract.
            let json = unsafe { slice::from_raw_parts(json, json_size) };
            match catch_unwind(AssertUnwindSafe(|| instrument.load(json))) {
                Ok(Ok(dropped)) => (OK, dropped.join("\n")),
                Ok(Err(LoadError::Patch(reason))) => (ERROR_PATCH, reason),
                Ok(Err(LoadError::Memory)) => (ERROR_MEMORY, "out of memory".into()),
                Err(_) => (ERROR_PATCH, "the patch could not be read".into()),
            }
        }
        _ => (ERROR_ARGUMENT, "no instrument or no patch".into()),
    };
    if !error.is_null() && error_size > 0 {
        let length = reason.len().min(error_size - 1);
        // SAFETY: `length` and the final zero fit in `error_size`.
        unsafe {
            error.cast::<u8>().copy_from_nonoverlapping(reason.as_ptr(), length);
            error.add(length).write(0);
        }
    }
    status
}

/// # Safety
/// `events` holds `event_count` events; `left` and `right` each hold `frames` floats and do not
/// overlap. One call at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_instrument_process(
    instrument: Option<&Instrument>,
    events: *const MidiEvent,
    event_count: u32,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
) {
    let Some(instrument) = instrument else { return };
    if left.is_null() || right.is_null() {
        return;
    }
    let events = if events.is_null() || event_count == 0 {
        &[]
    } else {
        // SAFETY: this function's own contract.
        unsafe { slice::from_raw_parts(events, event_count as usize) }
    };
    // SAFETY: this function's own contract.
    let (left, right) = unsafe {
        (
            slice::from_raw_parts_mut(left, frames as usize),
            slice::from_raw_parts_mut(right, frames as usize),
        )
    };
    // SAFETY: the caller runs one process at a time.
    let player = unsafe { instrument.player() };
    let played = catch_unwind(AssertUnwindSafe(|| player.process(instrument, events, left, right)));
    if played.is_err() {
        left.fill(0.0);
        right.fill(0.0);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_instrument_all_notes_off(instrument: Option<&Instrument>) {
    if let Some(instrument) = instrument {
        instrument.request_all_notes_off();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_instrument_destroy(instrument: Option<Box<Instrument>>) {
    drop(instrument);
}
