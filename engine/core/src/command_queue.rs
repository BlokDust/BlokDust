//! Wait-free single-producer/single-consumer ring buffer from the control thread to the audio
//! thread. Nothing allocates after construction.
#![allow(unsafe_code)]

use crate::memory::{OutOfMemory, each};
use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[repr(align(64))]
struct Cursor(AtomicUsize);

struct Ring<T> {
    slots: Box<[UnsafeCell<T>]>,
    head: Cursor,
    tail: Cursor,
}

// SAFETY: a slot is written only by the one `Sender` while outside [tail, head), and read only by
// the one `Receiver` while inside it; the acquire/release cursors order the hand-over.
unsafe impl<T: Send> Sync for Ring<T> {}

pub struct Sender<T>(Arc<Ring<T>>);
pub struct Receiver<T>(Arc<Ring<T>>);

/// A queue of `capacity` (a power of two) elements. Neither end can be cloned.
pub fn channel<T: Copy + Default>(
    capacity: usize,
) -> Result<(Sender<T>, Receiver<T>), OutOfMemory> {
    assert!(capacity.is_power_of_two());
    let slots = each(capacity, || Ok(UnsafeCell::new(T::default())))?.into();
    let ring = Arc::new(Ring {
        slots,
        head: Cursor(AtomicUsize::new(0)),
        tail: Cursor(AtomicUsize::new(0)),
    });
    Ok((Sender(ring.clone()), Receiver(ring)))
}

impl<T: Copy> Sender<T> {
    /// False when the queue is full.
    pub fn push(&mut self, value: T) -> bool {
        let ring = &*self.0;
        let head = ring.head.0.load(Ordering::Relaxed);
        if head.wrapping_sub(ring.tail.0.load(Ordering::Acquire)) == ring.slots.len() {
            return false;
        }
        let slot = ring.slots[head & (ring.slots.len() - 1)].get();
        // SAFETY: the slot is outside [tail, head), so the receiver does not touch it, and
        // `&mut self` on the only sender rules out another writer.
        unsafe { slot.write(value) };
        ring.head.0.store(head.wrapping_add(1), Ordering::Release);
        true
    }
}

impl<T: Copy> Receiver<T> {
    /// Takes the oldest element if `due` accepts it; otherwise it waits, and so do those behind it.
    pub fn pop_if(&mut self, due: impl FnOnce(&T) -> bool) -> Option<T> {
        let ring = &*self.0;
        let tail = ring.tail.0.load(Ordering::Relaxed);
        if tail == ring.head.0.load(Ordering::Acquire) {
            return None;
        }
        let slot = ring.slots[tail & (ring.slots.len() - 1)].get();
        // SAFETY: the slot is inside [tail, head), so the sender does not touch it until the tail
        // moves past it, which only this receiver does.
        let value = unsafe { slot.read() };
        if !due(&value) {
            return None;
        }
        ring.tail.0.store(tail.wrapping_add(1), Ordering::Release);
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::channel;

    #[test]
    fn keeps_order_and_reports_full_and_empty() {
        let (mut sender, mut receiver) = channel::<i32>(8).expect("memory");
        assert_eq!(receiver.pop_if(|_| true), None);
        for i in 0..8 {
            assert!(sender.push(i));
        }
        assert!(!sender.push(99));
        assert_eq!(receiver.pop_if(|_| false), None);
        for i in 0..8 {
            assert_eq!(receiver.pop_if(|_| true), Some(i));
        }
        assert_eq!(receiver.pop_if(|_| true), None);
        assert!(sender.push(42));
        assert_eq!(receiver.pop_if(|_| true), Some(42));
    }

    #[test]
    fn hands_everything_over_between_threads() {
        let (mut sender, mut receiver) = channel::<u64>(16).expect("memory");
        const COUNT: u64 = 200_000;
        std::thread::scope(|scope| {
            scope.spawn(move || {
                for i in 0..COUNT {
                    while !sender.push(i) {
                        std::hint::spin_loop();
                    }
                }
            });
            let mut expected = 0;
            while expected < COUNT {
                if let Some(value) = receiver.pop_if(|_| true) {
                    assert_eq!(value, expected);
                    expected += 1;
                }
            }
        });
    }
}
