use super::Engine;
use crate::block::Block;
use crate::block_set::BlockSet;
use crate::config::{BlockId, EVENT_LOG_CAPACITY, INVALID_BLOCK};
use crate::connections::{Chains, ConnectionGraph};
use crate::events::{Beam, Event, EventKind};
use crate::generated::{BlockKind, BlockType};

impl Engine {
    pub fn sample_clock(&self) -> i64 {
        self.sample
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn sample_rate(&self) -> i32 {
        self.sample_rate
    }

    /// v1's Settings, Master Volume, as linear gain.
    pub fn master_gain(&self) -> f64 {
        self.master_gain
    }

    pub fn particles(&self) -> &[crate::block::Particle] {
        &self.particles
    }

    pub fn beams(&self) -> &[Beam] {
        &self.beams
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    /// Hosts that stream events drain them every block.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Every slot, alive or not.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.slot_of(id).map(|slot| &self.blocks[slot])
    }

    pub fn chains(&self) -> &Chains {
        &self.chains
    }

    pub fn graph(&self) -> &ConnectionGraph {
        &self.graph
    }

    pub fn connected(&self, a: BlockId, b: BlockId) -> bool {
        match (self.slot_of(a), self.slot_of(b)) {
            (Some(a), Some(b)) => self.graph.connected(a, b),
            _ => false,
        }
    }

    pub fn slot_of(&self, id: BlockId) -> Option<usize> {
        if id == INVALID_BLOCK {
            return None;
        }
        let mut slots = self.order.iter().map(|&slot| usize::from(slot));
        slots.find(|&slot| self.blocks[slot].id == id)
    }

    /// The `k`th block's slot, by creation.
    #[inline(always)]
    pub(super) fn slot_at(&self, k: usize) -> usize {
        usize::from(self.order[k])
    }

    #[inline(always)]
    pub(super) fn block_at(&mut self, k: usize) -> &mut Block {
        &mut self.blocks[usize::from(self.order[k])]
    }

    /// The blocks of `row`, by creation.
    pub(super) fn linked<'a>(&'a self, row: &'a BlockSet) -> impl Iterator<Item = &'a Block> {
        let slots = self.order.iter().map(|&slot| usize::from(slot));
        slots.filter(|&slot| row.contains(slot)).map(|slot| &self.blocks[slot])
    }

    pub(super) fn controllers(&self, slot: usize) -> impl Iterator<Item = &Block> {
        let linked = self.linked(self.graph.row(slot));
        linked.filter(|block| block.kind == BlockKind::Controller)
    }

    /// The last block of a type in a source's chain, which is the one that counts.
    pub(super) fn last_in_chain(&self, slot: usize, block_type: BlockType) -> Option<usize> {
        let members = self.chains.around(slot).iter().map(|&member| usize::from(member));
        members.rev().find(|&member| self.blocks[member].block_type == block_type)
    }

    pub(super) fn log(&mut self, kind: EventKind, block: BlockId, other: BlockId) {
        if self.events.len() >= EVENT_LOG_CAPACITY {
            self.dropped_events += 1;
            return;
        }
        let (sample, tick) = (self.sample, self.tick);
        self.events.push(Event { sample, tick, kind, block, other });
    }
}
