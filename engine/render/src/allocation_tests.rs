//! The audio thread allocates nothing: every golden fixture, with a counting allocator.
use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

// SAFETY: every call goes to the system allocator unchanged.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller's contract is the system allocator's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        count();
        // SAFETY: as for `alloc`.
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn calls_during(work: impl FnOnce()) -> usize {
    let before = CALLS.get();
    work();
    CALLS.get() - before
}

/// Memory calls while the engine plays `path`, commands and MIDI included.
fn calls_playing(path: &str) -> Result<usize, String> {
    let fixture = Fixture::read(path)?;
    let (mut engines, loaded) = fixture.load()?;
    let mut midi = Streams::read(&fixture, &loaded, engines.root())?;
    fixture.attach_samples(&mut engines, &loaded)?;
    let input = fixture.input()?;
    let engine = engines.root();
    engine.prime();
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let (mut calls, mut next) = (0, 0);
    for start in (0..fixture.frames).step_by(128) {
        let input = input.get(start..start + 128).unwrap_or_default();
        calls += calls_during(|| {
            while midi.messages().get(next).is_some_and(|message| message.at <= start) {
                midi.send(next, &mut |command| engine.apply_now(command));
                next += 1;
            }
            engine.process([input, input], &mut left, &mut right);
        });
    }
    Ok(calls)
}

#[test]
fn golden_fixtures_play_without_allocating() -> Result<(), String> {
    assert!(calls_during(|| drop(std::hint::black_box(Box::new(1)))) == 2, "nothing is counted");
    // Sample paths in fixtures are relative to the repository.
    std::env::set_current_dir("../..").map_err(|error| error.to_string())?;
    let mut played = 0;
    for entry in std::fs::read_dir("tests/golden").map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let path = path.to_string_lossy();
        assert_eq!(calls_playing(&path)?, 0, "{path}");
        played += 1;
    }
    assert!(played > 0);
    Ok(())
}
