//! Samples for the blocks that play them, and the pictures of built-in sounds.
use crate::Host;
use blokdust_engine::host_audio::HostAudio;
use blokdust_engine::{Engine, SampleBuffer, dsp};

/// # Safety
/// As `HostAudio::new`, for both channels.
unsafe fn attach(
    engine: &mut Engine,
    id: u32,
    channels: [*const f32; 2],
    frames: u32,
    sample_rate: f64,
) -> i32 {
    // SAFETY: passed on to this function's caller.
    let [left, right] = channels.map(|channel| unsafe { HostAudio::new(channel, frames as usize) });
    engine.attach_sample(id, &SampleBuffer { left, right, sample_rate }).into()
}

/// A null `right` is mono; no frames detaches.
/// # Safety
/// The channels hold `frames` frames, unchanged until the block's sample is replaced or detached, or
/// the block is gone.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_attach_sample(
    host: &mut Host,
    id: u32,
    left: *const f32,
    right: *const f32,
    frames: u32,
    sample_rate: f64,
) -> i32 {
    // SAFETY: this function's own contract.
    unsafe { attach(host.tree.root(), id, [left, right], frames, sample_rate) }
}

/// The same for a block inside Stage block `stage`.
/// # Safety
/// As `bd_attach_sample`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_attach_sample_stage(
    host: &mut Host,
    stage: u32,
    id: u32,
    left: *const f32,
    right: *const f32,
    frames: u32,
    sample_rate: f64,
) -> i32 {
    let Some((inner, _)) = host.tree.stage(stage) else { return 0 };
    inner.prime();
    // SAFETY: this function's own contract.
    unsafe { attach(inner, id, [left, right], frames, sample_rate) }
}

/// The Convolver's built-in impulse response, for its panel's waveform.
/// # Safety
/// Both channels hold `frames` frames.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_default_impulse(
    left: *mut f32,
    right: *mut f32,
    frames: u32,
    sample_rate: i32,
) {
    // SAFETY: this function's own contract; `bd_alloc` never hands out overlapping buffers.
    let [left, right] = [left, right]
        .map(|channel| unsafe { std::slice::from_raw_parts_mut(channel, frames as usize) });
    dsp::make_default_impulse(left, right, sample_rate.into());
}

/// `points` of a Wavetable's frame at `position`, over `cycles` table cycles, for its panel.
/// # Safety
/// `out` holds `points` floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_table_picture(
    out: *mut f32,
    table: i32,
    position: f64,
    points: u32,
    cycles: f64,
) {
    let picture = dsp::TableBank::picture(table, position, points as usize, cycles);
    // SAFETY: this function's own contract.
    let out = unsafe { std::slice::from_raw_parts_mut(out, points as usize) };
    for (out, x) in out.iter_mut().zip(picture) {
        *out = x;
    }
}

/// How many note cycles one of the table's cycles holds.
#[unsafe(no_mangle)]
pub extern "C" fn bd_table_period(table: i32) -> i32 {
    dsp::TableBank::period(table)
}
