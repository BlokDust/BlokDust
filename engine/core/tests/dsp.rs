//! Effects on their own, outside a patch.
#![allow(clippy::disallowed_methods)]
use blokdust_engine::dsp::{
    Biquad, Compressor, ConvolutionKernel, Convolver, Filter, PitchShift, SafetyLimit, TableBank,
    TableOscillator, WavetableBank,
};
use blokdust_engine::rng::Pcg32;

const RATE: usize = 48000;

struct Level {
    rms_db: f64,
    peak_db: f64,
}

/// The level of a sine after `process`, once it has settled.
fn level(
    amplitude: f64,
    hz: f64,
    seconds: usize,
    mut process: impl FnMut(&mut f32, &mut f32),
) -> Level {
    let (mut sum, mut peak) = (0.0, 0.0f64);
    for i in 0..seconds * RATE {
        let phase = std::f64::consts::TAU * hz * i as f64 / RATE as f64;
        let mut left = (amplitude * phase.sin()) as f32;
        let mut right = left;
        process(&mut left, &mut right);
        if i >= (seconds - 1) * RATE {
            sum += f64::from(left) * f64::from(left);
            peak = peak.max(f64::from(left).abs());
        }
    }
    Level { rms_db: 10.0 * (sum / RATE as f64).log10(), peak_db: 20.0 * peak.log10() }
}

fn compressed(amplitude: f64, threshold: f64, ratio: f64) -> f64 {
    let mut compressor = Compressor::new().expect("memory");
    compressor.configure(RATE as f64);
    compressor.set_params(threshold, 0.0, ratio, 0.003, 0.25);
    level(amplitude, 440.0, 2, |l, r| compressor.process(l, r)).rms_db
}

#[test]
fn compressor_brings_levels_over_its_threshold_together() {
    let apart = compressed(0.5, -40.0, 4.0) - compressed(0.05, -40.0, 4.0);
    assert!(apart > 3.0 && apart < 8.0, "{apart} dB apart");
    let even = compressed(0.5, -40.0, 1.0) - compressed(0.05, -40.0, 1.0);
    assert!((even - 20.0).abs() < 0.5, "ratio 1 leaves {even} dB");
}

#[test]
fn compressor_leaves_levels_under_its_threshold() {
    let apart = compressed(0.01, -20.0, 8.0) - compressed(0.001, -20.0, 8.0);
    assert!((apart - 20.0).abs() < 0.5, "{apart} dB apart");
}

fn plain_and_limited(peak_db: f64) -> (Level, Level) {
    let amplitude = 10f64.powf(peak_db / 20.0);
    let mut limit = SafetyLimit::new().expect("memory");
    limit.configure(RATE as f64);
    (level(amplitude, 220.0, 3, |_, _| {}), level(amplitude, 220.0, 3, |l, r| limit.process(l, r)))
}

#[test]
fn spec_sharing_gallery_r17_safety_limit_keeps_normal_levels() {
    for peak_db in [-50.0, -30.0, -15.0, -12.0, -9.0] {
        let (plain, limited) = plain_and_limited(peak_db);
        assert!((limited.rms_db - plain.rms_db).abs() < 0.1, "at {peak_db} dB");
    }
}

#[test]
fn spec_sharing_gallery_r17_safety_limit_holds_peaks_under_full_scale() {
    for peak_db in [0.0, 6.0, 12.0] {
        let (plain, limited) = plain_and_limited(peak_db);
        assert!(limited.peak_db < -2.0, "at {peak_db} dB: {} dBFS", limited.peak_db);
        assert!(limited.rms_db < plain.rms_db);
    }
}

#[test]
fn partitioned_convolution_equals_direct_convolution() {
    // Long enough for the direct taps, every head partition and several tail partitions.
    const TAPS: usize = 5000;
    const FRAMES: usize = 9000;
    let mut rng = Pcg32::seeded(7);
    let mut noise = |count| (0..count).map(|_| rng.next_f32() * 2.0 - 1.0).collect::<Vec<_>>();
    let (response, input) = (noise(TAPS), noise(FRAMES));
    let mut kernel = ConvolutionKernel::with_capacity(TAPS).expect("memory");
    kernel.build(&response, None, RATE as f64, RATE as f64);
    let power: f64 = response.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    // Chromium's normalisation.
    let scale =
        1.0 / (power / TAPS as f64).sqrt() * 10f64.powf(-58.0 * 0.05) * (44100.0 / RATE as f64);

    let mut convolver = Convolver::with_capacity(kernel.max_tail_parts()).expect("memory");
    let (mut left, mut right) = (input.clone(), input.clone());
    for (l, r) in left.chunks_mut(100).zip(right.chunks_mut(100)) {
        convolver.process(&kernel, l, r, 0.0, 1.0);
    }
    let (mut worst, mut peak) = (0.0f64, 0.0f64);
    for n in 0..FRAMES {
        let direct: f64 = (0..TAPS.min(n + 1))
            .map(|j| f64::from(response[j]) * f64::from(input[n - j]))
            .sum::<f64>()
            * scale;
        peak = peak.max(direct.abs());
        for side in [&left, &right] {
            worst = worst.max((direct - f64::from(side[n])).abs());
        }
    }
    assert!(worst < 1e-4 * peak, "off by {worst} of {peak}");
}

fn oscillate(bank: &TableBank, table: i32, position: f64) -> Vec<f64> {
    let mut oscillator = TableOscillator::default();
    oscillator.set_table(table);
    oscillator.set_position(position, true);
    oscillator.set_frequency(220.0, bank, RATE as f64);
    (0..4096).map(|_| oscillator.next(bank)).collect()
}

#[test]
fn spec_audio_wavetable_r2_a_glide_across_the_bands_has_no_step() {
    const SYNC: i32 = 6;
    let bank = TableBank::new(RATE as f64).expect("memory");
    let mut oscillator = TableOscillator::default();
    oscillator.set_table(SYNC);
    oscillator.set_position(1.0, true);
    let samples: Vec<f64> = (0..2 * RATE)
        .map(|i| {
            let hz = 100.0 * (5.0 * i as f64 / (2 * RATE) as f64).exp2();
            oscillator.set_frequency(hz, &bank, RATE as f64);
            oscillator.next(&bank)
        })
        .collect();
    let worst = samples.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    // The wave's own reset steps by about 1 here; a doubled one would by at least 1.6.
    assert!(worst < 1.2, "a step of {worst}");
}

#[test]
fn spec_audio_wavetable_r5_position_changes_every_table() {
    let bank = TableBank::new(RATE as f64).expect("memory");
    for table in 0..TableBank::TABLES as i32 {
        let (first, last) = (oscillate(&bank, table, 0.0), oscillate(&bank, table, 1.0));
        let apart: f64 = first.iter().zip(&last).map(|(a, b)| (a - b).abs()).sum();
        assert!(apart / first.len() as f64 > 0.05, "table {table}");
    }
}

#[test]
fn absurd_pitches_read_inside_the_tables() {
    let bank = TableBank::new(RATE as f64).expect("memory");
    for hz in [1e9, 1e30, f64::MAX, f64::INFINITY, f64::NAN] {
        let mut oscillator = TableOscillator::default();
        oscillator.set_table(0);
        oscillator.set_frequency(hz, &bank, RATE as f64);
        for cents in [0.0, 1200.0, 1e9] {
            for _ in 0..256 {
                oscillator.next_detuned(cents, &bank);
            }
        }
    }
}

#[test]
fn filters_centred_at_the_limits_pass_or_silence() {
    use Filter::*;
    let response = |filter, hz| {
        let mut biquad = Biquad::default();
        biquad.set(filter, hz, 1.0, 12.0, RATE as f64);
        [1.0, 0.0, 0.0].map(|x| biquad.process(x))
    };
    for hz in [0.0, RATE as f64 / 2.0, RATE as f64] {
        for filter in [Notch, Allpass, Peaking] {
            assert_eq!(response(filter, hz), [1.0, 0.0, 0.0], "{filter:?} at {hz} Hz");
        }
        assert_eq!(response(Bandpass, hz), [0.0; 3], "bandpass at {hz} Hz");
    }
}

fn pitch_shifted(semitones: f64, input: impl Fn(usize) -> f32) -> Vec<f32> {
    let bank = WavetableBank::new(RATE as f64).expect("memory");
    let mut memory = vec![0.0; 4 << 13];
    let mut shift = PitchShift::default();
    shift.configure(semitones, 1.0, RATE as f64, true);
    let mut left: Vec<f32> = (0..RATE).map(input).collect();
    let mut right = left.clone();
    shift.process(&mut memory, &mut left, &mut right, &bank);
    left
}

#[test]
fn a_pitch_shift_of_nothing_only_delays() {
    const DELAY: usize = 2400;
    let sine = |i: usize| (std::f64::consts::TAU * 440.0 * i as f64 / RATE as f64).sin() as f32;
    let out = pitch_shifted(0.0, sine);
    let worst = (DELAY..RATE).map(|i| (out[i] - sine(i - DELAY)).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-3, "off by {worst}");
}

/// A pitch shift's two taps sweep half a cycle apart, so what it does repeats every half cycle.
#[test]
fn pitch_shift_taps_take_turns_as_equals() {
    const SETTLED: usize = 6000;
    for (semitones, half_cycles) in [(12.0, 2000), (-11.0, 4000)] {
        let level = pitch_shifted(semitones, |_| 1.0);
        let ramp = pitch_shifted(semitones, |i| i as f32 / RATE as f32);
        let delay = |i: usize| i as f64 * f64::from(level[i]) - RATE as f64 * f64::from(ramp[i]);
        let delays: Vec<f64> = (SETTLED..RATE).map(delay).collect();
        let worst = delays[half_cycles..].iter().zip(&delays).map(|(a, b)| (a - b).abs());
        let worst = worst.fold(0.0, f64::max);
        let (low, high) =
            delays.iter().fold((f64::MAX, 0.0), |(low, high), &d| (d.min(low), d.max(high)));
        assert!(high - low > 1000.0, "{semitones} semitones sweeps {low} to {high}");
        assert!(worst < 0.1, "{semitones} semitones: {worst} samples apart");
    }
}

/// How loud a harmonic of a table's cycle is, next to another.
fn harmonic_ratio(table: i32, position: f64, harmonic: usize, reference: usize) -> f64 {
    const POINTS: usize = 2048;
    let cycle = TableBank::picture(table, position, POINTS, 1.0).expect("memory");
    let level = |harmonic: usize| {
        let angle = |i: usize| std::f64::consts::TAU * (harmonic * i) as f64 / POINTS as f64;
        let sum = |wave: fn(f64) -> f64| -> f64 {
            cycle.iter().enumerate().map(|(i, &x)| f64::from(x) * wave(angle(i))).sum()
        };
        sum(f64::sin).hypot(sum(f64::cos))
    };
    level(harmonic) / level(reference)
}

#[test]
fn a_soft_rub_of_the_glass_rings_less_than_a_strike() {
    const GLASS: i32 = 2;
    let note = TableBank::period(GLASS) as usize;
    let overtone = (2.71 * note as f64).round() as usize;
    let [rubbed, struck] = [0.0, 1.0].map(|p| harmonic_ratio(GLASS, p, overtone, note));
    assert!((rubbed - 0.075).abs() < 0.01 && (struck - 0.5).abs() < 0.01, "{rubbed} {struck}");
}
