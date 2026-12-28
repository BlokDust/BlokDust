use crate::rng::Pcg32;

#[derive(Clone, Copy, Debug, Default)]
struct Channel {
    pink: [f64; 7],
    brown: f64,
}

impl Channel {
    #[inline(always)]
    fn next(&mut self, colour: i32, rng: &mut Pcg32) -> f64 {
        let white = f64::from(rng.next_u32()) / 4294967296.0 * 2.0 - 1.0;
        match colour {
            0 => white,
            1 => {
                let [b0, b1, b2, b3, b4, b5, b6] = &mut self.pink;
                *b0 = 0.99886 * *b0 + white * 0.0555179;
                *b1 = 0.99332 * *b1 + white * 0.0750759;
                *b2 = 0.96900 * *b2 + white * 0.1538520;
                *b3 = 0.86650 * *b3 + white * 0.3104856;
                *b4 = 0.55000 * *b4 + white * 0.5329522;
                *b5 = -0.7616 * *b5 - white * 0.0168980;
                let out = (*b0 + *b1 + *b2 + *b3 + *b4 + *b5 + *b6 + white * 0.5362) * 0.11;
                *b6 = white * 0.115926;
                out
            }
            _ => {
                self.brown = (self.brown + 0.02 * white) / 1.02;
                self.brown * 3.5
            }
        }
    }
}

/// Tone.Noise (white, pink or brown): two seeded channels mixed to mono, generated continuously.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    rng: Pcg32,
    channels: [Channel; 2],
    previous: f64,
    colour: i32,
}

impl Default for Noise {
    fn default() -> Self {
        Self { rng: Pcg32::default(), channels: [Channel::default(); 2], previous: 0.0, colour: 2 }
    }
}

impl Noise {
    pub fn seed(&mut self, seed: u64) {
        self.rng = Pcg32::new(seed, 0x2545_f491_4f6c_dd1d);
    }

    /// v1 `WaveformTypeIndexNoise`.
    pub fn set_colour(&mut self, colour: i32) {
        self.colour = colour.clamp(0, 2);
    }

    /// The two-tap mix models a high-end droop measured in v1's renders; its fraction is fitted to
    /// them (SPEC-AUDIO-V1-PARITY).
    #[inline]
    pub fn tick(&mut self) -> f64 {
        let first = self.channels[0].next(self.colour, &mut self.rng);
        let x = 0.5 * (first + self.channels[1].next(self.colour, &mut self.rng));
        let y = 0.82 * x + 0.18 * self.previous;
        self.previous = x;
        y
    }
}
