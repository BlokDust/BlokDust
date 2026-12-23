//! Holds the engine to a reference build, bit for bit: both get the same random patches, edits,
//! notes, samples and MIDI, and must give the same audio, events and state.
//!
//! `blokdust-parity check <reference libraries> <candidate libraries> [seeds] [first seed]`
//! `blokdust-parity bench <reference libraries> <candidate libraries> [scene]`
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]
mod bench;
mod dice;
mod engines;
mod instruments;
mod library;
mod shrink;
mod worlds;

use engines::Clip;
use library::Api;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Files of different lengths, rates and channels, some shorter than anything a player expects.
fn clips() -> Vec<Clip> {
    let mut dice = dice::Dice::new(7);
    let mut channel = |frames: usize, tone: f64| -> &'static [f32] {
        let sound = (0..frames).map(|i| {
            let noise = dice.between(-0.3, 0.3);
            (0.5 * (i as f64 * tone).sin() + noise) as f32
        });
        Box::leak(sound.collect())
    };
    [
        (48000, 48000.0),
        (30011, 44100.0),
        (9000, 22050.0),
        (150_000, 48000.0),
        (2, 48000.0),
        (1, 8000.0),
    ]
    .into_iter()
    .flat_map(|(frames, rate)| {
        let (left, right) = (channel(frames, 0.03), channel(frames, 0.05));
        [Clip { left, right: None, rate }, Clip { left, right: Some(right), rate }]
    })
    .collect()
}

fn check(apis: [Api; 2], seeds: std::ops::Range<u64>) -> Result<(), String> {
    engines::compare_pictures(apis)?;
    let clips = clips();
    let next = AtomicU64::new(seeds.start);
    let failure = Mutex::new(None::<(u64, String)>);
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= seeds.end {
                        return;
                    }
                    let run =
                        worlds::run(apis, &clips, seed).and_then(|()| instruments::run(apis, seed));
                    let Err(difference) = run else { continue };
                    next.store(seeds.end, Ordering::Relaxed);
                    if let Ok(mut first) = failure.lock()
                        && first.as_ref().is_none_or(|(other, _)| seed < *other)
                    {
                        *first = Some((seed, difference));
                    }
                }
            });
        }
    });
    match failure.into_inner() {
        Ok(None) => Ok(()),
        Ok(Some((_, difference))) => Err(difference),
        Err(_) => Err("a world panicked".into()),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, reference, candidate, rest @ ..] = args.as_slice() else {
        return Err(
            "usage: check <reference> <candidate> [seeds] [first seed] | bench … [scene]".into()
        );
    };
    let apis = [Api::load(reference)?, Api::load(candidate)?];
    let number = |at: usize, default: u64| {
        rest.get(at)
            .map_or(Ok(default), |text| text.parse().map_err(|_| format!("not a number: {text}")))
    };
    if mode == "bench" {
        return bench::run(apis, rest.first().map_or("", String::as_str));
    }
    let (count, first) = (number(0, 200)?, number(1, 1)?);
    check(apis, first..first + count)?;
    println!("{}", serde_json::json!({ "seeds": count, "first": first, "identical": true }));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
