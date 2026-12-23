//! The Wavetable block's built-in tables (AUDIO-0004): each is `FRAMES` single-cycle frames that
//! Position fades through. Every frame is a spectrum made from maths (`super::tables`), so no audio
//! is stored anywhere (DATA-0005).
use super::spectra::{Complex, inverse_fft, twiddles};
use super::tables::{self, TWIDDLE_SIZE};
use crate::dmath;
use crate::memory::{OutOfMemory, boxed, filled, room, zeros};
use crate::num::{clamp, max};

#[derive(Clone, Copy, Debug, Default)]
struct Band {
    offset: usize,
    /// A power of two.
    len: usize,
}

/// Which band to read, and how far to fade to the next one up.
#[derive(Clone, Copy, Debug, Default)]
pub struct BandMix {
    band: usize,
    mix: f64,
}

/// One band of a frame; the next frame's is a stride further on.
#[derive(Clone, Copy, Debug, Default)]
struct Cycle {
    start: usize,
    mask: usize,
    len: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Cycles {
    low: Cycle,
    high: Cycle,
    frame_mix: f64,
    band_mix: f64,
}

/// Built once per engine tree. Band b keeps harmonics 1 to `PARTIALS >> b`.
#[derive(Debug)]
pub struct TableBank {
    nyquist: f64,
    bands: [Band; TableBank::BANDS],
    frame_stride: usize,
    /// [table][frame][band samples …], each band's first sample again after its last.
    data: Vec<f32>,
}

fn band_length(band: usize) -> usize {
    (4 * (TableBank::PARTIALS >> band)).max(64)
}

fn frame_position(frame: usize) -> f64 {
    frame as f64 / (TableBank::FRAMES - 1) as f64
}

/// The frame below `position` and how far it is to the next.
#[inline(always)]
fn frame_at(position: f64) -> (usize, f64) {
    let x = clamp(position, 0.0, 1.0) * (TableBank::FRAMES - 1) as f64;
    let frame = (x as usize).min(TableBank::FRAMES - 2);
    (frame, x - frame as f64)
}

/// Turns spectra into samples; keeps its working memory between frames.
struct Synth {
    twiddles: Vec<Complex>,
    spectrum: Vec<Complex>,
    cycle: Box<[Complex; TWIDDLE_SIZE]>,
    work: Vec<Complex>,
}

impl Synth {
    fn new() -> Result<Self, OutOfMemory> {
        Ok(Self {
            twiddles: twiddles(TWIDDLE_SIZE)?,
            spectrum: filled(Complex::ZERO, TableBank::PARTIALS + 1)?,
            cycle: boxed([Complex::ZERO; TWIDDLE_SIZE])?,
            work: room(band_length(0))?,
        })
    }

    /// One cycle of harmonics 1 to `top`.
    fn band(&mut self, top: usize, out: &mut [f32], scale: f64) {
        let len = out.len();
        self.work.clear();
        self.work.resize(len, Complex::ZERO);
        for h in 1..=top.min(len / 2 - 1) {
            let v = self.spectrum[h] * Complex::new(0.0, -0.5);
            self.work[h] = v;
            self.work[len - h] = v.conj();
        }
        inverse_fft(&mut self.work, &self.twiddles);
        for (sample, value) in out.iter_mut().zip(&self.work) {
            *sample = (value.re * scale) as f32;
        }
    }

    /// Every band that fits in `out`, scaled so the first peaks at 1.
    fn frame(&mut self, table: usize, position: f64, out: &mut [f32]) {
        tables::spectrum(table, position, &mut self.spectrum, &mut self.cycle, &self.twiddles);
        let (first, mut rest) = out.split_at_mut(band_length(0) + 1);
        let (first, wrapped) = first.split_at_mut(band_length(0));
        self.band(TableBank::PARTIALS, first, 1.0);
        let peak = first.iter().fold(0.0, |peak, x| max(peak, f64::from(x.abs())));
        let scale = if peak > 0.0 { 1.0 / peak } else { 1.0 };
        for sample in first.iter_mut() {
            *sample = (f64::from(*sample) * scale) as f32;
        }
        wrapped[0] = first[0];
        let mut band = 1;
        while !rest.is_empty() {
            let len = band_length(band);
            let (samples, after) = rest.split_at_mut(len + 1);
            self.band(TableBank::PARTIALS >> band, &mut samples[..len], scale);
            samples[len] = samples[0];
            rest = after;
            band += 1;
        }
    }
}

impl TableBank {
    pub const TABLES: usize = tables::NAMES.len();
    pub const FRAMES: usize = 64;
    pub const PARTIALS: usize = tables::PARTIALS;
    const BANDS: usize = 10;

    /// In carousel order, which the block's `table` param indexes.
    pub fn names() -> &'static [&'static str] {
        &tables::NAMES
    }

    /// Note cycles per table cycle: 1 for harmonic tables.
    #[inline(always)]
    pub fn period(table: i32) -> i32 {
        tables::PERIODS[table.clamp(0, Self::TABLES as i32 - 1) as usize]
    }

    pub fn new(sample_rate: f64) -> Result<Self, OutOfMemory> {
        let mut frame_stride = 0;
        let bands = std::array::from_fn(|band| {
            let (offset, len) = (frame_stride, band_length(band));
            frame_stride += len + 1;
            Band { offset, len }
        });
        let mut data = zeros(Self::TABLES * Self::FRAMES * frame_stride)?;
        let mut synth = Synth::new()?;
        let synthesised = if cfg!(miri) { 0 } else { Self::TABLES * Self::FRAMES };
        for (index, frame) in data.chunks_exact_mut(frame_stride).enumerate().take(synthesised) {
            let position = frame_position(index % Self::FRAMES);
            synth.frame(index / Self::FRAMES, position, frame);
        }
        Ok(Self { nyquist: sample_rate * 0.5, bands, frame_stride, data })
    }

    /// The band with the most harmonics that stays under Nyquist, faded toward the next one up so a
    /// glide never steps.
    #[inline]
    pub(super) fn bands(&self, table_hz: f64) -> BandMix {
        if table_hz.is_nan() || table_hz <= 0.0 {
            return BandMix::default();
        }
        let x = dmath::log2(table_hz * Self::PARTIALS as f64 / self.nyquist);
        if x < -1.0 {
            return BandMix::default();
        }
        let below = x.floor();
        let band = below as i32 + 1;
        if band >= Self::BANDS as i32 - 1 {
            return BandMix { band: Self::BANDS - 1, mix: 0.0 };
        }
        BandMix { band: band.max(0) as usize, mix: x - below }
    }

    /// What to read for a place in a table: worth keeping while it stays put.
    #[inline(always)]
    pub(super) fn cycles(&self, table: i32, position: f64, bands: BandMix) -> Cycles {
        let table = table.clamp(0, Self::TABLES as i32 - 1) as usize;
        let (frame, frame_mix) = frame_at(position);
        let start = (table * Self::FRAMES + frame) * self.frame_stride;
        let cycle = |band: usize| {
            let Band { offset, len } = self.bands[band.min(Self::BANDS - 1)];
            Cycle { start: start + offset, mask: len - 1, len: len as f64 }
        };
        Cycles {
            low: cycle(bands.band),
            high: cycle(bands.band + 1),
            frame_mix,
            band_mix: bands.mix,
        }
    }

    /// Two neighbouring frames of two neighbouring bands at `phase` (0–1), blended.
    #[inline(always)]
    pub(super) fn read(&self, cycles: &Cycles, phase: f64) -> f64 {
        let pair = |cycle: &Cycle| {
            let index = phase * cycle.len;
            let whole = index as u32;
            let fraction = index - f64::from(whole);
            let at = |start: usize| {
                let from = start + (whole as usize & cycle.mask);
                let [a, b] = self.data.get(from..from + 2).map_or([0.0; 2], |s| [s[0], s[1]]);
                f64::from(a) + fraction * f64::from(b - a)
            };
            let (first, second) = (at(cycle.start), at(cycle.start + self.frame_stride));
            first + cycles.frame_mix * (second - first)
        };
        let a = pair(&cycles.low);
        if cycles.band_mix <= 0.0 {
            return a;
        }
        a + cycles.band_mix * (pair(&cycles.high) - a)
    }

    /// The waveform at `position` across `cycles` table cycles (0–1], for the options panel.
    /// Allocates.
    pub fn picture(
        table: i32,
        position: f64,
        points: usize,
        cycles: f64,
    ) -> Result<Vec<f32>, OutOfMemory> {
        let table = table.clamp(0, Self::TABLES as i32 - 1) as usize;
        let (frame, mix) = frame_at(position);
        let len = band_length(0);
        let mut synth = Synth::new()?;
        let mut frames = zeros(2 * (len + 1))?;
        let (first, second) = frames.split_at_mut(len + 1);
        synth.frame(table, frame_position(frame), first);
        synth.frame(table, frame_position(frame + 1), second);
        let last = points.saturating_sub(1).max(1) as f64;
        let point = |j: usize| {
            let at = j as f64 / last * clamp(cycles, 0.0, 1.0) * (len - 1) as f64;
            let a = at as usize;
            let b = (a + 1).min(len - 1);
            let fraction = at - a as f64;
            let value =
                |cycle: &[f32]| f64::from(cycle[a]) + fraction * f64::from(cycle[b] - cycle[a]);
            let (v0, v1) = (value(first), value(second));
            (v0 + mix * (v1 - v0)) as f32
        };
        let mut picture = room(points)?;
        picture.extend((0..points).map(point));
        Ok(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::{BandMix, TableBank, band_length};

    const RATE: f64 = 48000.0;

    fn bank_at(rate: f64) -> TableBank {
        TableBank::new(rate).expect("memory")
    }

    #[test]
    fn spec_audio_wavetable_r1_tables_are_repeatable_and_every_frame_peaks_at_1() {
        let (bank, again) = (bank_at(RATE), bank_at(RATE));
        assert!(bank.data == again.data);
        for (index, frame) in bank.data.chunks_exact(bank.frame_stride).enumerate() {
            let cycle = &frame[..band_length(0)];
            let peak = cycle.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
            let mean = cycle.iter().map(|&x| f64::from(x)).sum::<f64>() / cycle.len() as f64;
            assert!((peak - 1.0).abs() < 1e-4, "frame {index} peaks at {peak}");
            assert!(mean.abs() < 1e-6, "frame {index} has DC {mean}");
        }
        assert!(bank.data == bank_at(192_000.0).data);
    }

    #[test]
    fn spec_audio_wavetable_r2_bands_hold_no_harmonic_above_nyquist() {
        for rate in [44100.0, 48000.0, 96000.0, 192_000.0] {
            let bank = bank_at(rate);
            let limit = rate / 2.0 * (1.0 + 1e-9);
            let mut hz = 0.5;
            while hz < rate / 2.0 {
                let BandMix { band, mix } = bank.bands(hz);
                if band < TableBank::BANDS - 1 {
                    assert!((TableBank::PARTIALS >> band) as f64 * hz <= limit);
                }
                if mix > 0.0 {
                    let next = (band + 1).min(TableBank::BANDS - 1);
                    assert!((TableBank::PARTIALS >> next) as f64 * hz <= limit);
                }
                hz *= 1.03;
            }
        }
    }

    #[test]
    fn spec_audio_wavetable_r7_the_picture_is_the_frame_the_engine_reads() {
        let bank = bank_at(RATE);
        let cycles = bank.cycles(5, 0.5, BandMix::default());
        let picture = TableBank::picture(5, 0.5, 2048, 1.0).expect("memory");
        for (i, &drawn) in picture.iter().enumerate() {
            let read = bank.read(&cycles, i as f64 / 2048.0);
            assert!((f64::from(drawn) - read).abs() < 1e-4);
        }
    }
}
