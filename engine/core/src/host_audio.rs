//! Audio the host owns and lends to the engine. The engine cannot hold it safely itself:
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
    /// `samples` must stay valid, and what is read of it unchanged, while anything holds this:
    /// a block does until its sample is replaced or detached, or it or its engine is gone.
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

/// One channel the host is still writing.
#[derive(Clone, Copy, Debug)]
pub struct StreamedAudio {
    start: std::ptr::NonNull<f32>,
    capacity: usize,
}

// SAFETY: it only ever reads, and `new` makes the host promise what it reads stays unwritten.
unsafe impl Send for StreamedAudio {}
// SAFETY: as for Send.
unsafe impl Sync for StreamedAudio {}

impl StreamedAudio {
    /// # Safety
    /// Null, or `capacity` samples while this is held, unchanged once `written` counts them.
    pub unsafe fn new(start: *const f32, capacity: usize) -> Option<Self> {
        std::ptr::NonNull::new(start.cast_mut()).map(|start| Self { start, capacity })
    }

    /// The first `count` samples: never the ones the host may be writing.
    pub fn written(&self, count: usize) -> &[f32] {
        // SAFETY: inside the buffer, and `new`'s caller has finished writing these.
        unsafe { std::slice::from_raw_parts(self.start.as_ptr(), count.min(self.capacity)) }
    }
}
