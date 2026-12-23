//! What hosts do from two threads, for Miri to judge (`pnpm bd ci --only miri`).
use crate::engine::*;
use crate::layout::RawCommand;
use crate::preview::*;
use blokdust_engine::{BlockType, Command};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const RATE: i32 = 1000;
const FRAMES: u32 = 16;

fn config(child: bool) -> Config {
    Config {
        sample_rate: RATE,
        polyphony: 1,
        seed: 1,
        master_compressor: false,
        host_input: false,
        child,
    }
}

struct OnAudioThread<'a>(&'a NativeEngine);

// SAFETY: native.h's threading, which is what these tests are for.
unsafe impl Send for OnAudioThread<'_> {}

impl OnAudioThread<'_> {
    fn play(self, blocks: usize) {
        play(self.0, blocks);
    }
}

fn play(engine: &NativeEngine, blocks: usize) {
    let (mut left, mut right) = ([0.0; FRAMES as usize], [0.0; FRAMES as usize]);
    for _ in 0..blocks {
        let (left, right) = (left.as_mut_ptr(), right.as_mut_ptr());
        // SAFETY: the buffers hold FRAMES, and only one thread plays the engine.
        unsafe { bde_process(engine, std::ptr::null(), std::ptr::null(), left, right, FRAMES) };
    }
}

fn add(engine: &NativeEngine, id: u32, block_type: BlockType, x: f64) {
    let command = RawCommand::from(Command::add(id, block_type, x, 0.0));
    // SAFETY: one thread pushes.
    assert!(unsafe { bde_push(engine, &command) });
}

#[test]
fn a_stage_world_is_made_while_its_parent_plays() {
    let outer = bde_create(&config(false), None).expect("memory");
    let playing = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (audio, playing) = (OnAudioThread(&outer), &playing);
        scope.spawn(move || {
            playing.store(true, Ordering::Relaxed);
            audio.play(4);
        });
        while !playing.load(Ordering::Relaxed) {
            std::hint::spin_loop();
        }
        assert!(bde_create(&config(true), Some(&outer)).is_some());
    });
}

#[test]
fn an_attached_stage_world_is_edited_read_and_freed_between_blocks() {
    // SAFETY: one thread does everything, and the inner engine outlives its attachment.
    unsafe {
        let outer = bde_create(&config(false), None).expect("memory");
        add(&outer, 1, BlockType::SourceStage, 0.0);
        add(&outer, 2, BlockType::PowerPower, 3.0);
        bde_prime(&outer);
        let inner = bde_create(&config(true), Some(&outer)).expect("memory");
        assert!(bde_attach_stage(&outer, 1, Some(&inner)));
        play(&outer, 1);
        add(&inner, 1, BlockType::SourceTone, 0.0);
        bde_prime(&inner);
        assert_eq!(bde_slot(&inner, 1), 0);
        play(&outer, 2);
        assert_eq!(bde_stage(&outer, 1), bde_identity(&inner));
        assert!(bde_attach_stage(&outer, 1, None));
        bde_destroy(Some(inner));
        play(&outer, 1);
    }
}

struct Download {
    frames: UnsafeCell<[f32; 64]>,
    ready: AtomicU32,
    complete: AtomicBool,
}

// SAFETY: a frame is written before `ready` passes it and only read after.
unsafe impl Sync for Download {}

#[test]
fn a_preview_plays_while_the_rest_of_it_is_written() {
    let download = Download {
        frames: UnsafeCell::new([0.0; 64]),
        ready: AtomicU32::new(0),
        complete: AtomicBool::new(false),
    };
    let mut preview = bde_preview_create();
    let first = download.frames.get().cast::<f32>();
    let heard = std::thread::scope(|scope| {
        let download = &download;
        scope.spawn(move || {
            let first = download.frames.get().cast::<f32>();
            for frame in 0..64 {
                // SAFETY: inside the buffer, and not yet published.
                unsafe { first.add(frame).write(0.5) };
                download.ready.store(frame as u32 + 1, Ordering::Release);
                std::thread::yield_now();
            }
            download.complete.store(true, Ordering::Release);
        });
        let mut heard = 0.0_f32;
        // SAFETY: the download outlives the preview's use of it, and the outputs hold FRAMES.
        unsafe {
            bde_preview_play(&mut preview, first, std::ptr::null(), 64, RATE.into());
            while bde_preview_state(&preview) != 0 {
                let (mut left, mut right) = ([0.0; FRAMES as usize], [0.0; FRAMES as usize]);
                bde_preview_mix(
                    &mut preview,
                    Some(&download.ready),
                    Some(&download.complete),
                    left.as_mut_ptr(),
                    right.as_mut_ptr(),
                    FRAMES,
                    RATE.into(),
                    1.0,
                );
                heard = left.into_iter().fold(heard, f32::max);
                std::thread::yield_now();
            }
        }
        heard
    });
    assert!(heard > 0.4);
}
