//! The sample search's preview: one voice outside the patch. Hosts mix it into their output after
//! the Recorder's tap; offline renders never run it.
use crate::host_audio::StreamedAudio;
use crate::num::{max, min};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const MAX_SECONDS: f64 = 10.0;
const FADE_SECONDS: f64 = 0.005;

/// How much of a preview's audio has been written, shared between the thread that decodes it and
/// the audio thread.
#[repr(C)]
#[derive(Debug, Default)]
pub struct Arrival {
    pub ready: AtomicU32,
    pub complete: AtomicBool,
}

impl Arrival {
    pub fn arrived(&self) -> Arrived {
        arrived(&self.ready, &self.complete)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    pub frames: u32,
    pub complete: bool,
}

pub fn arrived(ready: &AtomicU32, complete: &AtomicBool) -> Arrived {
    read_in_order(|| complete.load(Ordering::Acquire), || ready.load(Ordering::Acquire))
}

/// `complete` first: a host publishing its last frames in between is seen as unfinished, never as
/// complete with those frames missing.
fn read_in_order(complete: impl FnOnce() -> bool, frames: impl FnOnce() -> u32) -> Arrived {
    let complete = complete();
    Arrived { frames: frames(), complete }
}

/// Audio the host is writing. Frames below `Arrival::ready` must not change.
#[derive(Clone, Copy, Debug)]
pub struct PreviewSource {
    pub left: StreamedAudio,
    /// None for mono.
    pub right: Option<StreamedAudio>,
    pub capacity: u32,
    pub sample_rate: f64,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewState {
    #[default]
    Idle,
    Waiting,
    Playing,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Preview {
    source: Option<PreviewSource>,
    state: PreviewState,
    position: f64,
    fade_in: f64,
    last: [f32; 2],
    tail: [f32; 2],
    tail_level: f64,
}

impl Preview {
    /// Plays `source` from its start, or stops. The old one fades from its last output without
    /// reading its source, so the host may free that once this returns.
    pub fn play(&mut self, source: Option<PreviewSource>) {
        self.release();
        self.state = if source.is_some() { PreviewState::Waiting } else { PreviewState::Idle };
        self.source = source;
        self.position = 0.0;
        self.fade_in = 0.0;
    }

    pub fn state(&self) -> PreviewState {
        self.state
    }

    /// How far into the sound it has played.
    pub fn seconds(&self) -> f64 {
        match self.source {
            Some(source) if source.sample_rate > 0.0 => self.position / source.sample_rate,
            _ => 0.0,
        }
    }

    fn release(&mut self) {
        for (tail, last) in self.tail.iter_mut().zip(self.last) {
            *tail = (f64::from(last) + f64::from(*tail) * self.tail_level) as f32;
        }
        self.tail_level = 1.0;
        self.last = [0.0; 2];
    }

    /// Adds the preview × `gain` to the output.
    pub fn mix(
        &mut self,
        arrived: Arrived,
        left: &mut [f32],
        right: &mut [f32],
        output_rate: f64,
        gain: f64,
    ) {
        let fade_step = 1.0 / max(1.0, FADE_SECONDS * output_rate);
        let (usable, complete) = self.source.map_or((0, false), |source| {
            let longest = (MAX_SECONDS * source.sample_rate).floor();
            let cap = min(f64::from(source.capacity), longest) as u32;
            let usable = arrived.frames.min(cap);
            (usable, usable >= cap || arrived.complete)
        });
        for (l, r) in left.iter_mut().zip(right) {
            let mut out = [0.0; 2];
            if let Some(source) = self.source {
                let at = self.position as u32;
                if at.wrapping_add(1) < usable || (complete && at < usable) {
                    self.fade_in = min(1.0, self.fade_in + fade_step);
                    out = self.read(&source, at, usable, gain * self.fade_in);
                    self.last = out.map(|x| x as f32);
                    self.position += source.sample_rate / output_rate;
                    self.state = PreviewState::Playing;
                } else if complete {
                    self.release();
                    self.source = None;
                    self.state = PreviewState::Idle;
                } else if self.state == PreviewState::Playing {
                    self.release();
                    self.fade_in = 0.0;
                    self.state = PreviewState::Waiting;
                }
            }
            if self.tail_level > 0.0 {
                for (out, tail) in out.iter_mut().zip(self.tail) {
                    *out += f64::from(tail) * self.tail_level;
                }
                self.tail_level = max(0.0, self.tail_level - fade_step);
            }
            *l += out[0] as f32;
            *r += out[1] as f32;
        }
    }

    fn read(&self, source: &PreviewSource, at: u32, usable: u32, level: f64) -> [f64; 2] {
        let fraction = self.position - f64::from(at);
        let next = (at + 1).min(usable - 1);
        [source.left, source.right.unwrap_or(source.left)].map(|channel| {
            let written = channel.written(usable as usize);
            let (a, b) = (written[at as usize], written[next as usize]);
            (f64::from(a) + f64::from(b - a) * fraction) * level
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Arrived, read_in_order};
    use std::cell::Cell;

    /// SPEC-SHARING-BACKEND R15a: a preview finishing between two reads keeps its last frames.
    #[test]
    fn a_complete_preview_is_never_missing_frames() {
        let finished = Cell::new(false);
        let read_then_finish = || finished.replace(true);
        let frames = || if read_then_finish() { 200 } else { 100 };
        let between = read_in_order(read_then_finish, frames);
        assert_eq!(between, Arrived { frames: 200, complete: false });
    }
}
