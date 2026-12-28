//! What a host sends the engine.
use crate::config::{BlockId, INVALID_BLOCK};
use crate::generated::BlockType;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommandKind {
    #[default]
    AddBlock,
    RemoveBlock,
    MoveBlock,
    SetParam,
    NoteOn,
    NoteOff,
    SetMaster,
    Press,
    NoteExpression,
    Tempo,
    WorldPower,
    Relink,
    Reset,
    SafetyLimit,
}

impl CommandKind {
    pub fn from_index(index: i32) -> Option<Self> {
        const ALL: [CommandKind; 14] = [
            CommandKind::AddBlock,
            CommandKind::RemoveBlock,
            CommandKind::MoveBlock,
            CommandKind::SetParam,
            CommandKind::NoteOn,
            CommandKind::NoteOff,
            CommandKind::SetMaster,
            CommandKind::Press,
            CommandKind::NoteExpression,
            CommandKind::Tempo,
            CommandKind::WorldPower,
            CommandKind::Relink,
            CommandKind::Reset,
            CommandKind::SafetyLimit,
        ];
        ALL.get(usize::try_from(index).ok()?).copied()
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expression {
    Bend = 0,
    Pressure = 1,
    Slide = 2,
}

/// Flat, so it crosses the queue and the FFI as it is. Each constructor says what its fields hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub kind: CommandKind,
    pub id: BlockId,
    pub block_type: BlockType,
    pub x: f64,
    pub y: f64,
    pub param: u8,
    pub value: f64,
    /// Applies at the first tick boundary at or after this sample; negative: as soon as possible.
    pub at_sample: i64,
    /// Set by the engine only (UI-0012): a note from outside a Stage reaches every controller of
    /// the inner world except those of `block_type`, which heard it already.
    pub outside: bool,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            kind: CommandKind::AddBlock,
            id: INVALID_BLOCK,
            block_type: BlockType::ALL[0],
            x: 0.0,
            y: 0.0,
            param: 0,
            value: 0.0,
            at_sample: -1,
            outside: false,
        }
    }
}

impl Command {
    fn of(kind: CommandKind) -> Self {
        Self { kind, ..Self::default() }
    }

    pub fn at(self, sample: i64) -> Self {
        Self { at_sample: sample, ..self }
    }

    /// The controller block a note is for; without one, every controller of its type hears it.
    pub fn to(self, id: BlockId) -> Self {
        Self { id, ..self }
    }

    /// A note's MIDI channel, 0–15: its own channel under MPE (PLUGIN-0004).
    pub fn on_channel(self, channel: i32) -> Self {
        Self { x: f64::from(channel), ..self }
    }

    pub fn add(id: BlockId, block_type: BlockType, x: f64, y: f64) -> Self {
        Self { id, block_type, x, y, ..Self::of(CommandKind::AddBlock) }
    }

    pub fn remove(id: BlockId) -> Self {
        Self { id, ..Self::of(CommandKind::RemoveBlock) }
    }

    pub fn move_to(id: BlockId, x: f64, y: f64) -> Self {
        Self { id, x, y, ..Self::of(CommandKind::MoveBlock) }
    }

    pub fn set_param(id: BlockId, param: usize, value: f64) -> Self {
        Self { id, param: param as u8, value, ..Self::of(CommandKind::SetParam) }
    }

    /// `velocity` 0–1.
    pub fn note_on(controller: BlockType, note: u8, velocity: f64) -> Self {
        let command = Self::of(CommandKind::NoteOn);
        Self { block_type: controller, param: note, value: velocity, ..command }
    }

    pub fn note_off(controller: BlockType, note: u8) -> Self {
        Self { block_type: controller, param: note, ..Self::of(CommandKind::NoteOff) }
    }

    /// Bend in semitones; pressure and slide 0–1.
    pub fn note_expression(controller: BlockType, note: u8, dim: Expression, value: f64) -> Self {
        let y = f64::from(dim as u8);
        let command = Self::of(CommandKind::NoteExpression);
        Self { block_type: controller, param: note, y, value, ..command }
    }

    /// Keeps counting beats at a new tempo.
    pub fn tempo(bpm: f64) -> Self {
        Self::tempo_at_beat(bpm, -1.0, false)
    }

    /// The position now, in quarter notes. `transport_start`: the DAW's transport just started, so
    /// the world resyncs to it (SIMULATION-0003).
    pub fn tempo_at_beat(bpm: f64, beat: f64, transport_start: bool) -> Self {
        let y = if transport_start { 1.0 } else { 0.0 };
        Self { value: bpm, x: beat, y, ..Self::of(CommandKind::Tempo) }
    }

    pub fn safety_limit(on: bool) -> Self {
        Self { value: f64::from(u8::from(on)), ..Self::of(CommandKind::SafetyLimit) }
    }

    /// Linear gain.
    pub fn set_master(gain: f64) -> Self {
        Self { value: gain, ..Self::of(CommandKind::SetMaster) }
    }

    /// The app's POWER switch. Off, particles in flight vanish unless `keep_particles` (a Stage's
    /// Keep Particles).
    pub fn world_power(on: bool, keep_particles: bool) -> Self {
        let x = f64::from(u8::from(keep_particles));
        Self { value: f64::from(u8::from(on)), x, ..Self::of(CommandKind::WorldPower) }
    }

    /// Two connected blocks count as connected now (SPEC-CONNECTIONS-PROXIMITY R4a): patch loaders
    /// replay a saved `connectionOrder` with it.
    pub fn relink(a: BlockId, b: BlockId) -> Self {
        Self { id: a, value: f64::from(b), ..Self::of(CommandKind::Relink) }
    }

    /// A Counter goes back to step 1; with `INVALID_BLOCK` the world starts over (R1b).
    pub fn reset(id: BlockId) -> Self {
        Self { id, ..Self::of(CommandKind::Reset) }
    }

    /// The pointer is held on a source, or let go.
    pub fn press(id: BlockId, down: bool) -> Self {
        Self { id, value: f64::from(u8::from(down)), ..Self::of(CommandKind::Press) }
    }
}
