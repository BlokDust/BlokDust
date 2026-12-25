//! Listening descriptors for offline renders: integrated loudness (ITU-R BS.1770-4), silent spans,
//! and how a per-window control value tracks level and brightness.
use std::f64::consts::PI;

#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        Self { b, a, state: [0.0; 2] }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.state[0];
        self.state[0] = self.b[1] * x - self.a[0] * y + self.state[1];
        self.state[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// The standard's first stage.
    fn shelf(rate: f64) -> Self {
        let (frequency, gain_db, quality) =
            (1681.974450955533, 3.999843853973347, 0.7071752369554196);
        let k = (PI * frequency / rate).tan();
        let high = 10f64.powf(gain_db / 20.0);
        let band = high.powf(0.4996667741545416);
        let a0 = 1.0 + k / quality + k * k;
        Self::new(
            [
                (high + band * k / quality + k * k) / a0,
                2.0 * (k * k - high) / a0,
                (high - band * k / quality + k * k) / a0,
            ],
            [2.0 * (k * k - 1.0) / a0, (1.0 - k / quality + k * k) / a0],
        )
    }

    /// The standard's second stage.
    fn high_pass(rate: f64) -> Self {
        let (frequency, quality) = (38.13547087602444, 0.5003270373238773);
        let k = (PI * frequency / rate).tan();
        let a0 = 1.0 + k / quality + k * k;
        Self::new([1.0, -2.0, 1.0], [2.0 * (k * k - 1.0) / a0, (1.0 - k / quality + k * k) / a0])
    }
}

fn loudness(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (mut sum, mut count) = (0.0, 0);
    for value in values {
        sum += value;
        count += 1;
    }
    (count > 0).then(|| sum / f64::from(count))
}

pub fn integrated_lufs(left: &[f32], right: &[f32], rate: f64) -> Option<f64> {
    let power = [left, right].map(|channel| {
        let (mut shelf, mut high_pass) = (Biquad::shelf(rate), Biquad::high_pass(rate));
        let weigh = |&x: &f32| high_pass.process(shelf.process(f64::from(x)));
        channel.iter().map(weigh).map(|y| y * y).collect::<Vec<f64>>()
    });
    let block = (0.4 * rate).round() as usize;
    let hop = (0.1 * rate).round() as usize;
    if block == 0 || hop == 0 {
        return None;
    }
    let starts = (0..).step_by(hop).take_while(|at| at + block <= left.len());
    let blocks: Vec<f64> = starts
        .map(|at| {
            let samples = power.iter().flat_map(|channel| &channel[at..at + block]);
            samples.fold(0.0, |sum, y| sum + y) / block as f64
        })
        .collect();
    let gated = |gate: f64| {
        mean(blocks.iter().copied().filter(|&power| power > 0.0 && loudness(power) > gate))
    };
    let relative = (loudness(gated(-70.0)?) - 10.0).max(-70.0);
    gated(relative).map(loudness)
}

/// Spans, start to end, where both channels stay below `threshold` for at least `shortest` frames,
/// found on `window`-frame steps.
pub fn silent_spans(
    left: &[f32],
    right: &[f32],
    window: usize,
    shortest: usize,
    threshold: f64,
) -> Vec<(usize, usize)> {
    let frames = left.len();
    let mut spans = Vec::new();
    let mut start = None;
    let mut close = |start: &mut Option<usize>, end: usize| {
        spans.extend(start.take().filter(|from| end - from >= shortest).map(|from| (from, end)));
    };
    for at in (0..frames).step_by(window) {
        let end = frames.min(at + window);
        let samples = left[at..end].iter().chain(&right[at..end]);
        let peak = samples.fold(0.0, |peak, x| f64::from(x.abs()).max(peak));
        if peak >= threshold {
            close(&mut start, at);
        } else if start.is_none() {
            start = Some(at);
        }
    }
    close(&mut start, frames);
    spans
}

type Complex = (f64, f64);

fn times(a: Complex, b: Complex) -> Complex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn fft(bins: &mut [Complex]) {
    let n = bins.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            bins.swap(i, j);
        }
    }
    let mut length = 2;
    while length <= n {
        let angle = -2.0 * PI / length as f64;
        let step = (angle.cos(), angle.sin());
        for run in bins.chunks_exact_mut(length) {
            let (evens, odds) = run.split_at_mut(length / 2);
            let mut twiddle = (1.0, 0.0);
            for (even, odd) in evens.iter_mut().zip(odds) {
                let (a, b) = (*even, times(*odd, twiddle));
                *even = (a.0 + b.0, a.1 + b.1);
                *odd = (a.0 - b.0, a.1 - b.1);
                twiddle = times(twiddle, step);
            }
        }
        length <<= 1;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub centre: usize,
    pub rms: f64,
    /// Hz; 0 when the window is silent.
    pub centroid: f64,
}

/// Level and spectral centroid of the mono mix on `size`-frame Hann windows (a power of two) every
/// `hop` frames.
pub fn windows(left: &[f32], right: &[f32], rate: f64, size: usize, hop: usize) -> Vec<Window> {
    let hann: Vec<f64> =
        (0..size).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / size as f64).cos()).collect();
    let starts = (0..).step_by(hop).take_while(|at| at + size <= left.len());
    starts
        .map(|at| {
            let mut squares = 0.0;
            let mut bins: Vec<Complex> = (0..size)
                .map(|i| {
                    let x = 0.5 * (f64::from(left[at + i]) + f64::from(right[at + i]));
                    squares += x * x;
                    (x * hann[i], 0.0)
                })
                .collect();
            fft(&mut bins);
            let (mut weighted, mut total) = (0.0, 0.0);
            for (k, bin) in bins.iter().enumerate().take(size / 2).skip(1) {
                let magnitude = bin.0.hypot(bin.1);
                weighted += magnitude * k as f64 * rate / size as f64;
                total += magnitude;
            }
            let centroid = if total > 0.0 { weighted / total } else { 0.0 };
            Window { centre: at + size / 2, rms: (squares / size as f64).sqrt(), centroid }
        })
        .collect()
}

/// Pearson correlation; none for fewer than three pairs or a constant series.
pub fn correlation(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.len() < 3 {
        return None;
    }
    let mean_x = mean(pairs.iter().map(|pair| pair.0))?;
    let mean_y = mean(pairs.iter().map(|pair| pair.1))?;
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for &(x, y) in pairs {
        xy += (x - mean_x) * (y - mean_y);
        xx += (x - mean_x) * (x - mean_x);
        yy += (y - mean_y) * (y - mean_y);
    }
    (xx > 0.0 && yy > 0.0).then(|| xy / (xx * yy).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, amplitude: f64, frames: usize) -> Vec<f32> {
        let phase = |i: usize| 2.0 * PI * hz * i as f64 / 48000.0;
        (0..frames).map(|i| (amplitude * phase(i).sin()) as f32).collect()
    }

    fn near(value: f64, expected: f64, margin: f64) -> bool {
        (value - expected).abs() <= margin
    }

    #[test]
    fn full_scale_sine_in_one_channel_reads_the_standards_loudness() {
        let left = sine(997.0, 1.0, 48000 * 3);
        let right = vec![0.0; left.len()];
        let lufs = integrated_lufs(&left, &right, 48000.0);
        assert!(lufs.is_some_and(|lufs| near(lufs, -3.01, 0.02)), "{lufs:?}");
        assert_eq!(integrated_lufs(&right, &right, 48000.0), None);
    }

    #[test]
    fn blocks_under_the_absolute_gate_stay_out_when_the_relative_gate_is_lower() {
        let level = |lufs: f64| 10f64.powf((lufs + 3.01) / 20.0);
        let mut left = sine(997.0, level(-65.0), 48000 * 2);
        left.extend(sine(997.0, level(-72.0), 48000 * 2));
        let lufs = integrated_lufs(&left, &vec![0.0; left.len()], 48000.0);
        assert!(lufs.is_some_and(|lufs| near(lufs, -65.0, 0.3)), "{lufs:?}");
    }

    #[test]
    fn only_quiet_stretches_longer_than_the_minimum_are_silent() {
        let mut x = vec![0.0; 48000];
        x[12000..24000].fill(0.5);
        x[30000] = 0.5;
        let spans = silent_spans(&x, &x, 480, 4800, 0.001);
        assert_eq!(spans, [(0, 12000), (24000, 29760), (30240, 48000)]);
    }

    #[test]
    fn a_higher_sine_is_brighter() {
        let [low, high] = [500.0, 4000.0].map(|hz| {
            let x = sine(hz, 0.5, 4096);
            windows(&x, &x, 48000.0, 2048, 1024)
        });
        assert_eq!(low.len(), 3);
        assert!(near(low[0].centroid, 500.0, 50.0));
        assert!(near(high[0].centroid, 4000.0, 400.0));
        assert!(near(low[0].rms, 0.5 / 2f64.sqrt(), 0.004));
    }

    #[test]
    fn constant_or_short_series_have_no_correlation() {
        let line = [(1.0, 2.0), (2.0, 4.0), (3.0, 6.0), (4.0, 8.0)];
        assert!(correlation(&line).is_some_and(|r| near(r, 1.0, 1e-9)));
        assert!(correlation(&line.map(|(x, y)| (x, -y))).is_some_and(|r| near(r, -1.0, 1e-9)));
        assert_eq!(correlation(&[(1.0, 1.0), (1.0, 2.0), (1.0, 3.0)]), None);
        assert_eq!(correlation(&line[..2]), None);
    }
}
