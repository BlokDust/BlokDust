use crate::json::{integer_or, number_or, param_value, text_or};
use crate::{Loaded, param_index};
use blokdust_engine::{BlockType, Command, Expression};
use serde_json::Value;

/// Appends timeline edits, `[{atSample, op, block, …}]`, for tests and offline renders. Commands
/// end up in the order they are due, as the engine's queue needs.
pub fn load_script(script: &Value, loaded: &mut Loaded) -> Result<(), String> {
    for op in script.as_array().ok_or("script must be an array")? {
        let at = integer_or(op, "atSample", -1)?;
        match text_or(op, "op", "")? {
            "add" => loaded.add_block(op.get("block").unwrap_or(&Value::Null), at)?,
            "tempo" => {
                let (bpm, beat) = (number_or(op, "bpm", 120.0)?, number_or(op, "beat", -1.0)?);
                loaded.commands.push(Command::tempo_at_beat(bpm, beat, false).at(at));
            }
            kind @ ("noteOn" | "noteOff" | "expression") => {
                loaded.commands.push(note(kind, op)?.at(at));
            }
            kind => edit(kind, op, at, loaded)?,
        }
    }
    loaded.commands.sort_by_key(|command| command.at_sample.max(-1));
    Ok(())
}

/// Heard by every controller of a type, MIDI Input unless it says otherwise.
fn note(kind: &str, op: &Value) -> Result<Command, String> {
    let controller = BlockType::find(text_or(op, "controller", "input.midi-controller")?)
        .ok_or("bad controller type")?;
    let note = integer_or(op, "note", 60)? as u8;
    let channel = integer_or(op, "channel", 0)? as i32;
    let command = match kind {
        "noteOn" => Command::note_on(controller, note, number_or(op, "velocity", 1.0)?),
        "noteOff" => Command::note_off(controller, note),
        _ => {
            let dimension = match text_or(op, "dim", "")? {
                "bend" => Expression::Bend,
                "pressure" => Expression::Pressure,
                "slide" => Expression::Slide,
                other => return Err(format!("bad expression dim {other}")),
            };
            let value = number_or(op, "value", 0.0)?;
            Command::note_expression(controller, note, dimension, value)
        }
    };
    Ok(command.on_channel(channel))
}

fn edit(kind: &str, op: &Value, at: i64, loaded: &mut Loaded) -> Result<(), String> {
    let key = text_or(op, "block", "")?;
    let id = *loaded.ids.get(key).ok_or_else(|| format!("script refers to unknown block {key}"))?;
    let command = match kind {
        "move" => Command::move_to(id, number_or(op, "x", 0.0)?, number_or(op, "y", 0.0)?),
        "remove" => Command::remove(id),
        "set" => {
            let param = text_or(op, "param", "")?;
            let index = loaded.type_of(id).and_then(|own| param_index(own, param));
            let value = op.get("value").and_then(param_value);
            let (index, value) = index.zip(value).ok_or_else(|| format!("bad set op for {key}"))?;
            Command::set_param(id, index, value)
        }
        _ => return Err(format!("unknown script op {kind}")),
    };
    loaded.commands.push(command.at(at));
    Ok(())
}
