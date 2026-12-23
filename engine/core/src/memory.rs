//! Allocation that can fail. Building an engine uses only this for anything large: Rust's own would
//! end the host's process.
#![allow(unsafe_code)]
use std::alloc::{Layout, alloc_zeroed};
use std::collections::TryReserveError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfMemory;

impl From<TryReserveError> for OutOfMemory {
    fn from(_: TryReserveError) -> Self {
        Self
    }
}

/// An empty list that takes `capacity` items without allocating.
pub fn room<T>(capacity: usize) -> Result<Vec<T>, OutOfMemory> {
    let mut items = Vec::new();
    items.try_reserve_exact(capacity)?;
    Ok(items)
}

/// Fails unless `bytes` are free now.
pub fn expect_room(bytes: usize) -> Result<(), OutOfMemory> {
    std::hint::black_box(room::<u8>(bytes)?);
    Ok(())
}

/// Silence that takes no physical memory until it is written.
pub fn zeros(len: usize) -> Result<Vec<f32>, OutOfMemory> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let layout = Layout::array::<f32>(len).map_err(|_| OutOfMemory)?;
    // SAFETY: the layout is not empty.
    let start = unsafe { alloc_zeroed(layout) }.cast::<f32>();
    if start.is_null() {
        return Err(OutOfMemory);
    }
    // SAFETY: allocated just now with a Vec's layout for `len`, and zero bytes are 0.0.
    Ok(unsafe { Vec::from_raw_parts(start, len, len) })
}

pub fn filled<T: Clone>(value: T, len: usize) -> Result<Vec<T>, OutOfMemory> {
    let mut items = room(len)?;
    items.resize(len, value);
    Ok(items)
}

pub fn each<T>(
    len: usize,
    mut make: impl FnMut() -> Result<T, OutOfMemory>,
) -> Result<Vec<T>, OutOfMemory> {
    let mut items = room(len)?;
    for _ in 0..len {
        items.push(make()?);
    }
    Ok(items)
}

pub fn boxed<T>(value: T) -> Result<Box<T>, OutOfMemory> {
    let mut only = room(1)?;
    only.push(value);
    let only: Box<[T]> = only.into();
    // SAFETY: a slice of one T has T's own layout.
    Ok(unsafe { Box::from_raw(Box::into_raw(only).cast::<T>()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_fit_is_an_error() {
        assert_eq!(zeros(usize::MAX / 8), Err(OutOfMemory));
        assert_eq!(room::<u64>(usize::MAX / 8), Err(OutOfMemory));
        assert_eq!(expect_room(usize::MAX), Err(OutOfMemory));
    }

    #[test]
    fn what_fits_holds_its_values() {
        assert_eq!(zeros(3), Ok(vec![0.0; 3]));
        assert_eq!(filled('a', 2), Ok(vec!['a'; 2]));
        assert_eq!(each(2, || boxed(7)), Ok(vec![Box::new(7), Box::new(7)]));
        assert_eq!(boxed(()), Ok(Box::new(())));
    }
}
