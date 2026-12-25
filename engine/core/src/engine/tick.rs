//! The simulation tick (SIMULATION-0001).
use super::Engine;
use crate::block::Block;
use crate::config::TICK_RATE;
use crate::generated::BlockType;

impl Engine {
    pub(super) fn run_tick(&mut self) {
        self.run_modulators();
        self.drop_disconnected_power_keys();
        self.run_pulses();
        self.run_emitters();
        self.turn_prisms();
        self.run_sound_lasers();
        self.gather_obstacles();
        self.run_lasers();
        self.run_particles();
        self.end_power_gaps();
        self.update_gates();
        self.step_arpeggiators();
        self.beat += self.tempo / 60.0 / f64::from(TICK_RATE);
    }

    /// Keys held on an Emitter or Laser whose keyboard moved away power it no more.
    fn drop_disconnected_power_keys(&mut self) {
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            if self.blocks[slot].key_power != 0 && self.controllers(slot).next().is_none() {
                self.blocks[slot].key_count = 0;
                self.blocks[slot].key_power = 0;
            }
        }
    }

    /// The transport started at `beat`: nothing from before carries over, so every take from the
    /// same position plays the same.
    pub(super) fn resync_to_transport(&mut self, beat: f64) {
        self.particles.clear();
        for k in 0..self.order.len() {
            self.block_at(k).resync(beat);
        }
        self.recompute_static_power();
        self.update_gates();
    }
}

impl Block {
    fn resync(&mut self, beat: f64) {
        self.pulse_power = 0;
        self.pulse_delay_count = 0;
        self.reset_counter();
        self.laser_turning = false;
        if self.block_type == BlockType::PowerEmitter {
            self.restart_emitter(beat);
        }
    }
}
