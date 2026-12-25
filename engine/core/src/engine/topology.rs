//! What follows a change of connections.
use super::Engine;
use crate::block::{Block, Voicing};
use crate::block_set::BlockSet;
use crate::config::{INVALID_BLOCK, VOICES};
use crate::events::EventKind;
use crate::generated::BlockKind;
use crate::generated::BlockType;

impl Engine {
    pub(super) fn topology_changed(&mut self, slot: usize, before: &BlockSet) {
        let after = *self.graph.row(slot);
        let id = self.blocks[slot].id;
        for k in 0..self.order.len() {
            let other = self.slot_at(k);
            if before.contains(other) != after.contains(other) {
                let connected = after.contains(other);
                let kind = if connected { EventKind::Connect } else { EventKind::Disconnect };
                self.log(kind, id, self.blocks[other].id);
            }
        }
        self.chains.rebuild(&self.blocks, &self.graph, &self.order);
        self.routing_dirty = true;
        self.recompute_static_power();
        for k in 0..self.order.len() {
            self.refresh_voices(self.slot_at(k));
        }
        self.release_stage_notes();
    }

    /// Connected pairs as block ids, the oldest connection first (R4a: what a patch saves as its
    /// `connectionOrder`). Returns how many fit.
    pub fn connections(&mut self, pairs: &mut [[u32; 2]]) -> usize {
        let limit = pairs.len().min(self.pair_ages.capacity());
        self.pair_ages.clear();
        'slots: for (slot, block) in self.blocks.iter().enumerate() {
            if !block.alive {
                continue;
            }
            for other in self.graph.row(slot).iter().filter(|&other| other > slot) {
                if self.pair_ages.len() == limit {
                    break 'slots;
                }
                let since = self.graph.since(slot, other);
                self.pair_ages.push((since, slot as u16, other as u16));
            }
        }
        self.pair_ages.sort_unstable();
        for (pair, &(_, a, b)) in pairs.iter_mut().zip(&self.pair_ages) {
            *pair = [a, b].map(|slot| self.blocks[usize::from(slot)].id);
        }
        self.pair_ages.len()
    }

    /// A source's voices follow its controllers: as many as their polyphony needs, none for a
    /// controller no longer connected, and the pitch their transposition gives.
    pub(super) fn refresh_voices(&mut self, slot: usize) {
        if self.blocks[slot].kind != BlockKind::AudioSource {
            return;
        }
        let arranged = self.wants_arranged(slot);
        if arranged != self.blocks[slot].arrangement.on {
            self.release_all_voices(slot);
            let block = &mut self.blocks[slot];
            block.forget_mono();
            block.last_mono_voice = None;
            let arrangement = &mut block.arrangement;
            arrangement.key_count = 0;
            arrangement.random_note = None;
            arrangement.gate = false;
            arrangement.own_voicing = Voicing::default();
            arrangement.last_chord_count = 0;
            arrangement.on = arranged;
            // Power takes the source again on the next gate update.
            block.power_on = false;
        }
        if arranged {
            self.refresh_arranged(slot);
        } else {
            self.refresh_voice_count(slot);
            self.drop_disconnected_mono_keys(slot);
            self.release_disconnected_voices(slot);
        }
        for voice in 0..VOICES {
            if self.blocks[slot].voices[voice].active {
                self.set_pitch(slot, voice, 0.0);
            }
        }
        self.blocks[slot].update_note_power();
    }

    fn refresh_arranged(&mut self, slot: usize) {
        let granular = self.blocks[slot].block_type == BlockType::SourceGranular;
        self.blocks[slot].voice_count = if granular { 1 } else { self.poly_voices };
        let arrangement = self.blocks[slot].arrangement;
        let mut kept = 0;
        for mut key in arrangement.keys.into_iter().take(arrangement.key_count) {
            let Some(controller) = self.slot_of(key.held.controller) else { continue };
            if !self.graph.connected(slot, controller) {
                continue;
            }
            key.pitch_only = self.keys_set_pitch(&self.blocks[controller]);
            key.poly = self.poly_of(&self.blocks[controller]);
            self.blocks[slot].arrangement.keys[kept] = key;
            kept += 1;
        }
        self.blocks[slot].arrangement.key_count = kept;
        self.arrange(slot, None);
    }

    /// v1 CreateVoices and RemoveExtraVoices.
    fn refresh_voice_count(&mut self, slot: usize) {
        let poly = self.controllers(slot).any(|controller| self.poly_of(controller));
        let granular = self.blocks[slot].block_type == BlockType::SourceGranular;
        let count = if poly && !granular { self.poly_voices } else { 1 };
        if count < self.blocks[slot].voice_count {
            self.release_all_voices(slot);
            let block = &mut self.blocks[slot];
            block.forget_mono();
            block.last_mono_voice = None;
            block.power_on = false;
        }
        self.blocks[slot].voice_count = count;
    }

    fn drop_disconnected_mono_keys(&mut self, slot: usize) {
        let row = *self.graph.row(slot);
        let held = self.blocks[slot].mono_held;
        let mut kept = 0;
        for key in held.into_iter().take(self.blocks[slot].mono_held_count) {
            if self.linked(&row).any(|block| block.id == key.controller) {
                self.blocks[slot].mono_held[kept] = key;
                kept += 1;
            }
        }
        self.blocks[slot].mono_held_count = kept;
    }

    /// v1 DeactivateDisconnectedVoices; power takes back a mono voice it still needs.
    fn release_disconnected_voices(&mut self, slot: usize) {
        let row = *self.graph.row(slot);
        for index in 0..VOICES {
            let voice = self.blocks[slot].voices[index];
            if !voice.active
                || voice.controller == INVALID_BLOCK
                || self.linked(&row).any(|block| block.id == voice.controller)
            {
                continue;
            }
            if self.blocks[slot].mono_voice == Some(index) {
                if self.blocks[slot].source_power() > 0 {
                    self.give_to_power(slot, index);
                    continue;
                }
                self.blocks[slot].mono_voice = None;
            }
            self.release_voice(slot, index);
        }
    }

    pub(super) fn give_to_power(&mut self, slot: usize, index: usize) {
        let voice = &mut self.blocks[slot].voices[index];
        voice.controller = INVALID_BLOCK;
        voice.key = -1;
        self.set_pitch(slot, index, 0.0);
    }

    pub(super) fn recompute_static_power(&mut self) {
        for k in 0..self.order.len() {
            let block = self.block_at(k);
            block.static_power = 0;
            block.default_envelope_power = 0;
        }
        if !self.world_power {
            return;
        }
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let default_envelope = self.blocks[slot].powers_like_v1();
            if !default_envelope && !self.blocks[slot].switched_on() {
                continue;
            }
            for target in self.graph.row(slot).iter() {
                let target = &mut self.blocks[target];
                if target.kind.takes_power() {
                    target.static_power += 1;
                    target.default_envelope_power += i32::from(default_envelope);
                }
            }
        }
    }
}

impl Block {
    /// A Power that nothing cuts, or a Toggle that is on: what it holds plays the default envelope.
    fn powers_like_v1(&self) -> bool {
        match self.block_type {
            BlockType::PowerPower => self.gap_until == 0 && !self.beam_cut,
            BlockType::PowerToggle => self.on(crate::generated::param::power_toggle::LOGIC),
            _ => false,
        }
    }

    /// A Counter or Chance that is on (R2c, R2d).
    fn switched_on(&self) -> bool {
        let switches = matches!(self.block_type, BlockType::PowerCounter | BlockType::PowerChance);
        switches && self.counter_fired
    }

    fn forget_mono(&mut self) {
        self.mono_voice = None;
        self.mono_held_count = 0;
    }

    pub(super) fn update_note_power(&mut self) {
        let mut voices = self.voices.iter();
        let played = voices.any(|voice| voice.active && voice.controller != INVALID_BLOCK);
        self.note_power = i32::from(played);
    }
}
