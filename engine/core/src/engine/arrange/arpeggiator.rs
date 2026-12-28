use super::{Notes, Trigger};
use crate::block::ArrangedNote;
use crate::config::TICK_RATE;
use crate::engine::Engine;
use crate::generated::BlockType;
use crate::generated::param::fx_arpeggiator;
use crate::num::{choice, clamp, lround, max};

impl Engine {
    /// Plays one note at a time: timed, from its first note on the beat it is in; or per hit, where
    /// every trigger is the next note.
    pub(super) fn arpeggiate(
        &mut self,
        slot: usize,
        arpeggiator: usize,
        notes: &mut Notes,
        trigger: Option<Trigger>,
        started: bool,
    ) {
        use fx_arpeggiator::{OCTAVES, PATTERN, PER_HIT};
        let beat_slot = self.arp_slot(arpeggiator);
        let effect = &mut self.blocks[arpeggiator];
        let per_hit = effect.on(PER_HIT);
        let octaves = choice(effect.params[OCTAVES], 1, 3);
        let pattern = choice(effect.params[PATTERN], 0, 3);
        let advance = if per_hit { trigger.is_some() } else { self.arp_stepping };
        let restart = started && !per_hit;
        let random = (restart || advance).then(|| effect.rng.next_u32());
        let arrangement = &mut self.blocks[slot].arrangement;
        if let Some(random) = random {
            arrangement.arp_random = random;
        }
        if restart {
            arrangement.arp_step = 0;
            // This tick's own step makes it 0.
            arrangement.arp_ticks = -1;
            arrangement.arp_slot = beat_slot;
        } else if advance {
            arrangement.arp_step += 1;
        }
        notes.sort();
        let base = notes.count;
        for octave in 1..octaves {
            for i in 0..base {
                let note = notes.list[i];
                notes.push(ArrangedNote { offset: note.offset + 12.0 * f64::from(octave), ..note });
            }
        }
        let count = notes.count;
        let step = arrangement.arp_step.max(0) as usize;
        let at = match pattern {
            0 => step % count,
            1 => count - 1 - step % count,
            2 if count > 1 => {
                let there_and_back = 2 * count - 2;
                let at = step % there_and_back;
                if at < count { at } else { there_and_back - at }
            }
            3 => arrangement.arp_random as usize % count,
            _ => 0,
        };
        notes.list[0] = notes.list[at];
        notes.count = 1;
        // Each step is struck again.
        if advance {
            self.release_all_voices(slot);
        }
    }

    fn arp_slot(&self, arpeggiator: usize) -> i64 {
        let division = self.blocks[arpeggiator].params[fx_arpeggiator::DIVISION];
        (self.beat / max(1.0 / 64.0, division) + 1e-9).floor() as i64
    }

    /// Timed Arpeggiators move on, on the beat or at their own speed.
    pub(in crate::engine) fn step_arpeggiators(&mut self) {
        use fx_arpeggiator::{PER_HIT, SPEED, SYNC};
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let arrangement = &self.blocks[slot].arrangement;
            if !arrangement.on || !arrangement.gate {
                continue;
            }
            let Some(arpeggiator) = self.last_in_chain(slot, BlockType::FxArpeggiator) else {
                continue;
            };
            let effect = &self.blocks[arpeggiator];
            if effect.on(PER_HIT) {
                continue;
            }
            let step = if effect.on(SYNC) {
                let beat_slot = self.arp_slot(arpeggiator);
                let arrangement = &mut self.blocks[slot].arrangement;
                std::mem::replace(&mut arrangement.arp_slot, beat_slot) != beat_slot
            } else {
                let speed = clamp(effect.params[SPEED], 0.25, 60.0);
                let every = lround(f64::from(TICK_RATE) / speed).max(1);
                let arrangement = &mut self.blocks[slot].arrangement;
                arrangement.arp_ticks += 1;
                let due = arrangement.arp_ticks >= every;
                if due {
                    arrangement.arp_ticks = 0;
                }
                due
            };
            if step {
                self.arp_stepping = true;
                self.arrange(slot, None);
                self.arp_stepping = false;
            }
        }
    }
}
