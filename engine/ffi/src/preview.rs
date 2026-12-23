use crate::guard;
use blokdust_engine::host_audio::StreamedAudio;
use blokdust_engine::preview::{Arrival, Preview, PreviewSource};
use blokdust_engine::test_signal;
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[unsafe(no_mangle)]
pub extern "C" fn bde_preview_create() -> Box<Preview> {
    Box::default()
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_preview_destroy(preview: Option<Box<Preview>>) {
    drop(preview);
}

/// # Safety
/// Each channel is null or holds `capacity` frames until another `play`, and those counted by the
/// `ready` given to `mix` no longer change; no left channel stops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_preview_play(
    preview: &mut Preview,
    left: *const f32,
    right: *const f32,
    capacity: u32,
    sample_rate: f64,
) {
    // SAFETY: this function's own contract.
    let [left, right] =
        [left, right].map(|channel| unsafe { StreamedAudio::new(channel, capacity as usize) });
    let source = left.map(|left| PreviewSource { left, right, capacity, sample_rate });
    preview.play(source);
}

/// # Safety
/// `ready` and `complete` are the playing source's, or null; the outputs hold `frames` and do not
/// overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_preview_mix(
    preview: &mut Preview,
    ready: Option<&AtomicU32>,
    complete: Option<&AtomicBool>,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
    output_rate: f64,
    gain: f64,
) {
    if frames == 0 {
        return;
    }
    let arrival = Arrival::default();
    if let (Some(ready), Some(complete)) = (ready, complete) {
        // `complete` first, as in `Arrival::arrived`.
        let complete = complete.load(Ordering::Acquire);
        arrival.ready.store(ready.load(Ordering::Acquire), Ordering::Relaxed);
        arrival.complete.store(complete, Ordering::Relaxed);
    }
    // SAFETY: this function's own contract.
    let (left, right) = unsafe {
        (
            slice::from_raw_parts_mut(left, frames as usize),
            slice::from_raw_parts_mut(right, frames as usize),
        )
    };
    guard((), || preview.mix(&arrival, left, right, output_rate, gain));
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_preview_state(preview: &Preview) -> u8 {
    preview.state() as u8
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_preview_seconds(preview: &Preview) -> f64 {
    preview.seconds()
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_test_sine(sample: i64, sample_rate: i32, frequency: f64, gain: f64) -> f32 {
    test_signal::sine(sample, sample_rate, frequency, gain)
}
