//! Lasers and Sound Lasers (SPEC-SIMULATION-POWER-AND-PARTICLES R7 to R10).
use super::{DEGREES, Engine};
use crate::block::Block;
use crate::block_set::BlockSet;
use crate::config::*;
use crate::dmath;
use crate::events::{Beam, EventKind};
use crate::generated::param::{power_laser, power_prism, power_sound_laser};
use crate::generated::{BlockKind, BlockType};
use crate::num::{choice, clamp, lround, max, wrap_degrees};

/// A beam still to be cast: a laser's own, or a Prism's stream.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ray {
    x: f64,
    y: f64,
    angle: f64,
    length: f64,
    depth: usize,
    /// The Prisms on its path so far.
    via: [u16; MAX_PRISM_DEPTH],
}

/// A Prism's streams: each one's angle, in degrees.
pub(super) fn prism_streams(prism: &Block) -> impl DoubleEndedIterator<Item = f64> + use<> {
    let streams = choice(prism.params[power_prism::STREAMS], 1, 4);
    let spread = clamp(prism.params[power_prism::SPREAD], 0.0, 360.0);
    let angle = prism.params[power_prism::ANGLE];
    (0..streams).map(move |k| {
        let fan =
            if streams > 1 { spread * (f64::from(k) / f64::from(streams - 1) - 0.5) } else { 0.0 };
        angle + fan
    })
}

impl Block {
    fn is_laser(&self) -> bool {
        matches!(self.block_type, BlockType::PowerLaser | BlockType::PowerSoundLaser)
    }

    /// Turns a Laser that is running. Synced, it is locked to the beat, so every take from one
    /// position turns the same; free, it turns only while powered, as v1's did. Restart begins again
    /// from the Angle each time it starts turning (R9a).
    fn turn_laser(&mut self, beat: f64) {
        use power_laser::{ANGLE, RESTART, ROTATE, SYNC, TURN_BEATS};
        let synced = self.on(SYNC);
        let turning = synced || self.power() > 0;
        if turning && !self.laser_turning && self.on(RESTART) {
            self.laser_beat = beat;
            if !synced {
                self.params[ANGLE] = self.laser_angle;
            }
        }
        self.laser_turning = turning;
        if synced {
            let turn = self.params[TURN_BEATS];
            let since = if self.on(RESTART) { beat - self.laser_beat } else { beat };
            let direction = if turn < 0.0 { -360.0 } else { 360.0 };
            let angle = self.laser_angle + direction * since / max(0.25, turn.abs()) + 270.0;
            let angle = angle % 360.0;
            self.params[ANGLE] = (if angle <= 0.0 { angle + 360.0 } else { angle }) - 270.0;
        } else if self.power() > 0 && lround(self.params[ROTATE]) != 0 {
            let step = self.params[ROTATE] / 100.0 / f64::from(TICKS_PER_V1_FRAME);
            self.params[ANGLE] = wrap_degrees(self.params[ANGLE] + step);
        }
    }

    /// R7b: on while what it hears is past the threshold, and for at least Hold after.
    fn listen_for(&mut self, tick: u32) {
        use power_sound_laser::{HOLD, INVERT, THRESHOLD};
        let level = self.listen_level;
        let db = if level > 1e-6 { 20.0 * dmath::log10(level) } else { -120.0 };
        let past = (db > self.params[THRESHOLD]) != self.on(INVERT);
        let heard = self.pool.is_some() && past;
        if heard {
            let hold = lround(clamp(self.params[HOLD], 0.0, 10.0) * f64::from(TICK_RATE));
            self.hold_until = tick.wrapping_add(hold as u32);
        }
        self.listen_on = heard || tick < self.hold_until;
        self.monitor[0] = db as f32;
        self.monitor[1] = f32::from(u8::from(self.listen_on));
    }
}

impl Engine {
    pub(super) fn run_sound_lasers(&mut self) {
        let tick = self.tick;
        for k in 0..self.order.len() {
            let block = self.block_at(k);
            if block.block_type == BlockType::PowerSoundLaser {
                block.listen_for(tick);
            }
        }
    }

    /// Lets go of everything the laser is powering.
    pub(super) fn release_laser(&mut self, slot: usize) {
        let hits = std::mem::take(&mut self.blocks[slot].laser_hits);
        self.blocks[slot].beam_on = false;
        for hit in hits.iter() {
            let block = &mut self.blocks[hit];
            if block.alive && block.kind != BlockKind::Logic && block.laser_power > 0 {
                block.laser_power -= 1;
            }
        }
    }

    /// By creation, so a laser powered by an earlier one this tick fires this tick.
    pub(super) fn run_lasers(&mut self) {
        self.beams.clear();
        let mut was_cut = BlockSet::EMPTY;
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            was_cut.set(slot, std::mem::take(&mut self.blocks[slot].beam_cut));
        }
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            if self.blocks[slot].is_laser() {
                self.run_laser(slot);
            }
        }
        let mut slots = self.order.iter().map(|&slot| usize::from(slot));
        if slots.any(|slot| self.blocks[slot].beam_cut != was_cut.contains(slot)) {
            self.recompute_static_power();
        }
    }

    fn run_laser(&mut self, slot: usize) {
        let (world_power, beat) = (self.world_power, self.beat);
        let laser = &mut self.blocks[slot];
        let sound = laser.block_type == BlockType::PowerSoundLaser;
        let powered = if sound {
            laser.listen_on
        } else {
            laser.on(power_laser::SELF_POWERED_MODE) || laser.power() > 0
        };
        // Fired again, it hits again what its beam is already on (SIMULATION-0012).
        let again = std::mem::take(&mut laser.restrike);
        if !world_power || !powered {
            laser.laser_turning = false;
            if laser.beam_on || laser.laser_hits.any() {
                self.release_laser(slot);
            }
            return;
        }
        if !sound {
            laser.turn_laser(beat);
        }
        let id = laser.id;
        let angle = laser.params[power_laser::ANGLE];
        let length = laser.params[power_laser::RANGE] / V1_UNITS_PER_GRID;
        let hits = self.trace_beam(slot, angle, length);
        for hit in hits.iter() {
            let block = &mut self.blocks[hit];
            block.beam_cut |= block.gaps_on_hit();
        }
        for k in 0..self.order.len() {
            let hit = self.slot_at(k);
            let was_on = self.blocks[slot].laser_hits.contains(hit);
            if hits.contains(hit) && (!was_on || again) {
                self.beam_hit(hit, id, was_on);
            }
        }
        let was_hit = self.blocks[slot].laser_hits;
        for hit in was_hit.iter() {
            let block = &mut self.blocks[hit];
            let powers =
                block.kind != BlockKind::Logic && block.block_type != BlockType::PowerPower;
            if block.alive && powers && !hits.contains(hit) && block.laser_power > 0 {
                block.laser_power -= 1;
            }
        }
        let laser = &mut self.blocks[slot];
        laser.laser_hits = hits;
        laser.beam_on = true;
    }

    fn beam_hit(&mut self, slot: usize, laser: BlockId, was_on: bool) {
        self.log(EventKind::Hit, self.blocks[slot].id, laser);
        let block = &mut self.blocks[slot];
        if block.gaps_on_hit() {
            self.logic_event(slot);
        } else if block.kind == BlockKind::Logic {
            self.logic_hit(slot);
        } else if was_on {
            block.beam_strike();
        } else {
            block.laser_power += 1;
        }
    }

    /// The nearest block that stops a ray, and how far along it is: a Void, a closed Gate, or a
    /// Prism it has not been through.
    fn first_stop(&self, ray: &Ray, end: (f64, f64)) -> Option<(usize, f64)> {
        let mut nearest = None;
        let spent = ray.depth >= MAX_PRISM_DEPTH;
        for obstacle in &self.obstacles {
            let slot = usize::from(obstacle.slot);
            let stops = match obstacle.kind {
                BlockKind::Void => true,
                BlockKind::Path => !spent && !ray.via[..ray.depth].contains(&obstacle.slot),
                BlockKind::Gate => !self.gate_open(&self.blocks[slot]),
                _ => false,
            };
            if stops
                && let Some(t) = obstacle.first_hit((ray.x, ray.y), end)
                && nearest.is_none_or(|(_, best)| t < best)
            {
                nearest = Some((slot, t));
            }
        }
        nearest
    }

    /// Everything one laser's beams cross (R7, R7a). A Prism sends a beam on as its streams, with
    /// the length it has left (SIMULATION-0006).
    fn trace_beam(&mut self, laser: usize, angle: f64, length: f64) -> BlockSet {
        let Block { x, y, id, .. } = self.blocks[laser];
        let mut hits = BlockSet::EMPTY;
        let mut cast = 0;
        self.rays.clear();
        self.rays.push(Ray { x, y, angle, length, depth: 0, via: [0; MAX_PRISM_DEPTH] });
        while let Some(ray) = self.rays.pop() {
            cast += 1;
            let angle = ray.angle * DEGREES;
            let x1 = ray.x + dmath::cos(angle) * ray.length;
            let y1 = ray.y + dmath::sin(angle) * ray.length;
            let stop = self.first_stop(&ray, (x1, y1));
            let t = stop.map_or(1.0, |(_, t)| t);
            let end = (ray.x + (x1 - ray.x) * t, ray.y + (y1 - ray.y) * t);
            for obstacle in &self.obstacles {
                let slot = usize::from(obstacle.slot);
                let crossable = obstacle.takes_hits && slot != laser && !hits.contains(slot);
                if crossable && obstacle.first_hit((ray.x, ray.y), end).is_some() {
                    hits.insert(slot);
                }
            }
            if self.beams.len() < MAX_BEAMS {
                self.beams.push(Beam { laser: id, x0: ray.x, y0: ray.y, x1: end.0, y1: end.1 });
            }
            let Some((prism, _)) = stop else { continue };
            if self.blocks[prism].kind != BlockKind::Path {
                continue;
            }
            let prism_block = &self.blocks[prism];
            let mut via = ray.via;
            via[ray.depth] = prism as u16;
            // Last first, so they are cast in order.
            for angle in prism_streams(prism_block).rev() {
                if cast + self.rays.len() >= MAX_BEAM_SEGMENTS {
                    break;
                }
                self.rays.push(Ray {
                    x: prism_block.x,
                    y: prism_block.y,
                    angle,
                    length: ray.length * (1.0 - t),
                    depth: ray.depth + 1,
                    via,
                });
            }
        }
        hits
    }
}
