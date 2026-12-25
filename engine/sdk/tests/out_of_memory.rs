//! SPEC-ARCHITECTURE-ENGINE-SDK R5: a load that runs out of memory fails, and the old patch plays on.
#![allow(unsafe_code)]
use blokdust_sdk::{
    MidiEvent, bd_instrument_create, bd_instrument_destroy, bd_instrument_load,
    bd_instrument_process,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::c_int;
use std::ptr::null_mut;

/// Tiny allocations have no way to fail in Rust; what a world holds is made of these.
const LARGE: usize = 1024;
const FRAMES: usize = 256;
const OK: c_int = 0;
const ERROR_PATCH: c_int = -2;
const ERROR_MEMORY: c_int = -3;
const WITH_STAGE: &[u8] = br#"{"version": 2, "blocks": [
    {"id": "p", "type": "power.power", "x": 0, "y": 0},
    {"id": "t", "type": "source.tone", "x": 3, "y": 0},
    {"id": "s", "type": "source.stage", "x": 0, "y": 3}],
  "macros": [{"block": "s", "blocks": [{"id": "n", "type": "source.noise", "x": 0, "y": 0}]}]}"#;

#[repr(C)]
struct Config {
    struct_size: u32,
    sample_rate: u32,
    max_block: u32,
    polyphony: u32,
}

struct Limited;

thread_local! {
    static LARGE_LEFT: Cell<usize> = const { Cell::new(usize::MAX) };
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
    static LARGEST: Cell<isize> = const { Cell::new(0) };
}

fn count(freed: usize, allocated: usize) {
    LIVE.set(LIVE.get() + allocated as isize - freed as isize);
    PEAK.set(PEAK.get().max(LIVE.get()));
    LARGEST.set(LARGEST.get().max(allocated as isize));
}

fn refused(size: usize) -> bool {
    size >= LARGE
        && LARGE_LEFT.with(|left| {
            let now = left.get();
            left.set(now.saturating_sub(1));
            now == 0
        })
}

// SAFETY: the system's allocator, or null.
unsafe impl GlobalAlloc for Limited {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(0, layout.size());
        // SAFETY: the caller's contract.
        if refused(layout.size()) { null_mut() } else { unsafe { System.alloc(layout) } }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(0, layout.size());
        // SAFETY: the caller's contract.
        if refused(layout.size()) { null_mut() } else { unsafe { System.alloc_zeroed(layout) } }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(layout.size(), size);
        // SAFETY: the caller's contract.
        if refused(size) { null_mut() } else { unsafe { System.realloc(at, layout, size) } }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(layout.size(), 0);
        // SAFETY: the caller's contract.
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Limited = Limited;

struct Player(Option<Box<blokdust_sdk::Instrument>>);

impl Player {
    fn new() -> Self {
        let struct_size = size_of::<Config>() as u32;
        let config = Config { struct_size, sample_rate: 48000, max_block: 256, polyphony: 0 };
        // SAFETY: the config is the header's.
        Self(unsafe { bd_instrument_create((&raw const config).cast()) })
    }

    /// The status, and how many large allocations it made when only `allowed` of them succeed.
    fn load(&self, allowed: usize) -> (c_int, usize) {
        LARGE_LEFT.set(allowed);
        let status = self.read(WITH_STAGE);
        (status, allowed - LARGE_LEFT.replace(usize::MAX))
    }

    fn read(&self, json: &[u8]) -> c_int {
        let (json, size) = (json.as_ptr(), json.len());
        // SAFETY: the patch holds `size` bytes, and no message is asked for.
        unsafe { bd_instrument_load(self.0.as_deref(), json, size, null_mut(), 0) }
    }

    fn block(&self) -> Vec<f32> {
        let (mut left, mut right) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
        let no_events = std::ptr::null::<MidiEvent>();
        let (l, r) = (left.as_mut_ptr(), right.as_mut_ptr());
        // SAFETY: both outputs hold FRAMES.
        unsafe { bd_instrument_process(self.0.as_deref(), no_events, 0, l, r, FRAMES as u32) };
        left
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        bd_instrument_destroy(self.0.take());
    }
}

#[test]
fn a_load_without_memory_fails_and_the_old_patch_plays_on() {
    let (player, undisturbed) = (Player::new(), Player::new());
    let (status, needed) = player.load(usize::MAX);
    assert_eq!((status, undisturbed.load(usize::MAX).0), (OK, OK));
    for allowed in 0..needed {
        assert_eq!(player.load(allowed).0, ERROR_MEMORY, "after {allowed} of {needed}");
        assert!(player.block() == undisturbed.block());
    }
    assert!(needed > 100);
    assert_eq!(player.load(needed).0, OK);
}

/// Reading a patch cannot fail part way, so a load first checks for room: its largest allocation.
#[test]
fn reading_a_patch_never_takes_more_than_the_room_checked_for() {
    let player = Player::new();
    for item in [
        "[]",
        "1",
        r#"{"":0}"#,
        r#"{"a":{"":[0]}}"#,
        r#""\n""#,
        r#"{"id":"@","type":"source.tone","params":{"a":0,"b":1}}"#,
    ] {
        for count in [10, 5_000, 33_000] {
            let items: Vec<_> = (0..count).map(|i| item.replace('@', &i.to_string())).collect();
            let json = format!(r#"{{"version":2,"blocks":[{},0]}}"#, items.join(","));
            let before = LIVE.get();
            PEAK.set(before);
            LARGEST.set(0);
            assert_eq!(player.read(json.as_bytes()), ERROR_PATCH);
            let (peak, room) = (PEAK.get() - before, LARGEST.get());
            assert!(peak <= room, "{count} × {item}: {peak} bytes, {room} checked for");
            assert_eq!(LIVE.get(), before);
        }
    }
}
