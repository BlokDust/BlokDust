use crate::num::clamp;

/// Chromium's DelayNode: fractional delay with linear interpolation, read before write. The memory
/// (a power of two, from an engine pool) is passed to every call; the longest delay is two samples
/// short of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct DelayLine {
    write_index: u32,
}

impl DelayLine {
    pub fn reset(&mut self) {
        self.write_index = 0;
    }

    /// The sample written `delay` samples ago (at least 1, fractions allowed).
    #[inline(always)]
    pub fn read(&self, memory: &[f32], delay: f64) -> f32 {
        let mask = memory.len() as u32 - 1;
        let delay = clamp(delay, 1.0, f64::from(mask - 1));
        let position = f64::from(self.write_index) - delay + f64::from(mask + 1);
        let index = position as u32;
        let fraction = position - f64::from(index);
        let a = memory[(index & mask) as usize];
        let b = memory[(index.wrapping_add(1) & mask) as usize];
        (f64::from(a) + fraction * f64::from(b - a)) as f32
    }

    #[inline(always)]
    pub fn write(&mut self, memory: &mut [f32], x: f32) {
        let index = self.write_index as usize & (memory.len() - 1);
        memory[index] = if x.abs() < 1e-30 { 0.0 } else { x };
        self.write_index = self.write_index.wrapping_add(1);
    }
}

/// Splits one instance's pool memory into its delay lines.
#[inline(always)]
pub(super) fn lines<const N: usize>(memory: &mut [f32]) -> [&mut [f32]; N] {
    let size = memory.len() / N;
    let mut rest = memory;
    std::array::from_fn(|_| {
        let (line, tail) = std::mem::take(&mut rest).split_at_mut(size);
        rest = tail;
        line
    })
}

pub(super) const QUANTUM: usize = 128;

/// One Web Audio render quantum of delay: how Chromium breaks a feedback cycle, where a node pulled
/// while in progress hands back its previous quantum's output.
#[derive(Clone, Copy, Debug)]
pub struct QuantumDelay {
    buffer: [f32; QUANTUM],
    index: usize,
}

impl Default for QuantumDelay {
    fn default() -> Self {
        Self { buffer: [0.0; QUANTUM], index: 0 }
    }
}

impl QuantumDelay {
    /// What the next `process` will return.
    #[inline(always)]
    pub fn peek(&self) -> f32 {
        self.buffer[self.index & (QUANTUM - 1)]
    }

    #[inline(always)]
    pub fn process(&mut self, x: f32) -> f32 {
        let slot = &mut self.buffer[self.index & (QUANTUM - 1)];
        self.index = (self.index + 1) & (QUANTUM - 1);
        std::mem::replace(slot, x)
    }
}
