//! Particles: born at Emitters, moved each tick, stopped by the blocks they reach.
use super::lasers::prism_streams;
use super::{DEGREES, Engine};
use crate::block::{Block, Particle};
use crate::config::*;
use crate::dmath;
use crate::events::EventKind;
use crate::generated::param::{power_emitter, power_prism};
use crate::generated::{BlockKind, BlockType, GridPoint};
use crate::geometry::{Bounds, point_in_polygon, segment_polygon_first_hit};
use crate::num::{clamp, lround, max, wrap_degrees};

/// A block that particles or beams can meet, packed for the search.
#[derive(Clone, Copy, Debug)]
pub(super) struct Obstacle {
    bounds: Bounds,
    x: f64,
    y: f64,
    outline: &'static [GridPoint],
    pub slot: u16,
    pub kind: BlockKind,
    /// An Emitter or Prism: it takes particles that come in from outside, never one born in it.
    catches: bool,
    /// A source, a logic block, or a Power that hits cut.
    pub takes_hits: bool,
}

impl Obstacle {
    fn new(slot: u16, block: &Block) -> Option<Self> {
        let kind = block.kind;
        let takes_hits = kind.is_source_side() || kind == BlockKind::Logic || block.gaps_on_hit();
        let blocks = matches!(kind, BlockKind::Void | BlockKind::Gate | BlockKind::Path);
        let (x, y, outline) = (block.x, block.y, block.info().outline);
        (takes_hits || blocks).then(|| Self {
            bounds: Bounds::new(outline, x, y),
            x,
            y,
            outline,
            slot,
            kind,
            catches: block.block_type == BlockType::PowerEmitter || kind == BlockKind::Path,
            takes_hits,
        })
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        self.bounds.may_contain(x, y) && point_in_polygon(x, y, self.outline, self.x, self.y)
    }

    pub fn first_hit(&self, from: (f64, f64), to: (f64, f64)) -> Option<f64> {
        if !self.bounds.may_meet(from, to) {
            return None;
        }
        segment_polygon_first_hit(from, to, self.outline, self.x, self.y)
    }

    fn meets(&self, particle: &Particle) -> bool {
        let Particle { x, y, vx, vy, fresh, .. } = *particle;
        if self.catches && fresh {
            return false;
        }
        self.contains(x, y) && !(self.catches && self.contains(x - vx, y - vy))
    }
}

/// A particle that entered a Prism.
#[derive(Clone, Copy, Debug)]
pub(super) struct Split {
    slot: u16,
    speed: f64,
    life: i32,
}

pub(super) const MAX_SPLITS: usize = 256;

/// The slot a synced Emitter is in on the beat grid: it fires when this changes.
fn beat_slot(emitter: &Block, beat: f64) -> i64 {
    let p = &emitter.params;
    let division = max(1.0 / 64.0, p[power_emitter::DIVISION]);
    let offset = clamp(p[power_emitter::OFFSET], 0.0, 1.0);
    let beat = if offset > 0.0 { beat - offset * division } else { beat };
    let swing = clamp(p[power_emitter::SWING], 0.0, 1.0);
    if swing > 0.0 {
        // The second of each pair is late, by up to a third of a division.
        let pair = (beat / (2.0 * division) + 1e-9).floor() as i64;
        let within = beat - pair as f64 * 2.0 * division;
        let second = within + 1e-9 >= division * (1.0 + swing / 3.0);
        return pair.wrapping_mul(2).wrapping_add(i64::from(second));
    }
    (beat / division + 1e-9).floor() as i64
}

impl Block {
    /// A transport start: a synced Emitter on a grid slot fires at once, a free one as when added.
    pub(super) fn restart_emitter(&mut self, beat: f64) {
        self.beat_slot = beat_slot(self, beat - 1e-6);
        self.emit_counter = 0;
    }

    /// Does this Emitter fire this tick? v1's ParticleEmitter.Update, with its frames in ticks.
    fn emitter_fires(&mut self, world_power: bool, beat: f64) -> bool {
        use power_emitter::{OFFSET, RATE, SELF_POWERED_MODE, SYNC};
        let running = world_power && (self.on(SELF_POWERED_MODE) || self.power() > 0);
        let synced = self.on(SYNC);
        let pressed = std::mem::take(&mut self.key_pressed) && world_power;
        // A key press or a new strike (SIMULATION-0012) fires now and starts the timing over.
        if pressed || (std::mem::take(&mut self.restrike) && running) {
            self.emit_counter = 0;
            if synced {
                self.beat_slot = beat_slot(self, beat);
            }
            return true;
        }
        if synced {
            let slot = beat_slot(self, beat);
            let fires = running && slot != self.beat_slot;
            self.beat_slot = if running { slot } else { i64::MIN };
            return fires;
        }
        let interval = lround(self.params[RATE]).max(1).wrapping_mul(TICKS_PER_V1_FRAME);
        if !running {
            // Primed to fire at once when powered, or after Offset's share of the interval.
            let wait = lround(clamp(self.params[OFFSET], 0.0, 1.0) * f64::from(interval));
            self.emit_counter = interval.wrapping_sub(wait);
            return false;
        }
        self.emit_counter += 1;
        let fires = self.emit_counter >= interval;
        if fires {
            self.emit_counter = 0;
        }
        fires
    }
}

impl Engine {
    fn emit(&mut self, slot: usize) {
        if self.particles.len() >= MAX_PARTICLES {
            return;
        }
        use power_emitter::{ANGLE, RANGE, SPEED};
        let block = &self.blocks[slot];
        let id = block.id;
        let angle = block.params[ANGLE] * DEGREES;
        let (speed, range) = (block.params[SPEED], block.params[RANGE]);
        let per_tick = speed / V1_UNITS_PER_GRID / f64::from(TICKS_PER_V1_FRAME);
        self.particles.push(Particle {
            x: block.x,
            y: block.y,
            vx: dmath::cos(angle) * per_tick,
            vy: dmath::sin(angle) * per_tick,
            life: lround(range / speed).wrapping_mul(TICKS_PER_V1_FRAME),
            size: 2.0 + self.rng.next_f32(),
            fresh: true,
        });
        self.log(EventKind::Emit, id, INVALID_BLOCK);
    }

    pub(super) fn run_emitters(&mut self) {
        let (world_power, beat) = (self.world_power, self.beat);
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let block = &mut self.blocks[slot];
            if block.block_type == BlockType::PowerEmitter && block.emitter_fires(world_power, beat)
            {
                self.emit(slot);
            }
        }
    }

    /// Prisms need no power to turn.
    pub(super) fn turn_prisms(&mut self) {
        if !self.world_power {
            return;
        }
        for k in 0..self.order.len() {
            let block = self.block_at(k);
            if block.block_type != BlockType::PowerPrism {
                continue;
            }
            let rotate = block.params[power_prism::ROTATE];
            if lround(rotate) != 0 {
                let angle = &mut block.params[power_prism::ANGLE];
                *angle = wrap_degrees(*angle + rotate / 100.0 / f64::from(TICKS_PER_V1_FRAME));
            }
        }
    }

    pub(super) fn gather_obstacles(&mut self) {
        self.obstacles.clear();
        for &slot in &self.order {
            self.obstacles.extend(Obstacle::new(slot, &self.blocks[usize::from(slot)]));
        }
    }

    /// Each particle ages, meets the topmost block it is in, or moves on, in v1's order. What
    /// Emitters and Prisms send out in return follows after them all, so it first moves next tick.
    pub(super) fn run_particles(&mut self) {
        self.caught.clear();
        self.splits.clear();
        let mut kept = 0;
        for i in 0..self.particles.len() {
            let mut particle = self.particles[i];
            particle.life = particle.life.wrapping_sub(1);
            if particle.life < 1 || self.meet(&particle) {
                continue;
            }
            particle.x += particle.vx;
            particle.y += particle.vy;
            particle.fresh = false;
            self.particles[kept] = particle;
            kept += 1;
        }
        self.particles.truncate(kept);
        for i in 0..self.caught.len() {
            self.emit(usize::from(self.caught[i]));
        }
        self.send_splits();
    }

    /// True if a block takes the particle.
    fn meet(&mut self, particle: &Particle) -> bool {
        for k in (0..self.obstacles.len()).rev() {
            let obstacle = &self.obstacles[k];
            if !obstacle.meets(particle) {
                continue;
            }
            let (slot, kind) = (usize::from(obstacle.slot), obstacle.kind);
            let block = &self.blocks[slot];
            let id = block.id;
            match kind {
                BlockKind::Gate if self.gate_open(block) => continue,
                BlockKind::Void | BlockKind::Gate => {
                    self.log(EventKind::Absorb, id, INVALID_BLOCK);
                }
                BlockKind::Path => {
                    self.log(EventKind::Split, id, INVALID_BLOCK);
                    if self.splits.len() < MAX_SPLITS {
                        let Particle { vx, vy, life, .. } = *particle;
                        let speed = (vx * vx + vy * vy).sqrt();
                        self.splits.push(Split { slot: slot as u16, speed, life });
                    }
                }
                _ => {
                    let (catches, gaps) = (obstacle.catches, block.gaps_on_hit());
                    self.log(EventKind::Hit, id, INVALID_BLOCK);
                    if catches {
                        self.caught.push(slot as u16);
                    } else if gaps {
                        self.power_gap(slot);
                    } else {
                        self.particle_hit(slot);
                    }
                }
            }
            return true;
        }
        false
    }

    /// R5d: streams keep the particle's speed and the life it had left, so loops between Prisms die
    /// out (SIMULATION-0006).
    fn send_splits(&mut self) {
        for i in 0..self.splits.len() {
            let Split { slot, speed, life } = self.splits[i];
            let prism = &self.blocks[usize::from(slot)];
            for angle in prism_streams(prism) {
                if self.particles.len() >= MAX_PARTICLES {
                    return;
                }
                let angle = angle * DEGREES;
                self.particles.push(Particle {
                    x: prism.x,
                    y: prism.y,
                    vx: dmath::cos(angle) * speed,
                    vy: dmath::sin(angle) * speed,
                    life,
                    size: 2.0 + self.rng.next_f32(),
                    fresh: true,
                });
            }
        }
    }
}
