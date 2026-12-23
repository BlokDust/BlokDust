//! v1's effects as Tone.js r6 composes them, on Chromium-equivalent Web Audio primitives
//! (AUDIO-0001). Allocation-free after construction and deterministic; state is independent of how
//! calls are segmented.
mod biquad;
mod compressor;
mod convolution;
mod convolver;
mod delay;
mod effects;
mod envelope;
mod lfo;
mod modulated;
mod noise;
mod oscillator;
mod spectra;
mod table_oscillator;
mod tablebank;
mod tables;
mod wah;
mod wavetable;

pub use biquad::{Biquad, BiquadChain, Filter};
pub use compressor::{Compressor, SafetyLimit};
pub use convolution::{ConvolutionKernel, make_default_impulse};
pub use convolver::Convolver;
pub use delay::{DelayLine, QuantumDelay};
pub use effects::{BitCrusher, Distortion, EqualPower, Freeverb, PingPong, Volume};
pub use envelope::{Adsr, Envelope};
pub use lfo::Lfo;
pub use modulated::{Chopper, Chorus, Phaser, PitchShift};
pub use noise::Noise;
pub use oscillator::Oscillator;
pub use table_oscillator::TableOscillator;
pub use tablebank::TableBank;
pub use wah::{AutoWah, Chomp};
pub use wavetable::{Waveform, WavetableBank};

use crate::dmath;

/// Tone r6 decibels to gain: 2^(dB/6).
pub fn tone_db_to_gain(db: f64) -> f64 {
    dmath::exp2(db / 6.0)
}

/// Chromium's WaveShaperNode without oversampling: `points` values of `curve`, linearly
/// interpolated, clamped at the ends.
#[inline(always)]
pub(crate) fn wave_shape(x: f64, points: i32, curve: impl Fn(i32) -> f64) -> f64 {
    let v = f64::from(points - 1) * (x + 1.0) * 0.5;
    if v.is_nan() || v <= 0.0 {
        return curve(0);
    }
    if v >= f64::from(points - 1) {
        return curve(points - 1);
    }
    let k = v as i32;
    let f = v - f64::from(k);
    (1.0 - f) * curve(k) + f * curve(k + 1)
}
