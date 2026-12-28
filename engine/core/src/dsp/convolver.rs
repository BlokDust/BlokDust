use super::convolution::*;
use crate::memory::{OutOfMemory, zeros};

#[derive(Clone, Debug)]
struct Channel {
    /// The last inputs, written twice so that any run of `DIRECT` is contiguous.
    history: Vec<f32>,
    /// The previous block, then the one being collected.
    head_in: Vec<f32>,
    head_out: Vec<f32>,
    head_spectra: Split,
    tail_in: Vec<f32>,
    tail_out: Vec<f32>,
    tail_spectra: Split,
    tail_sum: Split,
}

/// One convolver's running state. Its older tail partitions are summed a slice at a time on every
/// 128-sample boundary, so no single render quantum takes the whole cost.
#[derive(Clone, Debug)]
pub struct Convolver {
    channels: [Channel; 2],
    history_at: usize,
    head_at: usize,
    tail_at: usize,
    head_part: usize,
    tail_part: usize,
    max_tail_parts: usize,
    head_sum: Split,
    scratch: Split,
}

fn move_block_back(input: &mut [f32]) {
    let half = input.len() / 2;
    input.copy_within(half.., 0);
}

impl Convolver {
    pub fn with_capacity(max_tail_parts: usize) -> Result<Self, OutOfMemory> {
        let max_tail_parts = max_tail_parts.max(1);
        let channel = || -> Result<Channel, OutOfMemory> {
            Ok(Channel {
                history: zeros(2 * DIRECT)?,
                head_in: zeros(2 * HEAD)?,
                head_out: zeros(HEAD)?,
                head_spectra: Split::zeros(HEAD_PARTS * HEAD_BINS)?,
                tail_in: zeros(2 * TAIL)?,
                tail_out: zeros(TAIL)?,
                tail_spectra: Split::zeros(max_tail_parts * TAIL_BINS)?,
                tail_sum: Split::zeros(TAIL_BINS)?,
            })
        };
        Ok(Self {
            channels: [channel()?, channel()?],
            history_at: 0,
            head_at: 0,
            tail_at: 0,
            head_part: 0,
            tail_part: 0,
            max_tail_parts,
            head_sum: Split::zeros(HEAD_BINS)?,
            scratch: Split::zeros(FFT_MAX)?,
        })
    }

    pub fn reset(&mut self) {
        for channel in &mut self.channels {
            for buffer in [
                &mut channel.history,
                &mut channel.head_in,
                &mut channel.head_out,
                &mut channel.tail_in,
                &mut channel.tail_out,
            ] {
                buffer.fill(0.0);
            }
            channel.head_spectra.clear();
            channel.tail_spectra.clear();
            channel.tail_sum.clear();
        }
        self.history_at = 0;
        self.head_at = 0;
        self.tail_at = 0;
        self.head_part = 0;
        self.tail_part = 0;
    }

    /// In place: dry·x + wet·(x ∗ response). The kernel may change between calls.
    pub fn process(
        &mut self,
        kernel: &ConvolutionKernel,
        left: &mut [f32],
        right: &mut [f32],
        dry: f64,
        wet: f64,
    ) {
        if !kernel.valid() {
            return;
        }
        let taps = kernel.taps.min(DIRECT);
        let tail_parts = kernel.tail_parts.min(self.max_tail_parts);
        for (l, r) in left.iter_mut().zip(right) {
            for (side, sample) in [l, r].into_iter().enumerate() {
                let direct = &kernel.channels[side].direct[..taps];
                let y = self.collect(side, *sample, direct);
                *sample = (dry * f64::from(*sample) + wet * f64::from(y)) as f32;
            }
            self.history_at = (self.history_at + 1) % DIRECT;
            self.head_at += 1;
            if self.head_at == HEAD {
                self.head_at = 0;
                self.finish_head(kernel);
            }
            self.tail_at += 1;
            if self.tail_at == TAIL {
                self.tail_at = 0;
                if tail_parts > 0 {
                    self.finish_tail(kernel);
                }
            }
            if tail_parts > 0 && self.tail_at.is_multiple_of(HEAD) {
                self.sum_older_tail(kernel, tail_parts);
            }
        }
    }

    /// Takes one input sample and returns the wet output due now.
    #[inline(always)]
    fn collect(&mut self, side: usize, x: f32, direct: &[f32]) -> f32 {
        let channel = &mut self.channels[side];
        channel.history[self.history_at] = x;
        channel.history[self.history_at + DIRECT] = x;
        let newest = self.history_at + DIRECT + 1;
        let recent = &channel.history[newest - direct.len()..newest];
        let mut y = 0.0f32;
        for (tap, past) in direct.iter().zip(recent.iter().rev()) {
            y += tap * past;
        }
        channel.head_in[HEAD + self.head_at] = x;
        channel.tail_in[TAIL + self.tail_at] = x;
        y + (channel.head_out[self.head_at] + channel.tail_out[self.tail_at])
    }

    fn finish_head(&mut self, kernel: &ConvolutionKernel) {
        for (channel, response) in self.channels.iter_mut().zip(&kernel.channels) {
            let newest = channel.head_spectra.part_mut(self.head_part, HEAD_BINS);
            half_spectrum(&channel.head_in, newest, &mut self.scratch);
            self.head_sum.clear();
            for part in 0..HEAD_PARTS {
                let slot = (self.head_part + HEAD_PARTS - part) % HEAD_PARTS;
                self.head_sum.accumulate(
                    channel.head_spectra.part(slot, HEAD_BINS),
                    response.head.part(part, HEAD_BINS),
                );
            }
            inverse_second_half(&self.head_sum, &mut channel.head_out, &mut self.scratch);
            move_block_back(&mut channel.head_in);
        }
        self.head_part = (self.head_part + 1) % HEAD_PARTS;
    }

    fn finish_tail(&mut self, kernel: &ConvolutionKernel) {
        for (channel, response) in self.channels.iter_mut().zip(&kernel.channels) {
            let newest = channel.tail_spectra.part_mut(self.tail_part, TAIL_BINS);
            half_spectrum(&channel.tail_in, newest, &mut self.scratch);
            channel.tail_sum.accumulate(
                channel.tail_spectra.part(self.tail_part, TAIL_BINS),
                response.tail.part(0, TAIL_BINS),
            );
            inverse_second_half(&channel.tail_sum, &mut channel.tail_out, &mut self.scratch);
            move_block_back(&mut channel.tail_in);
            channel.tail_sum.clear();
        }
        self.tail_part = (self.tail_part + 1) % self.max_tail_parts;
    }

    /// One slice of the older partitions, for the block being collected.
    fn sum_older_tail(&mut self, kernel: &ConvolutionKernel, tail_parts: usize) {
        let slice = if tail_parts > 1 { (tail_parts - 1).div_ceil(TAIL / HEAD) } else { 0 };
        let first = 1 + self.tail_at / HEAD * slice;
        for part in first..tail_parts.min(first + slice) {
            let slot = (self.tail_part + self.max_tail_parts - part) % self.max_tail_parts;
            for (channel, response) in self.channels.iter_mut().zip(&kernel.channels) {
                channel.tail_sum.accumulate(
                    channel.tail_spectra.part(slot, TAIL_BINS),
                    response.tail.part(part, TAIL_BINS),
                );
            }
        }
    }
}
