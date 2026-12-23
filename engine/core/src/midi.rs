//! MIDI and MPE to engine notes (PLUGIN-0004), one parser per MIDI Input block. Mirrored in
//! web/src/input/mpe.ts; both run the streams in tests/mpe.
use crate::block::Block;
use crate::command::{Command, Expression};
use crate::config::{BlockId, INVALID_BLOCK};
use crate::generated::BlockType;
use crate::generated::param::input_midi_controller as midi_input;

const KEYS: usize = 128;
const LOWER_MASTER: usize = 0;
const UPPER_MASTER: usize = 15;
const BEND_CENTRE: i32 = 8192;

/// Bend ranges are in semitones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MpeSettings {
    pub mpe: bool,
    pub member_bend_range: f64,
    pub plain_bend_range: f64,
}

impl Default for MpeSettings {
    fn default() -> Self {
        Self { mpe: false, member_bend_range: 48.0, plain_bend_range: 2.0 }
    }
}

impl MpeSettings {
    pub fn of(block: &Block) -> Self {
        Self {
            mpe: block.params[midi_input::MPE] != 0.0,
            member_bend_range: block.params[midi_input::BEND_RANGE],
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Channel {
    held: [bool; KEYS],
    bend: i32,
    pressure: Option<f64>,
    slide: Option<f64>,
    /// The registered parameter that data entry sets: (MSB, LSB).
    parameter: (u8, u8),
}

impl Default for Channel {
    fn default() -> Self {
        Self { held: [false; KEYS], bend: 0, pressure: None, slide: None, parameter: (127, 127) }
    }
}

impl Channel {
    fn bend(&self) -> f64 {
        f64::from(self.bend) / f64::from(BEND_CENTRE)
    }

    fn held_keys(&self) -> impl Iterator<Item = u8> + use<> {
        let held = self.held;
        (0u8..).zip(held).filter_map(|(key, on)| on.then_some(key))
    }
}

/// With MPE on, notes follow their own channel's bend, pressure and slide, plus their zone master's
/// bend. Without it the pitch wheel bends every note on its channel.
#[derive(Clone, Copy, Debug)]
pub struct MpeParser {
    settings: MpeSettings,
    target: BlockId,
    controller: BlockType,
    channels: [Channel; 16],
    /// Until a zone is configured, a lower zone of 15 is assumed, the usual default.
    lower_members: usize,
    upper_members: usize,
    member_range: Option<f64>,
    /// Lower, then upper.
    master_ranges: [f64; 2],
}

impl MpeParser {
    pub fn new(target: BlockId) -> Self {
        Self {
            settings: MpeSettings::default(),
            target,
            controller: BlockType::InputMidiController,
            channels: [Channel::default(); 16],
            lower_members: 15,
            upper_members: 0,
            member_range: None,
            master_ranges: [2.0; 2],
        }
    }

    pub fn set_settings(&mut self, settings: MpeSettings) {
        self.settings = settings;
    }

    /// One MIDI 1.0 message at engine sample `at` (−1: now), as engine commands.
    pub fn message(&mut self, [status, d1, d2]: [u8; 3], at: i64, out: &mut impl FnMut(Command)) {
        let ch = usize::from(status & 0x0F);
        let key = usize::from(d1) % KEYS;
        let amount = f64::from(d2) / 127.0;
        let mpe = self.settings.mpe;
        match status & 0xF0 {
            0x90 if d2 > 0 => self.note_on(ch, d1, amount, at, out),
            0x80 | 0x90 => {
                let channel = &mut self.channels[ch];
                channel.held[key] = false;
                // The next note starts fresh, not at the 0 its predecessor was released with.
                if !channel.held.contains(&true) {
                    channel.pressure = None;
                }
                out(self.note_off(ch, d1, at));
            }
            0xE0 => {
                self.channels[ch].bend = (i32::from(d2) << 7 | i32::from(d1)) - BEND_CENTRE;
                if mpe && self.is_master(ch) {
                    self.for_zone_members(ch, |member| self.bend_notes(member, at, out));
                }
                self.bend_notes(ch, at, out);
            }
            0xD0 if mpe => {
                let pressure = f64::from(d1) / 127.0;
                self.channels[ch].pressure = Some(pressure);
                self.express_held(ch, Expression::Pressure, pressure, at, out);
            }
            0xA0 if mpe && self.channels[ch].held[key] => {
                out(self.express(ch, d1, Expression::Pressure, amount, at));
            }
            0xB0 => self.control_change(ch, d1, d2, at, out),
            _ => {}
        }
    }

    fn note_on(
        &mut self,
        ch: usize,
        key: u8,
        velocity: f64,
        at: i64,
        out: &mut impl FnMut(Command),
    ) {
        self.channels[ch].held[usize::from(key) % KEYS] = true;
        let note = Command::note_on(self.controller, key, velocity);
        out(note.to(self.target).on_channel(ch as i32).at(at));
        let bend = self.bend_of(ch);
        if self.settings.mpe || bend != 0.0 {
            out(self.express(ch, key, Expression::Bend, bend, at));
        }
        if !self.settings.mpe {
            return;
        }
        let Channel { pressure, slide, .. } = self.channels[ch];
        for (dimension, value) in [(Expression::Pressure, pressure), (Expression::Slide, slide)] {
            if let Some(value) = value {
                out(self.express(ch, key, dimension, value, at));
            }
        }
    }

    fn control_change(
        &mut self,
        ch: usize,
        control: u8,
        value: u8,
        at: i64,
        out: &mut impl FnMut(Command),
    ) {
        match control {
            74 if self.settings.mpe => {
                let slide = f64::from(value) / 127.0;
                self.channels[ch].slide = Some(slide);
                self.express_held(ch, Expression::Slide, slide, at, out);
            }
            101 => self.channels[ch].parameter.0 = value,
            100 => self.channels[ch].parameter.1 = value,
            6 => self.data_entry(ch, value),
            123 => {
                for key in self.channels[ch].held_keys() {
                    self.channels[ch].held[usize::from(key)] = false;
                    out(self.note_off(ch, key, at));
                }
            }
            _ => {}
        }
    }

    fn note_off(&self, ch: usize, key: u8, at: i64) -> Command {
        Command::note_off(self.controller, key).to(self.target).on_channel(ch as i32).at(at)
    }

    fn express(&self, ch: usize, key: u8, dimension: Expression, value: f64, at: i64) -> Command {
        let command = Command::note_expression(self.controller, key, dimension, value);
        command.to(self.target).on_channel(ch as i32).at(at)
    }

    fn express_held(
        &self,
        ch: usize,
        dimension: Expression,
        value: f64,
        at: i64,
        out: &mut impl FnMut(Command),
    ) {
        for key in self.channels[ch].held_keys() {
            out(self.express(ch, key, dimension, value, at));
        }
    }

    fn bend_notes(&self, ch: usize, at: i64, out: &mut impl FnMut(Command)) {
        self.express_held(ch, Expression::Bend, self.bend_of(ch), at, out);
    }

    fn is_master(&self, ch: usize) -> bool {
        (ch == LOWER_MASTER && self.lower_members > 0)
            || (ch == UPPER_MASTER && self.upper_members > 0)
    }

    fn for_zone_members(&self, master: usize, mut each: impl FnMut(usize)) {
        if master == LOWER_MASTER {
            (1..=self.lower_members).for_each(&mut each);
        } else {
            (0..self.upper_members).for_each(|i| each(UPPER_MASTER - 1 - i));
        }
    }

    fn master_of(&self, ch: usize) -> Option<usize> {
        if self.lower_members > 0 && (1..=self.lower_members).contains(&ch) {
            Some(LOWER_MASTER)
        } else if self.upper_members > 0 && (15 - self.upper_members..15).contains(&ch) {
            Some(UPPER_MASTER)
        } else {
            None
        }
    }

    fn master_bend(&self, master: usize) -> f64 {
        self.channels[master].bend() * self.master_ranges[usize::from(master != LOWER_MASTER)]
    }

    /// In semitones.
    fn bend_of(&self, ch: usize) -> f64 {
        let bend = self.channels[ch].bend();
        if !self.settings.mpe {
            return bend * self.settings.plain_bend_range;
        }
        if self.is_master(ch) {
            return self.master_bend(ch);
        }
        let own = bend * self.member_range.unwrap_or(self.settings.member_bend_range);
        own + self.master_of(ch).map_or(0.0, |master| self.master_bend(master))
    }

    fn data_entry(&mut self, ch: usize, value: u8) {
        const PITCH_BEND_RANGE: (u8, u8) = (0, 0);
        const MPE_CONFIGURATION: (u8, u8) = (0, 6);
        let range = f64::from(value);
        match self.channels[ch].parameter {
            MPE_CONFIGURATION => self.configure_zone(ch, usize::from(value).min(15)),
            PITCH_BEND_RANGE if !self.settings.mpe => self.settings.plain_bend_range = range,
            PITCH_BEND_RANGE if self.is_master(ch) => {
                self.master_ranges[usize::from(ch != LOWER_MASTER)] = range;
            }
            PITCH_BEND_RANGE => self.member_range = Some(range),
            _ => {}
        }
    }

    fn configure_zone(&mut self, master: usize, members: usize) {
        if master == LOWER_MASTER {
            self.lower_members = members;
            self.upper_members = self.upper_members.min(15 - members);
        } else if master == UPPER_MASTER {
            self.upper_members = members;
            self.lower_members = self.lower_members.min(15 - members);
        } else {
            return;
        }
        self.master_ranges[usize::from(master != LOWER_MASTER)] = 2.0;
        self.member_range = None;
    }
}

const MAX_INPUTS: usize = 8;

/// Host MIDI to every MIDI Input block, each with its own settings. Fixed capacity: safe on the
/// audio thread.
#[derive(Clone, Debug)]
pub struct MidiRouter {
    parsers: [MpeParser; MAX_INPUTS],
    count: usize,
}

impl Default for MidiRouter {
    fn default() -> Self {
        Self { parsers: [MpeParser::new(INVALID_BLOCK); MAX_INPUTS], count: 0 }
    }
}

impl MidiRouter {
    /// Follows the patch's MIDI Input blocks, keeping the state of those still there. Call once per
    /// audio block.
    pub fn sync(&mut self, blocks: &[Block]) {
        let inputs = blocks
            .iter()
            .filter(|block| block.alive && block.block_type == BlockType::InputMidiController);
        let known = self.parsers;
        let known = &known[..self.count];
        self.count = 0;
        for block in inputs.take(MAX_INPUTS) {
            let kept = known.iter().find(|parser| parser.target == block.id);
            let mut parser = kept.copied().unwrap_or_else(|| MpeParser::new(block.id));
            parser.set_settings(MpeSettings::of(block));
            self.parsers[self.count] = parser;
            self.count += 1;
        }
    }

    pub fn message(&mut self, bytes: [u8; 3], at: i64, out: &mut impl FnMut(Command)) {
        for parser in &mut self.parsers[..self.count] {
            parser.message(bytes, at, out);
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}
