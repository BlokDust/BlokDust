//! Decoded audio the host owns and lends to the engine. The engine cannot hold it safely itself:
//! freeing it would be a deallocation on the audio thread.
#![allow(unsafe_code)]

/// One channel of borrowed samples, without a lifetime.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostAudio(Option<(std::ptr::NonNull<f32>, usize)>);

// SAFETY: it only ever reads, and `new` makes the host promise the samples stay put and unwritten.
unsafe impl Send for HostAudio {}
// SAFETY: as for Send.
unsafe impl Sync for HostAudio {}

impl HostAudio {
    pub const EMPTY: Self = Self(None);

    /// # Safety
    /// `samples` must stay valid, and any part of it that is read must not change, until nothing
    /// holds this value: for a block, until its sample is detached or replaced, or the block or the
    /// engine is gone.
    pub unsafe fn new(samples: *const f32, len: usize) -> Self {
        Self(std::ptr::NonNull::new(samples.cast_mut()).map(|start| (start, len)))
    }

    #[inline(always)]
    pub fn samples(&self) -> &[f32] {
        match self.0 {
            // SAFETY: `new`'s caller keeps `len` samples valid from here on.
            Some((start, len)) => unsafe { std::slice::from_raw_parts(start.as_ptr(), len) },
            None => &[],
        }
    }
}
