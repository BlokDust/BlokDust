use crate::config::BlockId;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Emit,
    Hit,
    Absorb,
    Expire,
    GateOn,
    GateOff,
    Connect,
    Disconnect,
    Logic,
    /// A Chance's roll for a hit: it fired, or (`Block`) it did not.
    Pass,
    Block,
    /// A Prism turned a particle into its streams.
    Split,
}

impl EventKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Emit => "emit",
            Self::Hit => "hit",
            Self::Absorb => "absorb",
            Self::Expire => "expire",
            Self::GateOn => "gateOn",
            Self::GateOff => "gateOff",
            Self::Connect => "connect",
            Self::Disconnect => "disconnect",
            Self::Logic => "logic",
            Self::Pass => "pass",
            Self::Block => "block",
            Self::Split => "split",
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Absolute sample index, always a tick boundary.
    pub sample: i64,
    pub tick: u32,
    pub kind: EventKind,
    pub block: BlockId,
    /// The connection peer, the laser that hit, or 0.
    pub other: BlockId,
}

/// A laser beam for the UI (grid units).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beam {
    pub laser: BlockId,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Where a sampler voice or grain is playing, in seconds of the file.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Playhead {
    pub block: BlockId,
    pub seconds: f32,
}

/// Live readouts for a block's open options panel; what each value holds depends on the type.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Monitor {
    pub block: BlockId,
    pub values: [f32; 4],
}
