use crate::num::max;

/// Seconds, and a sustain level.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Default for Adsr {
    /// v1 `Source.Settings.envelope`.
    fn default() -> Self {
        Self { attack: 0.01, decay: 0.5, sustain: 0.5, release: 0.01 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Linear-segment ADSR.
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    settings: Adsr,
    sample_rate: f64,
    level: f64,
    release_from: f64,
    stage: Stage,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            settings: Adsr::default(),
            sample_rate: 48000.0,
            level: 0.0,
            release_from: 0.0,
            stage: Stage::Idle,
        }
    }
}

impl Envelope {
    pub fn configure(&mut self, settings: Adsr, sample_rate: f64) {
        self.settings = settings;
        self.sample_rate = sample_rate;
    }

    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn gate_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.release_from = self.level;
        }
    }

    pub fn active(&self) -> bool {
        self.stage != Stage::Idle
    }

    #[inline]
    pub fn tick(&mut self) -> f64 {
        let Adsr { attack, decay, sustain, release } = self.settings;
        match self.stage {
            Stage::Idle => return 0.0,
            Stage::Attack => {
                self.level += 1.0 / max(1.0, attack * self.sample_rate);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= (1.0 - sustain) / max(1.0, decay * self.sample_rate);
                if self.level <= sustain {
                    self.level = sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {}
            Stage::Release => {
                self.level -= self.release_from / max(1.0, release * self.sample_rate);
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}
