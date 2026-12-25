//! SPEC-ARCHITECTURE-ENGINE-SDK R6: replaying what is held gives a fresh parser the same state.
use super::HeldMidi;
use blokdust_engine::Command;
use blokdust_engine::midi::{MpeParser, MpeSettings};
use serde_json::Value;
use std::path::Path;

type Message = [u8; 3];

fn parser(mpe: bool) -> MpeParser {
    let mut parser = MpeParser::new(7);
    parser.set_settings(MpeSettings { mpe, ..MpeSettings::default() });
    parser
}

fn heard(parser: &mut MpeParser, messages: &[Message]) -> Vec<Command> {
    let mut commands = Vec::new();
    for &message in messages {
        parser.message(message, 0, &mut |command| commands.push(command));
    }
    commands
}

fn check_replay(messages: &[Message], mpe: bool) {
    for split in 0..=messages.len() {
        let (before, after) = messages.split_at(split);
        let (mut played, mut replayed) = (parser(mpe), parser(mpe));
        let mut held = HeldMidi::default();
        for &message in before {
            held.message(message);
        }
        heard(&mut played, before);
        let mut replay = Vec::new();
        held.replay(&mut |message| replay.push(message));
        heard(&mut replayed, &replay);
        let (want, got) = (heard(&mut played, after), heard(&mut replayed, after));
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "split at {split}");
    }
}

fn rpn(channel: u8, number: u8, value: u8) -> Vec<Message> {
    let status = 0xB0 | channel;
    vec![[status, 101, 0], [status, 100, number], [status, 6, value]]
}

#[test]
fn at_every_point_of_every_recorded_stream() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/mpe");
    let files = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut streams = 0;
    for file in files.filter(|path| path.extension().is_some_and(|kind| kind == "json")) {
        streams += 1;
        let stream: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let messages = stream["messages"].as_array().unwrap().iter();
        let messages: Vec<Message> =
            messages.map(|m| [1, 2, 3].map(|i| m[i].as_u64().unwrap() as u8)).collect();
        check_replay(&messages, stream["settings"]["mpe"].as_bool().unwrap_or(false));
    }
    assert!(streams >= 3);
}

#[test]
fn each_channel_keeps_its_rpn_selection() {
    let unselected = vec![[0xB1, 101, 127], [0xB1, 100, 127], [0xB1, 6, 40]];
    check_replay(&[rpn(1, 0, 12), unselected, vec![[0x91, 60, 100], [0xE1, 0, 80]]].concat(), true);
}

#[test]
fn zones_and_bend_ranges_stay_as_the_parser_keeps_them() {
    let play = vec![[0x9E, 60, 100], [0x96, 64, 100], [0xEF, 0, 100], [0xE0, 0, 100]];
    for changes in [
        [rpn(15, 6, 5), rpn(15, 0, 12), rpn(0, 6, 8)],
        [rpn(0, 6, 10), rpn(15, 6, 10), rpn(15, 6, 0)],
        [rpn(0, 0, 7), rpn(15, 6, 15), rpn(15, 6, 0)],
    ] {
        check_replay(&[changes.concat(), play.clone()].concat(), true);
    }
}

#[test]
fn notes_come_in_the_order_pressed_each_with_its_pressure() {
    let mut held = HeldMidi::default();
    for message in [
        [0x92, 67, 90],
        [0x91, 60, 100],
        [0xA2, 67, 30],
        [0xA1, 60, 50],
        [0xD1, 70, 0],
        [0x93, 64, 80],
    ] {
        held.message(message);
    }
    let mut notes = Vec::new();
    held.replay(&mut |message| {
        if matches!(message[0] & 0xF0, 0x90 | 0xA0) {
            notes.push(message);
        }
    });
    assert_eq!(notes, [[0x92, 67, 90], [0xA2, 67, 30], [0x91, 60, 100], [0x93, 64, 80]]);
}
