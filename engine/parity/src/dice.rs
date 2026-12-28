use blokdust_engine::generated::{ParamInfo, UiTransform};
use blokdust_engine::rng::Pcg32;

/// Seeded choices, so a failure replays from its seed.
pub struct Dice(Pcg32);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(Pcg32::new(seed, 0x5EED))
    }

    /// 0 to `n` − 1.
    pub fn below(&mut self, n: usize) -> usize {
        self.0.next_u32() as usize % n
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * f64::from(self.0.next_u32()) / f64::from(u32::MAX)
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    pub fn midi(&mut self) -> u8 {
        self.below(128) as u8
    }

    /// Mostly along the param's slider; sometimes a switch, a whole number, or outside it. Never
    /// so far outside that a pitch overflows: the C++ engine read past its wavetables there.
    pub fn param(&mut self, info: &ParamInfo) -> f64 {
        match self.below(20) {
            0 => return self.pick(&[0.0, 1.0]),
            1 => return self.below(17) as f64 - 1.0,
            2 => {
                let reach = info.ui_max.abs().max(1.0);
                return self.pick(&[-1.0, -reach, 2.0 * reach, 0.001]);
            }
            3 | 4 => return info.default,
            _ => {}
        }
        let ui = self.between(info.ui_min, info.ui_max);
        match info.transform {
            UiTransform::None => self.pick(&[0.0, 1.0, 2.0, 3.0, 0.5, info.default]),
            UiTransform::Identity => ui,
            UiTransform::SubtractFrom => info.k - ui,
            UiTransform::Minus => ui - info.k,
            UiTransform::Divide => ui / info.k,
        }
    }
}
