//! The sample search's preview: the host writes decoded audio in as it arrives, and marks how much
//! is ready.
use crate::{Host, frame_count};
use blokdust_engine::host_audio::StreamedAudio;
use blokdust_engine::preview::PreviewSource;
use std::sync::atomic::Ordering;

/// # Safety
/// Both channels hold `capacity` frames until another preview plays or this one stops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_preview_play(
    host: &mut Host,
    left: *const f32,
    right: *const f32,
    capacity: u32,
    sample_rate: f64,
) {
    host.preview.play(None);
    host.arrival.ready.store(0, Ordering::SeqCst);
    host.arrival.complete.store(false, Ordering::SeqCst);
    // SAFETY: the caller keeps `capacity` frames valid, and writes only those not yet ready.
    let [left, right] =
        [left, right].map(|channel| unsafe { StreamedAudio::new(channel, capacity as usize) });
    let source = left.map(|left| PreviewSource { left, right, capacity, sample_rate });
    host.preview.play(source);
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_preview_ready(host: &mut Host, frames: u32, complete: i32) {
    host.arrival.ready.store(frames, Ordering::SeqCst);
    host.arrival.complete.store(complete != 0, Ordering::SeqCst);
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_preview_stop(host: &mut Host) {
    host.preview.play(None);
}

/// Adds the preview to the last `bd_process` output, at the master volume.
#[unsafe(no_mangle)]
pub extern "C" fn bd_preview_mix(host: &mut Host, frames: i32) {
    let n = frame_count(frames);
    let (rate, gain) = (host.sample_rate.into(), host.tree.root().master_gain());
    let (left, right) = (&mut host.left[..n], &mut host.right[..n]);
    host.preview.mix(host.arrival.arrived(), left, right, rate, gain);
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_preview_state(host: &mut Host) -> i32 {
    host.preview.state() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_preview_seconds(host: &mut Host) -> f64 {
    host.preview.seconds()
}
