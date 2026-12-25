use crate::dmath;

/// Deterministic input for golden fixtures with `input`: the CLI, the plugin host test and WASM all
/// feed exactly these samples. The phase wraps once per second to keep its precision.
pub fn sine(sample: i64, sample_rate: i32, frequency: f64, gain: f64) -> f32 {
    let phase = (sample % i64::from(sample_rate)) as f64 * frequency / f64::from(sample_rate);
    (gain * dmath::sin(dmath::TWO_PI * (phase - (phase as i64) as f64))) as f32
}
