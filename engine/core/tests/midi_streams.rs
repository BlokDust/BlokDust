//! PLUGIN-0004: the parser on the streams in tests/mpe, which web/src/input/mpe.ts also runs.
use blokdust_engine::midi::{MpeParser, MpeSettings};
use blokdust_engine::{Command, CommandKind};
use serde_json::Value;
use std::path::Path;

fn byte(message: &Value, index: usize) -> u8 {
    message[index].as_u64().unwrap() as u8
}

fn check(command: &Command, want: &Value) {
    let kind = want[1].as_str().unwrap();
    assert_eq!(command.id, 7);
    assert_eq!(command.at_sample, want[0].as_i64().unwrap());
    assert_eq!(i64::from(command.param), want[2].as_i64().unwrap());
    assert_eq!(command.x as i64, want[3].as_i64().unwrap());
    let expected = match kind {
        "on" => CommandKind::NoteOn,
        "off" => CommandKind::NoteOff,
        _ => CommandKind::NoteExpression,
    };
    assert_eq!(command.kind, expected);
    let dimension = ["bend", "pressure", "slide"].iter().position(|name| *name == kind);
    if let Some(dimension) = dimension {
        assert_eq!(command.y as usize, dimension);
    }
    if kind != "off" {
        assert!((command.value - want[4].as_f64().unwrap()).abs() < 1e-12);
    }
}

#[test]
fn recorded_streams_give_exactly_the_expected_commands() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/mpe");
    let files = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut streams = 0;
    for file in files.filter(|path| path.extension().is_some_and(|kind| kind == "json")) {
        streams += 1;
        let stream: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let mpe = stream["settings"]["mpe"].as_bool().unwrap_or(false);
        let mut parser = MpeParser::new(7);
        parser.set_settings(MpeSettings { mpe, ..MpeSettings::default() });
        let mut commands = Vec::new();
        for message in stream["messages"].as_array().unwrap() {
            let bytes = [byte(message, 1), byte(message, 2), byte(message, 3)];
            let at = message[0].as_i64().unwrap();
            parser.message(bytes, at, &mut |command| commands.push(command));
        }
        let expected = stream["expect"].as_array().unwrap();
        assert_eq!(commands.len(), expected.len(), "{}", file.display());
        for (command, want) in commands.iter().zip(expected) {
            check(command, want);
        }
    }
    assert!(streams >= 3);
}
