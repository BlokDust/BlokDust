//! A chain's effects. They run even on silence: their state must evolve the same however the
//! timeline is cut into segments.
use super::Engine;
use crate::block::{Block, Effect};
use crate::dmath;
use crate::dsp::{Compressor, EqualPower};
use crate::generated::param::{fx_compressor, fx_convolver};
use crate::num::{clamp, maxf};

impl Engine {
    pub(super) fn run_effect(&mut self, slot: usize, n: usize) {
        let rate = self.sample_rate;
        let block = &mut self.blocks[slot];
        let (left, right) = self.chain.split(n);
        let bank = &self.shared.wavetables;
        match &mut block.effect {
            Effect::Filter { chain, level } => {
                chain.process(left, right);
                if *level != 1.0 {
                    for side in [left, right] {
                        side.iter_mut().for_each(|x| *x *= *level);
                    }
                }
            }
            Effect::Eq(eq) => eq.process(left, right),
            Effect::Volume(volume) => volume.process(left, right),
            Effect::Distortion(distortion) => distortion.process(left, right),
            Effect::BitCrusher(crusher) => crusher.process(left, right),
            Effect::Phaser(phaser) => phaser.process(left, right, bank),
            Effect::Chorus(chorus) => {
                chorus.process(self.chorus_pool.memory(block.pool), left, right, bank);
            }
            Effect::Reverb(reverb) => {
                reverb.process(self.reverb_pool.memory(block.pool), left, right);
            }
            Effect::PingPong(delay) => {
                delay.process(self.delay_pool.memory(block.pool), left, right);
            }
            Effect::AutoWah(wah) => wah.process(left, right),
            Effect::Chomp(chomp) => chomp.process(left, right),
            Effect::Chopper(chopper) => chopper.process(left, right, bank),
            Effect::PitchShift(shifter) => {
                shifter.process(self.pitch_pool.memory(block.pool), left, right, bank);
            }
            Effect::Compressor => {
                if let Some(place) = block.pool {
                    compress(block, &mut self.compressors[place], left, right, rate);
                }
            }
            Effect::Convolver { user_impulse } => {
                if let Some(place) = block.pool {
                    let user = &self.user_impulses[place];
                    let kernel = if *user_impulse { user } else { &*self.shared.impulse };
                    let mix = EqualPower::new(block.params[fx_convolver::MIX]);
                    self.convolvers[place].process(kernel, left, right, mix.dry, mix.wet);
                }
            }
            Effect::None | Effect::Detune(_) | Effect::Hearing(_) => {}
        }
    }
}

/// Chromium's compressor, then Makeup. The panel's meter shows the input's peak in dB, falling
/// 20 dB a second, and the gain reduction now.
fn compress(
    block: &mut Block,
    compressor: &mut Compressor,
    left: &mut [f32],
    right: &mut [f32],
    rate: i32,
) {
    let makeup = clamp(block.params[fx_compressor::MAKEUP], -24.0, 24.0);
    let makeup = dmath::exp10(makeup / 20.0) as f32;
    let samples = left.len() as f32;
    let mut peak = 0.0;
    for (l, r) in left.iter_mut().zip(right) {
        peak = maxf(peak, maxf(l.abs(), r.abs()));
        compressor.process(l, r);
        *l *= makeup;
        *r *= makeup;
    }
    let db = if peak > 1e-5 { (20.0 * dmath::log10(f64::from(peak))) as f32 } else { -100.0 };
    block.monitor[0] = maxf(db, block.monitor[0] - 20.0 * samples / rate as f32);
    block.monitor[1] = compressor.reduction_db() as f32;
}
