//! Audio buffers the host allocates in the module's memory.
use std::alloc::{Layout, alloc, dealloc};

/// Ahead of each buffer: its whole size, in a slot that keeps the audio aligned.
const HEADER: usize = 16;

fn layout(floats: usize) -> Option<Layout> {
    let bytes = floats.checked_mul(size_of::<f32>())?.checked_add(HEADER)?;
    Layout::from_size_align(bytes, HEADER).ok()
}

/// Null when memory runs out.
#[unsafe(no_mangle)]
pub extern "C" fn bd_alloc(floats: u32) -> *mut f32 {
    let Some(layout) = layout(floats as usize) else { return std::ptr::null_mut() };
    // SAFETY: the layout is never empty: it holds the header.
    let start = unsafe { alloc(layout) };
    if start.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the allocation is aligned for the header and longer than it.
    unsafe {
        start.cast::<usize>().write(floats as usize);
        start.add(HEADER).cast()
    }
}

/// # Safety
/// `samples` is null or from `bd_alloc`, and nothing uses it any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bd_free(samples: *mut f32) {
    if samples.is_null() {
        return;
    }
    // SAFETY: `bd_alloc` put the header there and used the same layout.
    unsafe {
        let start = samples.cast::<u8>().sub(HEADER);
        if let Some(layout) = layout(start.cast::<usize>().read()) {
            dealloc(start, layout);
        }
    }
}
