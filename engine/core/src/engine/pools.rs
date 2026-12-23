use crate::config::MAX_SEGMENT;

/// A fixed set of places, first free first.
#[derive(Clone, Debug)]
pub struct Places(Box<[Option<u16>]>);

impl Places {
    pub fn new(count: usize) -> Self {
        Self(vec![None; count].into())
    }

    pub fn acquire(&mut self, slot: usize) -> Option<usize> {
        let place = self.0.iter().position(Option::is_none)?;
        self.0[place] = Some(slot as u16);
        Some(place)
    }

    pub fn release(&mut self, place: usize) {
        self.0[place] = None;
    }

    /// Taken places and the block slots holding them.
    pub fn taken(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let places = self.0.iter().enumerate();
        places.filter_map(|(place, slot)| slot.map(|slot| (place, usize::from(slot))))
    }
}

/// Delay memory for the effects with long lines, allocated at construction. When it runs out, an
/// effect is bypassed.
#[derive(Clone, Debug)]
pub struct DelayPool {
    places: Places,
    instance: usize,
    memory: Vec<f32>,
}

impl DelayPool {
    /// `count` instances of `lines` delay lines, each a power of two at least `samples` long.
    pub fn new(lines: usize, samples: f64, count: usize) -> Self {
        let mut size = 2usize;
        while (size as f64) < samples {
            size *= 2;
        }
        let instance = lines * size;
        Self { places: Places::new(count), instance, memory: vec![0.0; instance * count] }
    }

    /// Silent memory for the block in `slot`.
    pub fn acquire(&mut self, slot: usize) -> Option<usize> {
        let place = self.places.acquire(slot)?;
        self.memory(Some(place)).fill(0.0);
        Some(place)
    }

    pub fn release(&mut self, place: usize) {
        self.places.release(place);
    }

    /// Empty without a place.
    pub fn memory(&mut self, place: Option<usize>) -> &mut [f32] {
        match place {
            Some(place) => &mut self.memory[place * self.instance..(place + 1) * self.instance],
            None => &mut [],
        }
    }
}

/// One segment of stereo audio.
#[derive(Clone, Debug)]
pub struct Stereo {
    pub left: Box<[f32; MAX_SEGMENT]>,
    pub right: Box<[f32; MAX_SEGMENT]>,
}

impl Default for Stereo {
    fn default() -> Self {
        Self { left: Box::new([0.0; MAX_SEGMENT]), right: Box::new([0.0; MAX_SEGMENT]) }
    }
}

impl Stereo {
    pub fn clear(&mut self, n: usize) {
        self.left[..n].fill(0.0);
        self.right[..n].fill(0.0);
    }

    pub fn split(&mut self, n: usize) -> (&mut [f32], &mut [f32]) {
        (&mut self.left[..n], &mut self.right[..n])
    }

    /// Per sample: self += other × gain.
    pub fn add(&mut self, other: &Self, n: usize, gain: f32) {
        for (sum, x) in self.left[..n].iter_mut().zip(&other.left[..n]) {
            *sum += x * gain;
        }
        for (sum, x) in self.right[..n].iter_mut().zip(&other.right[..n]) {
            *sum += x * gain;
        }
    }
}
