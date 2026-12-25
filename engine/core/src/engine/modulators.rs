//! LFOs (AUDIO-0003): each moves one param of a block it touches, along that param's slider.
use super::Engine;
use crate::block::Block;
use crate::config::{BlockId, TICK_RATE};
use crate::dmath;
use crate::generated::param::{fx_lfo, power_laser};
use crate::generated::{BlockType, ParamInfo, UiTransform};
use crate::num::{choice, clamp, lround, max};

/// A param that LFOs move this tick, and by how much of its slider.
#[derive(Clone, Copy, Debug, Default)]
struct Target {
    slot: usize,
    param: usize,
    sum: f64,
}

const MAX_TARGETS: usize = 64;

impl ParamInfo {
    fn moves_in_octaves(&self) -> bool {
        self.log && self.ui_min > 0.0
    }

    fn has_slider(&self) -> bool {
        self.transform != UiTransform::None && self.ui_max > self.ui_min
    }

    /// Where a value is along the slider, 0 to 1.
    fn slider_position(&self, value: f64) -> f64 {
        let ui = match self.transform {
            UiTransform::Identity | UiTransform::None => value,
            UiTransform::SubtractFrom => self.k - value,
            UiTransform::Minus => value + self.k,
            UiTransform::Divide => value * self.k,
        };
        if self.moves_in_octaves() {
            let octaves = dmath::log2(self.ui_max / self.ui_min);
            dmath::log2(max(ui, self.ui_min) / self.ui_min) / octaves
        } else {
            (ui - self.ui_min) / (self.ui_max - self.ui_min)
        }
    }

    fn value_at(&self, position: f64) -> f64 {
        self.ui_value(if self.moves_in_octaves() {
            let octaves = dmath::log2(self.ui_max / self.ui_min);
            self.ui_min * dmath::exp2(position * octaves)
        } else {
            self.ui_min + position * (self.ui_max - self.ui_min)
        })
    }

    pub(super) fn ui_value(&self, ui: f64) -> f64 {
        match self.transform {
            UiTransform::Identity | UiTransform::None => ui,
            UiTransform::SubtractFrom => self.k - ui,
            UiTransform::Minus => ui - self.k,
            UiTransform::Divide => ui / self.k,
        }
    }
}

/// One cycle in −1…1: sine, square, triangle, saw.
fn shape(shape: i32, x: f64) -> f64 {
    let x = x - x.floor();
    match shape {
        1 if x < 0.5 => 1.0,
        1 => -1.0,
        2 if x < 0.25 => 4.0 * x,
        2 if x < 0.75 => 2.0 - 4.0 * x,
        2 => 4.0 * x - 4.0,
        3 => 2.0 * x - 1.0,
        _ => dmath::sin(dmath::TWO_PI * x),
    }
}

impl Block {
    /// The LFO's value now; one that is not synced also moves its own clock on.
    fn lfo_value(&mut self, beat: f64) -> f64 {
        use fx_lfo::{DEPTH, DIVISION, PHASE, RATE, SHAPE, SYNC};
        let p = &self.params;
        let phase = if p[SYNC] != 0.0 {
            beat / max(1.0 / 16.0, p[DIVISION])
        } else {
            let phase = self.lfo_phase;
            self.lfo_phase += clamp(p[RATE], 0.001, 100.0) / f64::from(TICK_RATE);
            self.lfo_phase -= self.lfo_phase.floor();
            phase
        };
        shape(choice(p[SHAPE], 0, 3), phase + p[PHASE]) * clamp(p[DEPTH], 0.0, 1.0)
    }

    fn is_modulated(&self, param: usize) -> bool {
        self.modulated & 1 << param != 0
    }
}

impl Engine {
    /// LFOs on one param add up; the sum stops at the slider's ends, except angles, which wrap.
    pub(super) fn run_modulators(&mut self) {
        let mut targets = [Target::default(); MAX_TARGETS];
        let count = self.gather_targets(&mut targets);
        let targets = &targets[..count];
        self.restore_unmoved(targets);
        for target in targets {
            self.modulate(target);
        }
        self.report_targets();
    }

    /// The param an LFO moves, once it touches the block that has it.
    fn target_of(&self, lfo: usize) -> Option<(usize, usize)> {
        let p = &self.blocks[lfo].params;
        let slot = self.slot_of(max(0.0, p[fx_lfo::TARGET_BLOCK]) as BlockId)?;
        if slot == lfo || !self.graph.connected(lfo, slot) {
            return None;
        }
        let param = usize::try_from(lround(p[fx_lfo::TARGET_PARAM])).ok()?;
        let info = self.blocks[slot].info().params.get(param)?;
        info.has_slider().then_some((slot, param))
    }

    fn gather_targets(&mut self, targets: &mut [Target; MAX_TARGETS]) -> usize {
        let mut count = 0;
        for k in 0..self.order.len() {
            let lfo = self.slot_at(k);
            if self.blocks[lfo].block_type != BlockType::FxLfo {
                continue;
            }
            let value = self.blocks[lfo].lfo_value(self.beat);
            self.blocks[lfo].monitor[0] = 0.0;
            let Some((slot, param)) = self.target_of(lfo) else { continue };
            self.blocks[lfo].monitor[0] = self.blocks[slot].id as f32;
            self.blocks[lfo].monitor[1] = param as f32;
            let known = targets[..count].iter().position(|t| t.slot == slot && t.param == param);
            let at = known.unwrap_or(count);
            if at == MAX_TARGETS {
                continue;
            }
            if at == count {
                targets[at] = Target { slot, param, sum: 0.0 };
                count += 1;
            }
            targets[at].sum += value * 0.5;
        }
        count
    }

    /// Params no longer moved go back to where they are set.
    fn restore_unmoved(&mut self, targets: &[Target]) {
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            if self.blocks[slot].modulated == 0 {
                continue;
            }
            for param in 0..self.blocks[slot].info().params.len() {
                let block = &mut self.blocks[slot];
                if !block.is_modulated(param)
                    || targets.iter().any(|t| t.slot == slot && t.param == param)
                {
                    continue;
                }
                block.modulated &= !(1 << param);
                block.params[param] = block.modulation_base[param];
                self.param_moved(slot, param);
            }
        }
    }

    fn modulate(&mut self, target: &Target) {
        let &Target { slot, param, sum } = target;
        let block = &mut self.blocks[slot];
        let info = &block.info().params[param];
        if !block.is_modulated(param) {
            block.modulated |= 1 << param;
            block.modulation_base[param] = block.params[param];
        }
        let position = info.slider_position(block.modulation_base[param]) + sum;
        let position = if info.key == "angle" {
            position - position.floor()
        } else {
            clamp(position, 0.0, 1.0)
        };
        let value = info.value_at(position);
        if value != block.params[param] {
            block.params[param] = value;
            self.param_moved(slot, param);
        }
    }

    fn param_moved(&mut self, slot: usize, param: usize) {
        let block = &mut self.blocks[slot];
        if block.block_type == BlockType::PowerLaser && param == power_laser::ANGLE {
            block.laser_angle = block.params[param];
        }
        block.last_param = Some(param);
        self.configure_dsp(slot);
        self.blocks[slot].last_param = None;
        if self.blocks[slot].block_type == BlockType::PowerToggle {
            self.recompute_static_power();
        }
    }

    /// Each LFO reports its target's value, which the open panel's slider follows.
    fn report_targets(&mut self) {
        for k in 0..self.order.len() {
            let lfo = self.slot_at(k);
            let block = &self.blocks[lfo];
            if block.block_type != BlockType::FxLfo || block.monitor[0] == 0.0 {
                continue;
            }
            let param = block.monitor[1] as usize;
            if let Some(slot) = self.slot_of(block.monitor[0] as BlockId) {
                self.blocks[lfo].monitor[2] = self.blocks[slot].params[param] as f32;
            }
        }
    }
}
