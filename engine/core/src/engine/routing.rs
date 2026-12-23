//! The rewiring fade (SPEC-CONNECTIONS-PROXIMITY R5): chains that changed fade out on the old
//! routing, the routing switches, and the new ones fade in. Unchanged chains are never touched.
use super::{Engine, Fade};
use crate::block_set::BlockSet;
use crate::connections::Chains;

fn changed_chains(from: &Chains, to: &Chains) -> BlockSet {
    let mut changed = BlockSet::EMPTY;
    for chain in 0..from.len() {
        changed.set(chain, !from.unchanged_in(chain, to));
    }
    changed
}

impl Engine {
    fn switch_routing(&mut self) {
        self.fading_chains = changed_chains(&self.chains, &self.audio_chains);
        self.audio_chains.clone_from(&self.chains);
        self.fade_position = 0;
        self.fade = if self.fading_chains.any() { Fade::In } else { Fade::Idle };
    }

    pub(super) fn begin_routing_fade(&mut self) {
        self.routing_dirty = false;
        // Already fading out: the switch will take the latest chains.
        if self.fade == Fade::Out {
            return;
        }
        let changed = changed_chains(&self.audio_chains, &self.chains);
        if !changed.any() {
            self.switch_routing();
            return;
        }
        // Reverses a fade-in in progress without a jump.
        self.fade_position =
            if self.fade == Fade::In { self.fade_length - self.fade_position } else { 0 };
        self.fading_chains = changed;
        self.fade = Fade::Out;
    }

    pub(super) fn advance_fade(&mut self, samples: usize) {
        if self.fade == Fade::Idle {
            return;
        }
        self.fade_position += samples as i32;
        if self.fade_position < self.fade_length {
            return;
        }
        if self.fade == Fade::Out {
            self.switch_routing();
        } else {
            self.fade = Fade::Idle;
            self.fade_position = 0;
            self.fading_chains = BlockSet::EMPTY;
        }
    }
}
