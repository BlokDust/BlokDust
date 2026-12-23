use crate::config::MAX_BLOCKS;

/// A set of block slots (or chain indices), one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockSet([u64; MAX_BLOCKS / 64]);

impl BlockSet {
    pub const EMPTY: Self = Self([0; MAX_BLOCKS / 64]);

    #[inline(always)]
    pub fn contains(&self, slot: usize) -> bool {
        self.0[slot / 64] >> (slot % 64) & 1 != 0
    }

    #[inline(always)]
    pub fn set(&mut self, slot: usize, on: bool) {
        let bit = 1 << (slot % 64);
        if on {
            self.0[slot / 64] |= bit;
        } else {
            self.0[slot / 64] &= !bit;
        }
    }

    pub fn insert(&mut self, slot: usize) {
        self.set(slot, true);
    }

    pub fn any(&self) -> bool {
        self.0.iter().any(|&word| word != 0)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(index, &word)| {
            let mut rest = word;
            std::iter::from_fn(move || {
                let bit = (rest != 0).then(|| rest.trailing_zeros() as usize)?;
                rest &= rest - 1;
                Some(index * 64 + bit)
            })
        })
    }
}
