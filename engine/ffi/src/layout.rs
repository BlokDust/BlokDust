//! The C++ structs of engine/include/blokdust, field for field.
use blokdust_engine::block::{Block, Voice};
use blokdust_engine::config::VOICES;
use blokdust_engine::generated::MAX_PARAMS;
use blokdust_engine::{Beam, BlockType, Command, CommandKind, Event, Monitor, Particle, Playhead};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawCommand {
    kind: u8,
    id: u32,
    block_type: u16,
    x: f64,
    y: f64,
    param: u8,
    value: f64,
    at_sample: i64,
    outside: bool,
}

impl RawCommand {
    /// None if its kind or block type is unknown.
    pub fn command(&self) -> Option<Command> {
        Some(Command {
            kind: CommandKind::from_index(self.kind.into())?,
            id: self.id,
            block_type: BlockType::from_index(self.block_type.into())?,
            x: self.x,
            y: self.y,
            param: self.param,
            value: self.value,
            at_sample: self.at_sample,
            outside: self.outside,
        })
    }
}

impl From<Command> for RawCommand {
    fn from(command: Command) -> Self {
        Self {
            kind: command.kind as u8,
            id: command.id,
            block_type: command.block_type as u16,
            x: command.x,
            y: command.y,
            param: command.param,
            value: command.value,
            at_sample: command.at_sample,
            outside: command.outside,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawVoice {
    active: bool,
    sounding: bool,
    controller: u32,
    key: i32,
    channel: i32,
    glide_left: i32,
    pitch: f64,
    offset: f64,
}

impl RawVoice {
    fn of(voice: &Voice) -> Self {
        Self {
            active: voice.active,
            sounding: voice.envelope.active(),
            controller: voice.controller,
            key: voice.key,
            channel: voice.channel,
            glide_left: voice.glide_left,
            pitch: voice.pitch,
            offset: voice.offset,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawBlock {
    pub alive: bool,
    gated: bool,
    arranged: bool,
    beam_on: bool,
    block_type: u16,
    id: u32,
    x: f64,
    y: f64,
    params: [f64; MAX_PARAMS],
    modulation_base: [f64; MAX_PARAMS],
    modulated: u32,
    power: i32,
    laser_power: i32,
    key_power: i32,
    pulse_delay_count: i32,
    counter_step: i32,
    mono_voice: i32,
    pool: i32,
    peak_voices: i32,
    voice_steals: u32,
    voices: [RawVoice; VOICES],
}

fn index(place: Option<usize>) -> i32 {
    place.map_or(-1, |place| place as i32)
}

impl RawBlock {
    pub fn of(block: &Block) -> Self {
        Self {
            alive: true,
            gated: block.gated(),
            arranged: block.arrangement.on,
            beam_on: block.beam_on,
            block_type: block.block_type as u16,
            id: block.id,
            x: block.x,
            y: block.y,
            params: block.params,
            modulation_base: block.modulation_base,
            modulated: block.modulated,
            power: block.power(),
            laser_power: block.laser_power,
            key_power: block.key_power,
            pulse_delay_count: block.pulse_delay_count as i32,
            counter_step: block.counter_step,
            mono_voice: index(block.mono_voice),
            pool: index(block.pool),
            peak_voices: block.peak_voices as i32,
            voice_steals: block.voice_steals,
            voices: std::array::from_fn(|voice| RawVoice::of(&block.voices[voice])),
        }
    }
}

pub const SIZES: [usize; 8] = [
    size_of::<RawCommand>(),
    size_of::<Event>(),
    size_of::<Particle>(),
    size_of::<Beam>(),
    size_of::<RawBlock>(),
    size_of::<RawVoice>(),
    size_of::<Playhead>(),
    size_of::<Monitor>(),
];
