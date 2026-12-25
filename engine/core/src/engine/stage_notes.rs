//! Notes between worlds (UI-0012): a controller touching a Stage block plays the controllers inside
//! it, moved by its own octave.
use super::Engine;
use crate::block::Block;
use crate::command::{Command, CommandKind};
use crate::config::{BlockId, INVALID_BLOCK};
use crate::generated::BlockType;
use crate::generated::param::{input_computer_keyboard as keyboard, source_stage};
use crate::num::lround;

/// How Stage In plays: the settings of the controller outside that last sent a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OutsideKeys {
    pub glide: f64,
    pub poly: bool,
    pub pitch_only: bool,
}

impl Default for OutsideKeys {
    fn default() -> Self {
        Self { glide: 0.05, poly: true, pitch_only: false }
    }
}

const MAX_NOTES: usize = 32;

/// A key held into a Stage: as played, and as sent in, so it ends on the key it started on whatever
/// the octave does meanwhile.
#[derive(Clone, Copy, Debug, Default)]
struct StageNote {
    controller: BlockId,
    key: u8,
    channel: u8,
    sent: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StageNotes {
    held: [StageNote; MAX_NOTES],
    count: usize,
}

impl StageNotes {
    pub fn clear(&mut self) {
        self.count = 0;
    }

    fn find(&self, controller: BlockId, key: u8, channel: u8) -> Option<usize> {
        self.held[..self.count].iter().rposition(|note| {
            note.controller == controller && note.key == key && note.channel == channel
        })
    }

    /// False when full: the note stays out.
    fn hold(&mut self, note: StageNote) -> bool {
        let at = self.find(note.controller, note.key, note.channel).unwrap_or(self.count);
        if at == MAX_NOTES {
            return false;
        }
        self.held[at] = note;
        self.count = self.count.max(at + 1);
        true
    }

    fn remove(&mut self, at: usize) -> StageNote {
        self.count -= 1;
        let note = self.held[at];
        self.held[at] = self.held[self.count];
        note
    }
}

impl Engine {
    pub(super) fn forward_to_stage(&mut self, stage: usize, controller: usize, command: &Command) {
        let Some(place) = self.blocks[stage].pool else { return };
        let Some(mut inner) = self.stages[place] else { return };
        let outside = &self.blocks[controller];
        let channel = command.channel() as u8;
        // The type that heard it already; no controller is a Stage.
        let heard =
            if command.reaches_every_world() { command.block_type } else { BlockType::SourceStage };
        let mut forwarded = Command {
            outside: true,
            id: INVALID_BLOCK,
            block_type: heard,
            at_sample: -1,
            ..*command
        };
        if command.kind == CommandKind::NoteOn {
            let octaves = lround(outside.params[keyboard::TRANSPOSE]);
            let sent = i32::from(command.param).wrapping_add(octaves.wrapping_mul(12));
            forwarded.param = sent.clamp(0, 127) as u8;
            let note = StageNote {
                controller: outside.id,
                key: command.param,
                channel,
                sent: forwarded.param,
            };
            if self.stage_notes[place].hold(note) {
                inner.engine().set_outside_keys(OutsideKeys {
                    glide: self.glide_of(outside),
                    poly: self.poly_of(outside),
                    pitch_only: self.keys_set_pitch(outside),
                });
                inner.engine().apply_now(forwarded);
            }
            return;
        }
        let notes = &mut self.stage_notes[place];
        let Some(at) = notes.find(outside.id, command.param, channel) else { return };
        forwarded.param = notes.held[at].sent;
        if command.kind == CommandKind::NoteOff {
            notes.remove(at);
        }
        inner.engine().apply_now(forwarded);
    }

    /// A change re-sets the voices of what Stage In plays, as a switch would.
    fn set_outside_keys(&mut self, keys: OutsideKeys) {
        let glide = self.outside_keys.glide;
        let same = OutsideKeys { glide, ..keys } == self.outside_keys;
        self.outside_keys = keys;
        if !same {
            for k in 0..self.order.len() {
                self.refresh_voices(self.slot_at(k));
            }
        }
    }

    /// Notes held into a Stage by a controller that no longer touches it end there.
    pub(super) fn release_stage_notes(&mut self) {
        for k in 0..self.order.len() {
            let stage = self.slot_at(k);
            let block = &self.blocks[stage];
            let (BlockType::SourceStage, Some(place)) = (block.block_type, block.pool) else {
                continue;
            };
            let mut at = 0;
            while at < self.stage_notes[place].count {
                let controller = self.slot_of(self.stage_notes[place].held[at].controller);
                if controller.is_some_and(|slot| self.graph.connected(stage, slot)) {
                    at += 1;
                    continue;
                }
                let note = self.stage_notes[place].remove(at);
                if let Some(mut inner) = self.stages[place] {
                    let off = Command::note_off(BlockType::SourceStage, note.sent)
                        .on_channel(i32::from(note.channel));
                    inner.engine().apply_now(Command { outside: true, ..off });
                }
            }
        }
    }

    /// R13b: does a Stage keep its particles in flight when it loses power? Not while this world's
    /// POWER switch is off, which clears them everywhere.
    fn keeps_particles(&self, stage: &Block) -> bool {
        self.world_power && stage.on(source_stage::KEEP_PARTICLES)
    }

    /// A Stage block's power is its inner world's POWER switch.
    pub(super) fn power_stage(&mut self, slot: usize, on: bool) {
        let block = &self.blocks[slot];
        let command = Command::world_power(on, self.keeps_particles(block));
        if let Some(mut inner) = block.pool.and_then(|place| self.stages[place]) {
            inner.engine().apply_now(command);
        }
    }

    /// Gives a Stage block its inner world, or detaches it. From here both share one clock, tick
    /// grid and beat, so they tick together however the host cuts the timeline.
    pub fn attach_stage(&mut self, id: BlockId, inner: Option<crate::stages::StageLink>) -> bool {
        let Some(slot) = self.slot_of(id) else { return false };
        let block = &self.blocks[slot];
        let (BlockType::SourceStage, Some(place)) = (block.block_type, block.pool) else {
            return false;
        };
        let Some(mut link) = inner else {
            self.stages[place] = None;
            self.stage_notes[place].clear();
            return true;
        };
        if std::ptr::eq(link.address(), self) {
            return false;
        }
        let world = link.engine();
        if !world.inner || world.poly_voices != self.poly_voices {
            return false;
        }
        self.stage_notes[place].clear();
        world.host_input = self.host_input;
        world.sample = self.sample;
        world.tick = self.tick;
        world.grid_sample = self.grid_sample;
        world.grid_tick = self.grid_tick;
        world.tempo = self.tempo;
        world.beat = self.beat;
        world.world_power = true;
        world.apply(&Command::world_power(block.power_on, self.keeps_particles(block)));
        self.stages[place] = Some(link);
        true
    }

    pub fn stage(&self, id: BlockId) -> Option<crate::stages::StageLink> {
        let block = self.block(id).filter(|block| block.block_type == BlockType::SourceStage)?;
        block.pool.and_then(|place| self.stages[place])
    }
}
