//! A fixture's MIDI streams, each heard by one MIDI Input block as the plugin's host MIDI is.
use crate::fixture::Fixture;
use blokdust_engine::midi::{MpeParser, MpeSettings};
use blokdust_engine::{BlockId, BlockType, Command, CommandKind, Engine, Expression};
use blokdust_patch::{Loaded, json};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Message {
    pub at: usize,
    stream: usize,
    bytes: [u8; 3],
}

#[derive(Default)]
pub struct Streams {
    parsers: Vec<MpeParser>,
    messages: Vec<Message>,
}

impl Streams {
    pub fn read(fixture: &Fixture, loaded: &Loaded, engine: &mut Engine) -> Result<Self, String> {
        let mut streams = Self::default();
        let Some(midi) = fixture.root.get("midi") else { return Ok(streams) };
        let midi = midi
            .as_object()
            .ok_or("midi maps MIDI Input block ids to [[sample, status, d1, d2], ...]")?;
        engine.prime();
        for (name, messages) in midi {
            let block = loaded.ids.get(name).and_then(|&id| engine.block(id));
            let input = block.filter(|block| block.block_type == BlockType::InputMidiController);
            let (Some(block), Some(messages)) = (input, messages.as_array()) else {
                return Err(format!("midi.{name} needs a MIDI Input block and a message array"));
            };
            if changes_parser_later(&fixture.root["script"], name)? {
                let rule = "the script may set mpe or bendRange only at the start";
                return Err(format!("midi.{name}: {rule}"));
            }
            let mut parser = MpeParser::new(block.id);
            parser.set_settings(MpeSettings::of(block));
            let stream = streams.parsers.len();
            streams.parsers.push(parser);
            for message in messages {
                let read = read_message(message, fixture.frames);
                let (at, bytes) = read.ok_or_else(|| {
                    let shape = "[sample within the render, status 0-255, d1 0-127, d2 0-127]";
                    format!("midi.{name}: {message} is not {shape}")
                })?;
                streams.messages.push(Message { at, stream, bytes });
            }
        }
        streams.messages.sort_by_key(|message| message.at);
        Ok(streams)
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// Message `index`, as engine commands.
    pub fn send(&mut self, index: usize, out: &mut impl FnMut(Command)) -> bool {
        let Message { stream, bytes, .. } = self.messages[index];
        let heard = (0x80..0xF0).contains(&bytes[0]);
        if heard {
            self.parsers[stream].message(bytes, -1, out);
        }
        heard
    }
}

fn read_message(message: &Value, frames: usize) -> Option<(usize, [u8; 3])> {
    let [at, status, d1, d2] = message.as_array()?.as_slice() else { return None };
    let at = usize::try_from(at.as_u64()?).ok().filter(|&at| at < frames)?;
    let status = u8::try_from(status.as_u64()?).ok()?;
    let data = |value: &Value| u8::try_from(value.as_u64()?).ok().filter(|&byte| byte < 0x80);
    Some((at, [status, data(d1)?, data(d2)?]))
}

fn changes_parser_later(script: &Value, block: &str) -> Result<bool, String> {
    for op in script.as_array().into_iter().flatten() {
        let sets = json::text_or(op, "op", "")? == "set"
            && json::text_or(op, "block", "")? == block
            && matches!(json::text_or(op, "param", "")?, "mpe" | "bendRange");
        if sets && json::number_or(op, "atSample", 0.0)? > 0.0 {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Clone, Copy, Default)]
struct HeldNote {
    pressure: Option<f64>,
    slide: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct ExpressionPoint {
    at: usize,
    pub pressure: Option<f64>,
    pub slide: Option<f64>,
}

/// The mean pressure and slide of the notes the streams hold, over time.
#[derive(Default)]
pub struct ExpressionTrack {
    held: BTreeMap<(BlockId, i32, u8), HeldNote>,
    points: Vec<ExpressionPoint>,
}

impl ExpressionTrack {
    pub fn apply(&mut self, command: &Command) {
        let key = (command.id, command.x as i32, command.param);
        match command.kind {
            CommandKind::NoteOn => {
                self.held.insert(key, HeldNote::default());
            }
            CommandKind::NoteOff => {
                self.held.remove(&key);
            }
            CommandKind::NoteExpression => {
                let Some(note) = self.held.get_mut(&key) else { return };
                if command.y == f64::from(Expression::Pressure as u8) {
                    note.pressure = Some(command.value);
                } else if command.y == f64::from(Expression::Slide as u8) {
                    note.slide = Some(command.value);
                }
            }
            _ => {}
        }
    }

    pub fn mark(&mut self, at: usize) {
        let mean = |field: fn(&HeldNote) -> Option<f64>| {
            let values: Vec<f64> = self.held.values().filter_map(field).collect();
            let sum = values.iter().fold(0.0, |sum, value| sum + value);
            (!values.is_empty()).then(|| sum / values.len() as f64)
        };
        let (pressure, slide) = (mean(|note| note.pressure), mean(|note| note.slide));
        self.points.push(ExpressionPoint { at, pressure, slide });
    }

    pub fn at(&self, sample: usize) -> Option<&ExpressionPoint> {
        self.points[..self.points.partition_point(|point| point.at <= sample)].last()
    }
}
