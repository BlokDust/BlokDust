use super::Engine;
use crate::block::Block;
use crate::command::{Command, CommandKind};
use crate::config::{BlockId, INVALID_BLOCK, MAX_BLOCKS};
use crate::events::EventKind;
use crate::generated::param::{fx_stereo_delay, power_laser, source_sample, source_stage};
use crate::generated::{BlockKind, BlockType};
use crate::num::clamp;

impl Engine {
    pub(super) fn apply(&mut self, command: &Command) {
        match command.kind {
            CommandKind::AddBlock => self.add_block(command),
            CommandKind::NoteOn | CommandKind::NoteOff => self.apply_note(command),
            CommandKind::NoteExpression => self.apply_expression(command),
            CommandKind::SetMaster => self.master_gain = clamp(command.value, 0.0, 4.0),
            CommandKind::SafetyLimit => self.set_safety_limit(command.value != 0.0),
            CommandKind::WorldPower => self.set_world_power(command.value != 0.0, command.x != 0.0),
            CommandKind::Tempo => self.set_tempo(command),
            CommandKind::Relink => self.relink(command.id, command.value as BlockId),
            CommandKind::Reset if command.id == INVALID_BLOCK => self.reset_world(),
            CommandKind::RemoveBlock
            | CommandKind::MoveBlock
            | CommandKind::SetParam
            | CommandKind::Press
            | CommandKind::Reset => {
                if let Some(slot) = self.slot_of(command.id) {
                    self.apply_to_block(slot, command);
                }
            }
        }
    }

    fn apply_to_block(&mut self, slot: usize, command: &Command) {
        match command.kind {
            CommandKind::RemoveBlock => self.remove_block(slot),
            CommandKind::MoveBlock => self.move_block(slot, command.x, command.y),
            CommandKind::SetParam => {
                self.set_param(slot, usize::from(command.param), command.value);
            }
            CommandKind::Press if self.blocks[slot].kind.is_source_side() => {
                self.blocks[slot].press_power = i32::from(command.value != 0.0);
            }
            CommandKind::Reset => {
                self.blocks[slot].reset_counter();
                self.recompute_static_power();
            }
            _ => {}
        }
    }

    fn add_block(&mut self, command: &Command) {
        let id = command.id;
        if id == INVALID_BLOCK || self.slot_of(id).is_some() || self.order.len() == MAX_BLOCKS {
            return;
        }
        let Some(slot) = self.blocks.iter().position(|block| !block.alive) else { return };
        let mut block = Block::added(id, command.block_type, command.x, command.y, self.sample);
        if block.block_type == BlockType::PowerLaser {
            block.laser_angle = block.params[power_laser::ANGLE];
        }
        self.blocks[slot] = block;
        self.acquire_dsp(slot);
        self.configure_dsp(slot);
        self.order.push(slot as u16);
        let before = *self.graph.row(slot);
        self.graph.update_slot(&self.blocks, slot);
        self.topology_changed(slot, &before);
    }

    fn remove_block(&mut self, slot: usize) {
        let before = *self.graph.row(slot);
        let block = &self.blocks[slot];
        let id = block.id;
        let laser = matches!(block.block_type, BlockType::PowerLaser | BlockType::PowerSoundLaser);
        if block.gated() {
            self.log(EventKind::GateOff, id, INVALID_BLOCK);
        }
        if laser {
            self.release_laser(slot);
        }
        for k in 0..self.order.len() {
            self.block_at(k).laser_hits.set(slot, false);
        }
        self.blocks[slot].alive = false;
        self.order.retain(|&other| usize::from(other) != slot);
        self.graph.update_slot(&self.blocks, slot);
        self.topology_changed(slot, &before);
        self.release_dsp(slot);
        self.blocks[slot] = Block::default();
    }

    fn move_block(&mut self, slot: usize, x: f64, y: f64) {
        self.blocks[slot].x = x;
        self.blocks[slot].y = y;
        let before = *self.graph.row(slot);
        if self.graph.update_slot(&self.blocks, slot) {
            self.topology_changed(slot, &before);
        }
    }

    fn set_param(&mut self, slot: usize, param: usize, value: f64) {
        let block = &mut self.blocks[slot];
        if param >= block.info().params.len() {
            return;
        }
        let was_on = block.on(param);
        block.params[param] = value;
        if block.modulated & (1 << param) != 0 {
            block.modulation_base[param] = value;
        }
        if block.block_type == BlockType::PowerLaser && param == power_laser::ANGLE {
            block.laser_angle = value;
        }
        // v1's SamplerBase.ReverseTrack restarts sounding voices.
        let reversed = param == source_sample::REVERSE && was_on != (value != 0.0);
        if block.is_sampler() && reversed && block.sample.frames > 0 {
            block.restart_samples();
        }
        block.last_param = Some(param);
        self.configure_dsp(slot);
        self.blocks[slot].last_param = None;
        self.param_consequences(slot, param);
    }

    fn param_consequences(&mut self, slot: usize, param: usize) {
        let block = self.blocks[slot].block_type;
        match block {
            BlockType::PowerToggle => self.recompute_static_power(),
            // R13b: what was kept in flight vanishes when Keep Particles goes off.
            BlockType::SourceStage
                if param == source_stage::KEEP_PARTICLES && !self.blocks[slot].power_on =>
            {
                self.power_stage(slot, false);
            }
            BlockType::FxChord | BlockType::FxArpeggiator | BlockType::FxRandomNote => {
                self.rearrange_chain(slot);
            }
            _ if self.blocks[slot].kind == BlockKind::Controller => {
                for k in 0..self.order.len() {
                    let source = self.slot_at(k);
                    if self.graph.connected(slot, source) {
                        self.refresh_voices(source);
                    }
                }
            }
            _ => {}
        }
    }

    /// The notes a note effect's sources are playing follow its new setting, without a new trigger.
    fn rearrange_chain(&mut self, slot: usize) {
        for m in 0..self.chains.around(slot).len() {
            let source = usize::from(self.chains.around(slot)[m]);
            if self.blocks[source].arrangement.on {
                self.arrange(source, None);
            }
        }
    }

    fn set_safety_limit(&mut self, on: bool) {
        if on && !self.safety_limit_on {
            self.safety_limit.reset();
        }
        self.safety_limit_on = on;
    }

    /// Off, particles in flight vanish, in every Stage too, unless this is a Stage's world whose
    /// block keeps them (R13b).
    fn set_world_power(&mut self, on: bool, keep_particles: bool) {
        if !on && !keep_particles {
            self.particles.clear();
            self.tell_stages(Command::world_power(false, false));
        }
        if on == self.world_power {
            return;
        }
        self.world_power = on;
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let block = &mut self.blocks[slot];
            if on {
                block.reset_counter();
                continue;
            }
            block.pulse_power = 0;
            block.pulse_delay_count = 0;
            if matches!(block.block_type, BlockType::PowerLaser | BlockType::PowerSoundLaser) {
                self.release_laser(slot);
            }
        }
        self.recompute_static_power();
    }

    fn reset_world(&mut self) {
        self.particles.clear();
        self.tell_stages(Command::reset(INVALID_BLOCK));
    }

    /// The host's tempo and transport, or the patch's tempo (SIMULATION-0003).
    fn set_tempo(&mut self, command: &Command) {
        let tempo = clamp(command.value, 20.0, 400.0);
        if tempo != self.tempo {
            self.tempo = tempo;
            for k in 0..self.order.len() {
                let slot = self.slot_at(k);
                let block = &self.blocks[slot];
                let delay = block.block_type == BlockType::FxStereoDelay;
                if delay && block.on(fx_stereo_delay::SYNC) {
                    self.configure_dsp(slot);
                }
            }
        }
        // `x` is the position now; `beat` is the position at the next tick, where the simulation
        // reads it. A transport start restarts the tick grid here, so every take ticks alike.
        let position = command.x;
        if position >= 0.0 {
            if command.y != 0.0 {
                self.grid_sample = self.sample;
                self.grid_tick = self.tick;
                self.resync_to_transport(position);
            }
            let ahead = (self.tick_sample(self.tick) - self.sample) as f64;
            self.beat = position + ahead / self.rate() * self.tempo / 60.0;
        }
        self.tell_stages(*command);
    }

    /// R4a: replays a saved connection order.
    fn relink(&mut self, a: BlockId, b: BlockId) {
        let (Some(a), Some(b)) = (self.slot_of(a), self.slot_of(b)) else { return };
        if self.graph.touch(a, b) {
            self.chains.rebuild(&self.blocks, &self.graph, &self.order);
            self.routing_dirty = true;
        }
    }

    /// Applies a command in every inner world now.
    pub(super) fn tell_stages(&mut self, command: Command) {
        for link in self.stages.iter_mut().flatten() {
            link.engine().apply_now(command);
        }
    }
}

impl Block {
    /// Counters start over, off (R2c, R2d).
    pub(super) fn reset_counter(&mut self) {
        self.counter_step = 0;
        self.counter_heard_step = -1;
        self.counter_fired = false;
    }

    /// Sounding voices play again from the region's start.
    pub(super) fn restart_samples(&mut self) {
        let start = self.params[source_sample::START_POSITION] * self.sample.rate;
        for voice in self.voices.iter_mut().filter(|voice| voice.active) {
            voice.playhead = start;
            voice.sample_playing = self.sample.frames > 0;
            voice.envelope.gate_on();
        }
    }
}
