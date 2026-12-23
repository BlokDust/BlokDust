//! Offline, deterministic render of a patch fixture:
//! `blokdust_render <fixture.json> [--wav out.wav] [--events out.jsonl] [--block N]`
//!
//! Prints a JSON summary: the hashes golden tests compare, what the render sounds like, and
//! `processSeconds`, the time the engine alone took. A tool may read the clock; the engine never
//! does.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]
#[cfg(test)]
mod allocation_tests;
mod analysis;
mod fixture;
mod midi;
mod wav;

use blokdust_engine::{BlockKind, Engine, hash};
use blokdust_patch::Loaded;
use fixture::Fixture;
use midi::{ExpressionTrack, Streams};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str =
    "usage: blokdust_render <fixture.json> [--wav out.wav] [--events out.jsonl] [--block N]";
/// −60 dBFS.
const SILENCE: f64 = 0.001;

struct Options {
    fixture: String,
    wav: Option<String>,
    events: Option<String>,
    block: usize,
}

impl Options {
    fn read(args: &[String]) -> Option<Self> {
        let (fixture, rest) = args.split_first()?;
        let option = |name: &str| {
            let at = rest.iter().position(|arg| arg == name)?;
            rest.get(at + 1).cloned()
        };
        let block = match option("--block") {
            Some(text) => text.parse::<i64>().ok()?.max(1) as usize,
            None => 512,
        };
        Some(Self {
            fixture: fixture.clone(),
            wav: option("--wav"),
            events: option("--events"),
            block,
        })
    }
}

struct Audio {
    left: Vec<f32>,
    right: Vec<f32>,
}

/// Renders in blocks, splitting them where MIDI arrives, as the plugin does.
fn render(
    engine: &mut Engine,
    midi: &mut Streams,
    expression: &mut ExpressionTrack,
    input: &[f32],
    frames: usize,
    block: usize,
) -> Audio {
    let mut audio = Audio { left: vec![0.0; frames], right: vec![0.0; frames] };
    let (mut done, mut next) = (0, 0);
    while done < frames {
        let mut heard = false;
        while midi.messages().get(next).is_some_and(|message| message.at <= done) {
            heard |= midi.send(next, &mut |command| {
                expression.apply(&command);
                engine.apply_now(command);
            });
            next += 1;
        }
        if heard {
            expression.mark(done);
        }
        let next_message = midi.messages().get(next).map_or(frames, |message| message.at);
        let until = (done + block).min(frames).min(next_message);
        let input = input.get(done..until).unwrap_or_default();
        let (left, right) = (&mut audio.left[done..until], &mut audio.right[done..until]);
        engine.process([input, input], left, right);
        done = until;
    }
    audio
}

fn peak(samples: &[f32]) -> f64 {
    samples.iter().fold(0.0, |peak, x| f64::from(x.abs()).max(peak))
}

fn expression_analysis(audio: &Audio, rate: f64, track: &ExpressionTrack) -> Value {
    let windows = analysis::windows(&audio.left, &audio.right, rate, 2048, 1024);
    let follow = |held: fn(&midi::ExpressionPoint) -> Option<f64>| {
        let pairs: Vec<_> = windows
            .iter()
            .filter_map(|window| Some((held(track.at(window.centre)?)?, window)))
            .collect();
        let levels: Vec<_> = pairs.iter().map(|(held, window)| (*held, window.rms)).collect();
        let heard = pairs.iter().filter(|(_, window)| window.rms >= SILENCE);
        let centroids: Vec<_> = heard.map(|(held, window)| (*held, window.centroid)).collect();
        json!({
            "windows": pairs.len(),
            "rms": analysis::correlation(&levels),
            "centroid": analysis::correlation(&centroids),
        })
    };
    json!({ "pressure": follow(|point| point.pressure), "slide": follow(|point| point.slide) })
}

fn analyse(engine: &Engine, loaded: &Loaded, audio: &Audio, rate: i32) -> Map<String, Value> {
    let peak = peak(&audio.left).max(peak(&audio.right));
    let clipped = audio.left.iter().chain(&audio.right).filter(|x| x.abs() > 1.0).count();
    let (window, shortest) = ((rate / 100) as usize, (rate / 4) as usize);
    let rate = f64::from(rate);
    let silent: Vec<_> =
        analysis::silent_spans(&audio.left, &audio.right, window, shortest, SILENCE)
            .into_iter()
            .map(|(start, end)| json!({ "start": start as f64 / rate, "end": end as f64 / rate }))
            .collect();
    let sources = loaded.ids.iter().filter_map(|(name, &id)| {
        let block = engine.block(id).filter(|block| block.kind == BlockKind::AudioSource)?;
        let voices = json!({ "peak": block.peak_voices, "steals": block.voice_steals });
        Some((name.clone(), voices))
    });
    let mut out = Map::new();
    out.insert("lufs".into(), json!(analysis::integrated_lufs(&audio.left, &audio.right, rate)));
    out.insert("peak".into(), json!(peak));
    out.insert("peakDb".into(), json!((peak > 0.0).then(|| 20.0 * peak.log10())));
    out.insert("clipped".into(), json!(clipped > 0));
    out.insert("clippedSamples".into(), json!(clipped));
    out.insert("silentSpans".into(), json!(silent));
    out.insert("voices".into(), Value::Object(sources.collect()));
    out
}

fn write_events(path: &str, engine: &Engine) -> std::io::Result<()> {
    let mut file = BufWriter::new(std::fs::File::create(path)?);
    for event in engine.events() {
        let line = json!({
            "sample": event.sample,
            "tick": event.tick,
            "type": event.kind.name(),
            "block": event.block,
            "other": event.other,
        });
        writeln!(file, "{line}")?;
    }
    file.flush()
}

fn write_wav(path: &str, audio: &Audio, rate: i32) -> std::io::Result<()> {
    let mut file = BufWriter::new(std::fs::File::create(path)?);
    wav::write(&mut file, &audio.left, &audio.right, rate as u32)?;
    file.flush()
}

fn run(options: &Options) -> Result<Value, String> {
    let fixture = Fixture::read(&options.fixture)?;
    let (mut engines, loaded) = fixture.load()?;
    let mut midi = Streams::read(&fixture, &loaded, engines.root())?;
    fixture.attach_samples(&mut engines, &loaded)?;
    let input = fixture.input()?;
    let engine = engines.root();
    let mut expression = ExpressionTrack::default();

    let start = Instant::now();
    let audio = render(engine, &mut midi, &mut expression, &input, fixture.frames, options.block);
    let process_seconds = start.elapsed().as_secs_f64();

    let rate = fixture.sample_rate;
    let mut analysis = analyse(engine, &loaded, &audio, rate);
    if !midi.is_empty() {
        let expression = expression_analysis(&audio, f64::from(rate), &expression);
        analysis.insert("expression".into(), expression);
    }
    let left = &audio.left;
    let squares = left.iter().fold(0.0, |sum, &x| sum + f64::from(x) * f64::from(x));
    let crossings = left.windows(2).filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0)).count();
    let mut events = BTreeMap::<&str, usize>::new();
    for event in engine.events() {
        *events.entry(event.kind.name()).or_default() += 1;
    }
    let audio_hash = hash::stereo(
        hash::audio(left, hash::FNV_OFFSET),
        hash::audio(&audio.right, hash::FNV_OFFSET),
    );
    let event_hash = hash::events(engine.events(), hash::FNV_OFFSET);
    let summary = json!({
        "audioHash": format!("{audio_hash:016x}"),
        "eventHash": format!("{event_hash:016x}"),
        "sampleRate": rate,
        "frames": fixture.frames,
        "eventCount": engine.events().len(),
        "events": events,
        "rms": (squares / fixture.frames.max(1) as f64).sqrt(),
        "peak": peak(left),
        "zeroCrossingsPerSecond": crossings as f64 / fixture.seconds,
        "droppedEvents": engine.dropped_events(),
        "processSeconds": process_seconds,
        "block": options.block,
        "analysis": analysis,
    });
    let failed = |path: &str| {
        let path = path.to_owned();
        move |error: std::io::Error| format!("{path}: {error}")
    };
    if let Some(path) = &options.wav {
        write_wav(path, &audio, rate).map_err(failed(path))?;
    }
    if let Some(path) = &options.events {
        write_events(path, engine).map_err(failed(path))?;
    }
    Ok(summary)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(options) = Options::read(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&options) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
