//! Random patches as JSON, and random MIDI, through the SDK of both engines.
#![allow(unsafe_code)]
use crate::dice::Dice;
use crate::library::{Api, Instrument, InstrumentConfig, MidiEvent};
use crate::shrink::shrink;
use blokdust_engine::BlockType;
use blokdust_engine::generated::ParamInfo;
use serde_json::{Map, Value, json};

const ERROR_SIZE: usize = 512;
const STEPS: usize = 60;

fn param_value(dice: &mut Dice, info: &ParamInfo, ids: &[String]) -> Value {
    if info.key == "target" {
        let keys = ["frequency", "gain", "angle", "waveform", "nothing"];
        let target = format!("{}:{}", ids[dice.below(ids.len())], dice.pick(&keys));
        return json!(target);
    }
    match dice.below(30) {
        0 => json!(true),
        1 => json!("text"),
        2 => Value::Null,
        3 => json!(dice.below(5)),
        _ => json!(dice.param(info)),
    }
}

fn blocks(dice: &mut Dice, count: usize, prefix: &str) -> Vec<Value> {
    let ids: Vec<String> = (0..count).map(|i| format!("{prefix}{i}")).collect();
    let sounding = [
        BlockType::InputMidiController,
        BlockType::SourceTone,
        BlockType::SourceWavetable,
        BlockType::SourceNoise,
        BlockType::SourceStage,
        BlockType::FxRandomNote,
        BlockType::FxArpeggiator,
    ];
    ids.iter()
        .map(|id| {
            let lively = dice.chance(55);
            let block_type = if lively { dice.pick(&sounding) } else { dice.pick(&BlockType::ALL) };
            let mut params = Map::new();
            for info in block_type.info().params {
                if dice.chance(40) {
                    params.insert(info.key.into(), param_value(dice, info, &ids));
                }
            }
            if dice.chance(3) {
                params.insert("fromTheFuture".into(), json!(1));
            }
            json!({
                "id": id,
                "type": block_type.info().id,
                "x": dice.below(11) as f64 - 5.0,
                "y": dice.below(11) as f64 - 5.0,
                "params": params,
            })
        })
        .collect()
}

fn connection_order(dice: &mut Dice, count: usize, prefix: &str) -> Value {
    let id = |dice: &mut Dice| format!("{prefix}{}", dice.below(count + 1));
    (0..dice.below(8)).map(|_| json!([id(dice), id(dice)])).collect()
}

/// What a damaged or newer file might hold.
fn damage(dice: &mut Dice, patch: &mut Value) {
    match dice.below(12) {
        0 => patch["version"] = json!(3),
        1 => patch["version"] = json!(2.0),
        2 => patch["seed"] = json!("seven"),
        3 => patch["seed"] = json!(-4),
        4 => patch["blocks"] = json!({}),
        5 => patch["blocks"][0]["id"] = json!(4),
        6 => patch["blocks"][0]["type"] = json!("power.\n\u{7f}é\"nothing"),
        7 => patch["blocks"][0]["x"] = json!("left"),
        8 => patch["blocks"][0]["params"] = json!([1, 2]),
        9 => patch["blocks"][0]["params"] = json!(5),
        10 => patch["blocks"][0] = json!([]),
        _ => patch["macros"] = json!([{ "block": "b0", "blocks": [{}] }, 3]),
    }
}

fn patch(dice: &mut Dice) -> String {
    let count = 1 + dice.below(24);
    let mut blocks_out = blocks(dice, count, "b");
    if dice.chance(3) {
        blocks_out.push(blocks_out[0].clone());
    }
    let stages: Vec<Value> = blocks_out
        .iter()
        .filter(|block| block["type"] == "source.stage")
        .map(|block| block["id"].clone())
        .collect();
    let mut patch = json!({
        "format": "blokdust.patch",
        "version": 2,
        "seed": dice.below(1000),
        "blocks": blocks_out,
        "connectionOrder": connection_order(dice, count, "b"),
    });
    if dice.chance(40) {
        patch["tempo"] = json!(60 + dice.below(120));
    }
    let macros: Vec<Value> = stages
        .into_iter()
        .map(|stage| {
            let count = 1 + dice.below(10);
            let inside = blocks(dice, count, "i");
            let order = connection_order(dice, count, "i");
            json!({ "block": stage, "blocks": inside, "connectionOrder": order })
        })
        .collect();
    patch["macros"] = json!(macros);
    if dice.chance(15) {
        damage(dice, &mut patch);
    }
    let mut text = patch.to_string();
    match dice.below(60) {
        0 => text.truncate(text.len() / 2),
        1 => text.insert(0, '\u{feff}'),
        _ => {}
    }
    text
}

/// A few keys and channels, so notes meet, with the messages MPE is set up by.
fn message(dice: &mut Dice) -> ([u8; 3], u8) {
    let channel = dice.pick(&[0, 0, 1, 2, 3, 15]);
    let key = 50 + dice.below(14) as u8;
    let value = dice.midi();
    let bytes = match dice.below(16) {
        0..=4 => [0x90, key, 1 + dice.below(127) as u8],
        5..=7 => [0x80, key, 0],
        8 => [0x90, key, 0],
        9 => [0xE0, dice.midi(), value],
        10 => [0xD0, value, 0],
        11 => [0xA0, key, value],
        12 => [0xB0, 74, value],
        13 => [0xB0, dice.pick(&[100, 101]), dice.pick(&[0, 0, 6, 127])],
        14 => [0xB0, 6, dice.pick(&[0, 2, 7, 12, 15, 48])],
        _ => [dice.pick(&[0xB0, 0xC0, 0xF0]), dice.pick(&[123, 1, 200]), value],
    };
    let size = if dice.chance(97) { 3 } else { dice.below(4) as u8 };
    ([bytes[0] | channel, bytes[1], bytes[2]], size)
}

struct Side {
    api: Api,
    instrument: *mut Instrument,
}

impl Drop for Side {
    fn drop(&mut self) {
        // SAFETY: made in `run` and used no more.
        unsafe { (self.api.instrument_destroy)(self.instrument) };
    }
}

impl Side {
    fn load(&self, json: &str) -> (i32, String) {
        let mut error = [0u8; ERROR_SIZE];
        // SAFETY: a live instrument, and buffers of the sizes given.
        let status = unsafe {
            let buffer = error.as_mut_ptr();
            (self.api.instrument_load)(
                self.instrument,
                json.as_ptr(),
                json.len(),
                buffer,
                ERROR_SIZE,
            )
        };
        let end = error.iter().position(|&byte| byte == 0).unwrap_or(ERROR_SIZE);
        (status, String::from_utf8_lossy(&error[..end]).into_owned())
    }

    fn process(&self, events: &[MidiEvent], frames: usize) -> Vec<u32> {
        let (mut left, mut right) = (vec![0.0f32; frames], vec![0.0f32; frames]);
        // SAFETY: a live instrument, and buffers of the sizes given.
        unsafe {
            let (count, frames) = (events.len() as u32, frames as u32);
            let (left, right) = (left.as_mut_ptr(), right.as_mut_ptr());
            (self.api.instrument_process)(
                self.instrument,
                events.as_ptr(),
                count,
                left,
                right,
                frames,
            );
        }
        let bits = |x: f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
        left.into_iter().chain(right).map(bits).collect()
    }
}

fn differs(what: &str, a: &[u32], b: &[u32]) -> Result<(), String> {
    match a.iter().zip(b).position(|(x, y)| x != y) {
        Some(at) => {
            let [x, y] = [a[at], b[at]].map(f32::from_bits);
            Err(format!("{what}[{at}]: {x:?} and {y:?}"))
        }
        None => Ok(()),
    }
}

#[derive(Clone, Debug)]
enum Step {
    Load(String),
    AllNotesOff,
    Process(Vec<MidiEvent>, usize),
}

fn play(apis: [Api; 2], config: &InstrumentConfig, steps: &[Step]) -> Result<(), (usize, String)> {
    let sides = apis.map(|api| {
        // SAFETY: a whole config.
        let instrument = unsafe { (api.instrument_create)(&raw const *config) };
        Side { api, instrument }
    });
    for (at, step) in steps.iter().enumerate() {
        match step {
            Step::Load(json) => {
                let [a, b] = [&sides[0], &sides[1]].map(|side| side.load(json));
                if a != b {
                    return Err((at, format!("load: {a:?} and {b:?}")));
                }
            }
            Step::AllNotesOff => {
                for side in &sides {
                    // SAFETY: a live instrument.
                    unsafe { (side.api.instrument_all_notes_off)(side.instrument) };
                }
            }
            Step::Process(events, frames) => {
                let [a, b] = [&sides[0], &sides[1]].map(|side| side.process(events, *frames));
                differs("audio", &a, &b).map_err(|difference| (at, difference))?;
            }
        }
    }
    Ok(())
}

/// Every patch in `steps` without the blocks and params it can fail without.
fn simplify(steps: &mut [Step], fails: impl Fn(&[Step]) -> bool) {
    for at in 0..steps.len() {
        let Step::Load(json) = &steps[at] else { continue };
        let Ok(mut patch) = serde_json::from_str::<Value>(json) else { continue };
        let still = |patch: &Value| {
            let mut other = steps.to_vec();
            other[at] = Step::Load(patch.to_string());
            fails(&other)
        };
        let Some(blocks) = patch["blocks"].as_array().cloned() else { continue };
        let whole = patch.clone();
        let with = |blocks: &[Value]| {
            let mut fewer = whole.clone();
            fewer["blocks"] = json!(blocks);
            fewer
        };
        let mut blocks = shrink(blocks, |fewer| still(&with(fewer)));
        for i in 0..blocks.len() {
            let Some(params) = blocks[i]["params"].as_object().cloned() else { continue };
            let build = |params: &[(String, Value)]| {
                let mut other = blocks.clone();
                other[i]["params"] = params.iter().cloned().collect::<Map<_, _>>().into();
                other
            };
            let params = shrink(params.into_iter().collect(), |fewer| still(&with(&build(fewer))));
            blocks = build(&params);
        }
        patch = with(&blocks);
        steps[at] = Step::Load(patch.to_string());
    }
}

pub fn run(apis: [Api; 2], seed: u64) -> Result<(), String> {
    let mut dice = Dice::new(!seed);
    let config = InstrumentConfig {
        struct_size: size_of::<InstrumentConfig>() as u32,
        sample_rate: dice.pick(&[48000, 44100]),
        max_block: dice.pick(&[64, 512, 2048]),
        polyphony: dice.pick(&[0, 1, 4, 15, 99]),
    };
    let mut steps = vec![Step::Load(patch(&mut dice))];
    for _ in 0..STEPS {
        if dice.chance(8) {
            steps.push(Step::Load(patch(&mut dice)));
        }
        if dice.chance(3) {
            steps.push(Step::AllNotesOff);
        }
        let frames = 1 + dice.below(3000);
        let mut events: Vec<MidiEvent> = (0..dice.below(8))
            .map(|_| {
                let (data, size) = message(&mut dice);
                MidiEvent { offset: dice.below(frames + 50) as u32, data, size }
            })
            .collect();
        events.sort_by_key(|event| event.offset);
        steps.push(Step::Process(events, frames));
    }
    let Err((at, difference)) = play(apis, &config, &steps) else { return Ok(()) };
    let fails = |steps: &[Step]| play(apis, &config, steps).is_err();
    steps.truncate(at + 1);
    let mut fewest = shrink(steps, fails);
    simplify(&mut fewest, fails);
    let after = play(apis, &config, &fewest);
    Err(format!("instrument {seed}: {difference}\n  {fewest:#?}\n  {after:?}"))
}
