//! Readouts the UI draws.
use super::Engine;
use crate::events::{Monitor, Playhead};
use crate::generated::param::power_prism;
use crate::generated::{BlockType, UiTransform};
use crate::num::clamp;

/// A host's automation value (0–1) as the param's value, by v1's slider mapping, or none if it
/// cannot be automated.
pub fn map_automation(block_type: BlockType, param: usize, value: f64) -> Option<f64> {
    let info = block_type.info().params.get(param)?;
    let position = clamp(value, 0.0, 1.0);
    let ui = info.ui_min + position * (info.ui_max - info.ui_min);
    (info.transform != UiTransform::None).then(|| info.ui_value(ui))
}

impl Engine {
    /// Readouts for blocks that have any. Returns how many fit.
    pub fn monitors(&self, out: &mut [Monitor]) -> usize {
        let blocks = self.order.iter().map(|&slot| &self.blocks[usize::from(slot)]);
        let monitors = blocks.filter_map(|block| {
            let [a, b, c, _] = block.monitor;
            let on = f32::from(u8::from(block.counter_fired));
            let values = match block.block_type {
                BlockType::FxCompressor => block.monitor,
                BlockType::FxLfo => [a, b, c, 0.0],
                BlockType::PowerSoundLaser | BlockType::FxRandomNote | BlockType::FxChord => {
                    [a, b, 0.0, 0.0]
                }
                BlockType::PowerChance => [0.0, on, 0.0, 0.0],
                BlockType::PowerCounter => [block.counter_heard_step as f32, on, 0.0, 0.0],
                BlockType::PowerGate => [f32::from(u8::from(self.gate_open(block))), 0.0, 0.0, 0.0],
                BlockType::PowerPrism => [block.params[power_prism::ANGLE] as f32, 0.0, 0.0, 0.0],
                _ => return None,
            };
            Some(Monitor { block: block.id, values })
        });
        fill(out, monitors)
    }

    /// Where samplers and grains are playing. Returns how many fit.
    pub fn playheads(&self, out: &mut [Playhead]) -> usize {
        let blocks = self.order.iter().map(|&slot| &self.blocks[usize::from(slot)]);
        let sampled = blocks.filter(|block| block.sample.frames != 0 && block.sample.rate > 0.0);
        let playheads = sampled.flat_map(|block| {
            let sampler = block.is_sampler();
            let granular = block.block_type == BlockType::SourceGranular;
            let playing = block
                .voices
                .iter()
                .filter(move |voice| sampler && voice.sample_playing && voice.envelope.active());
            let grains = block.grains.iter().filter(move |grain| granular && grain.on);
            let positions =
                playing.map(|voice| voice.playhead).chain(grains.map(|grain| grain.position));
            positions.map(|position| Playhead {
                block: block.id,
                seconds: (position / block.sample.rate) as f32,
            })
        });
        fill(out, playheads)
    }
}

fn fill<T>(out: &mut [T], items: impl Iterator<Item = T>) -> usize {
    out.iter_mut().zip(items).map(|(place, item)| *place = item).count()
}
