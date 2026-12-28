//! Power and what hits do to the blocks that hold it (SPEC-SIMULATION-POWER-AND-PARTICLES).
use super::Engine;
use super::arrange::Trigger;
use super::voices::NoteOn;
use crate::block::Block;
use crate::config::*;
use crate::events::EventKind;
use crate::generated::param::{
    power_chance, power_counter, power_emitter, power_gate, power_laser, power_power, power_pulse,
    power_toggle,
};
use crate::generated::{BlockKind, BlockType};
use crate::num::{choice, clamp, lround};

impl Block {
    fn pulse(&mut self, tick: u32, ticks: i32) {
        if self.pulse_power < MAX_PULSES_PER_BLOCK {
            self.pulse_end_tick[self.pulse_power] = tick.wrapping_add(ticks.max(1) as u32);
            self.pulse_power += 1;
        }
    }

    /// Only hits hold this Emitter or Laser running (SIMULATION-0012).
    fn held_only_by_hits(&self) -> bool {
        if self.static_power != 0 || self.press_power != 0 || self.key_power != 0 {
            return false;
        }
        match self.block_type {
            BlockType::PowerLaser => !self.on(power_laser::SELF_POWERED_MODE),
            BlockType::PowerEmitter => !self.on(power_emitter::SELF_POWERED_MODE),
            _ => false,
        }
    }

    /// A pulse is about to reach what earlier hits hold: a source is struck again, an Emitter or
    /// Laser fires again (SIMULATION-0008, SIMULATION-0012).
    fn strike_again(&mut self) {
        self.restrike |= if self.kind == BlockKind::AudioSource {
            self.power_on
                && self.static_power == 0
                && self.laser_power == 0
                && self.press_power == 0
        } else {
            self.power() > 0 && self.held_only_by_hits()
        };
    }

    /// A beam fired again reaches a block it was already on (SIMULATION-0012).
    pub(super) fn beam_strike(&mut self) {
        self.restrike |= if self.kind == BlockKind::AudioSource {
            self.power_on && self.static_power == 0 && self.press_power == 0
        } else {
            self.held_only_by_hits()
        };
    }

    /// A Power that hits cut, rather than pass through (SIMULATION-0009).
    pub(super) fn gaps_on_hit(&self) -> bool {
        self.block_type == BlockType::PowerPower && self.on(power_power::CUT_BY_HITS)
    }

    /// A Counter takes one hit (R2c): the Euclidean pattern E(hits, steps) read from `rotate`,
    /// unless its steps were set by hand.
    fn advance_counter(&mut self) {
        use power_counter::{HITS, PATTERN, ROTATE, STEPS};
        let steps = choice(self.params[STEPS], 1, 16);
        let hits = choice(self.params[HITS], 0, steps);
        let rotate = choice(self.params[ROTATE], 0, 15);
        let step = self.counter_step % steps;
        let by_hand = self.params[PATTERN].round() as i64;
        self.counter_fired = if by_hand >= 0 {
            by_hand >> step & 1 != 0
        } else {
            (step + rotate) % steps * hits % steps < hits
        };
        self.counter_heard_step = step;
        self.counter_step = (step + 1) % steps;
    }
}

impl Engine {
    pub(super) fn logic_event(&mut self, slot: usize) {
        self.log(EventKind::Logic, self.blocks[slot].id, INVALID_BLOCK);
    }

    pub(super) fn particle_hit(&mut self, slot: usize) {
        if self.blocks[slot].kind == BlockKind::Logic {
            self.logic_hit(slot);
            return;
        }
        let tick = self.tick;
        self.blocks[slot].strike_again();
        self.blocks[slot].pulse(tick, PULSE_TICKS);
    }

    /// Plays a pulse-held source again, from its envelope's start (SIMULATION-0008).
    fn restrike(&mut self, slot: usize) {
        let block = &self.blocks[slot];
        if block.block_type == BlockType::SourceStage {
            return;
        }
        if block.arrangement.on {
            self.release_all_voices(slot);
            self.arrange(slot, Some(Trigger::Power));
            return;
        }
        // A key that has the voice keeps it.
        let Some(index) = block.mono_voice else { return };
        let voice = &block.voices[index];
        if voice.active && voice.controller == INVALID_BLOCK {
            self.blocks[slot].voices[index].trigger_tick = self.tick;
            self.trigger(slot, index, true);
        }
    }

    /// A Gate is open while a power block powers it (R5c, SIMULATION-0011); hits never switch it.
    pub(super) fn gate_open(&self, block: &Block) -> bool {
        let powered = self.world_power && block.static_power + block.pulse_power as i32 > 0;
        powered != block.on(power_gate::INVERT)
    }

    /// A particle cuts a Power for a hit's length; another starts the cut over.
    pub(super) fn power_gap(&mut self, slot: usize) {
        self.logic_event(slot);
        self.blocks[slot].gap_until = self.tick.wrapping_add(PULSE_TICKS as u32);
        self.recompute_static_power();
    }

    /// Powers whose gap is over give power again.
    pub(super) fn end_power_gaps(&mut self) {
        let tick = self.tick;
        let mut ended = false;
        for k in 0..self.order.len() {
            let block = self.block_at(k);
            if block.gap_until != 0 && tick >= block.gap_until {
                block.gap_until = 0;
                ended = true;
            }
        }
        if ended {
            self.recompute_static_power();
        }
    }

    pub(super) fn logic_hit(&mut self, slot: usize) {
        let was_on = self.blocks[slot].counter_fired;
        match self.blocks[slot].block_type {
            BlockType::PowerToggle => {
                let block = &mut self.blocks[slot];
                let on = block.on(power_toggle::LOGIC);
                block.params[power_toggle::LOGIC] = if on { 0.0 } else { 1.0 };
                self.logic_event(slot);
                self.recompute_static_power();
                return;
            }
            BlockType::PowerPulse => {
                self.logic_event(slot);
                self.pulse_hit(slot);
                return;
            }
            BlockType::PowerCounter => {
                self.logic_event(slot);
                self.blocks[slot].advance_counter();
            }
            BlockType::PowerChance => {
                self.logic_event(slot);
                let block = &mut self.blocks[slot];
                let roll = f64::from(block.rng.next_f32());
                block.counter_fired = roll < block.params[power_chance::CHANCE];
                let kind = if block.counter_fired { EventKind::Pass } else { EventKind::Block };
                self.log(kind, self.blocks[slot].id, INVALID_BLOCK);
            }
            _ => return,
        }
        if self.blocks[slot].counter_fired != was_on {
            self.recompute_static_power();
        }
    }

    /// With a Delay each hit waits on its own (R2b, SIMULATION-0010).
    fn pulse_hit(&mut self, slot: usize) {
        use power_pulse::{DELAY, DELAY_BEATS, SYNC};
        let (tick, tempo) = (self.tick, self.tempo);
        let block = &mut self.blocks[slot];
        let seconds = if block.on(SYNC) {
            block.params[DELAY_BEATS] * 60.0 / tempo
        } else {
            block.params[DELAY]
        };
        let ticks = lround(clamp(seconds, 0.0, 60.0) * f64::from(TICK_RATE));
        if ticks <= 0 {
            self.fire_pulse(slot);
        } else if block.pulse_delay_count < MAX_PULSE_DELAYS {
            block.pulse_fire_tick[block.pulse_delay_count] = tick.wrapping_add(ticks as u32);
            block.pulse_delay_count += 1;
        }
    }

    fn fire_pulse(&mut self, slot: usize) {
        use power_pulse::{PULSE_BEATS, PULSE_LENGTH, SYNC};
        let block = &self.blocks[slot];
        let seconds = if block.on(SYNC) {
            block.params[PULSE_BEATS] * 60.0 / self.tempo
        } else {
            block.params[PULSE_LENGTH]
        };
        let ticks = lround(seconds * f64::from(TICK_RATE));
        for target in self.graph.row(slot).iter() {
            let target = &mut self.blocks[target];
            if target.kind.takes_power() {
                target.strike_again();
                target.pulse(self.tick, ticks);
            }
        }
    }

    /// Pulses of power that end at this tick, then the delayed ones that start at it.
    pub(super) fn run_pulses(&mut self) {
        let tick = self.tick;
        for k in 0..self.order.len() {
            let block = self.block_at(k);
            let mut kept = 0;
            for i in 0..block.pulse_power {
                if block.pulse_end_tick[i] != tick {
                    block.pulse_end_tick[kept] = block.pulse_end_tick[i];
                    kept += 1;
                }
            }
            block.pulse_power = kept;
        }
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let block = &mut self.blocks[slot];
            let waiting = block.pulse_delay_count;
            let mut kept = 0;
            for i in 0..waiting {
                if block.pulse_fire_tick[i] != tick {
                    block.pulse_fire_tick[kept] = block.pulse_fire_tick[i];
                    kept += 1;
                }
            }
            block.pulse_delay_count = kept;
            for _ in kept..waiting {
                self.fire_pulse(slot);
            }
        }
    }

    /// Power holds a source's mono voice at the default note, as v1's AddPower did; losing it
    /// releases that voice unless a controller took it over.
    pub(super) fn update_gates(&mut self) {
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let block = &mut self.blocks[slot];
            if block.kind != BlockKind::AudioSource {
                continue;
            }
            let powered = block.source_power() > 0;
            let struck = std::mem::take(&mut block.restrike);
            if struck && powered && block.power_on {
                self.restrike(slot);
                continue;
            }
            if powered == block.power_on {
                continue;
            }
            block.power_on = powered;
            if block.block_type == BlockType::SourceStage {
                let id = block.id;
                let kind = if powered { EventKind::GateOn } else { EventKind::GateOff };
                self.log(kind, id, INVALID_BLOCK);
                self.power_stage(slot, powered);
            } else if block.arrangement.on {
                self.arrange(slot, powered.then_some(Trigger::Power));
            } else if powered {
                // v1: a source held by a Power or Toggle plays the default envelope.
                let envelope_from_chain = block.default_envelope_power == 0;
                let note = NoteOn {
                    controller: INVALID_BLOCK,
                    key: -1,
                    channel: 0,
                    poly: false,
                    glide: 0.0,
                    envelope_from_chain,
                    offset: 0.0,
                };
                self.voice_on(slot, &note);
            } else {
                self.voice_off(slot, INVALID_BLOCK, -1, 0);
            }
        }
    }
}
