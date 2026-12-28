//! Proximity connections (SPEC-CONNECTIONS-PROXIMITY) and the audio chains they make (v1
//! AccumulativeConnectionMethod).
use crate::block::Block;
use crate::block_set::BlockSet;
use crate::config::MAX_BLOCKS;
use crate::generated::BlockKind;
use crate::memory::{OutOfMemory, filled};

/// R1 to R3.
pub fn should_connect(a: &Block, b: &Block) -> bool {
    if !a.alive || !b.alive || a.id == b.id {
        return false;
    }
    let effect = if a.kind == BlockKind::Modulator {
        a
    } else if b.kind == BlockKind::Modulator || BlockKind::may_connect(a.kind, b.kind) {
        b
    } else if BlockKind::may_connect(b.kind, a.kind) {
        a
    } else {
        return false;
    };
    let catchment = f64::from(effect.info().catchment);
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    dx * dx + dy * dy <= catchment * catchment
}

#[derive(Clone, Debug)]
pub struct ConnectionGraph {
    rows: Box<[BlockSet]>,
    /// When each pair last connected, larger being later.
    since: Box<[u32]>,
    clock: u32,
}

fn pair(a: usize, b: usize) -> usize {
    a.min(b) * MAX_BLOCKS + a.max(b)
}

impl ConnectionGraph {
    pub fn new() -> Result<Self, OutOfMemory> {
        Ok(Self {
            rows: filled(BlockSet::EMPTY, MAX_BLOCKS)?.into(),
            since: filled(0, MAX_BLOCKS * MAX_BLOCKS)?.into(),
            clock: 0,
        })
    }

    /// Every pair from scratch, which `update_slot` must agree with.
    pub fn rebuilt(blocks: &[Block]) -> Result<Self, OutOfMemory> {
        let mut graph = Self::new()?;
        for i in 0..blocks.len() {
            for j in i + 1..blocks.len() {
                if should_connect(&blocks[i], &blocks[j]) {
                    graph.link(i, j, true);
                }
            }
        }
        Ok(graph)
    }

    /// R5: only the pairs of a slot just added, moved or removed. True if any changed.
    pub fn update_slot(&mut self, blocks: &[Block], slot: usize) -> bool {
        let mut changed = false;
        for (other, block) in blocks.iter().enumerate() {
            if other == slot {
                continue;
            }
            let connect = should_connect(&blocks[slot], block);
            if self.connected(slot, other) != connect {
                self.link(slot, other, connect);
                changed = true;
            }
        }
        changed
    }

    pub fn connected(&self, a: usize, b: usize) -> bool {
        self.rows[a].contains(b)
    }

    pub fn row(&self, slot: usize) -> &BlockSet {
        &self.rows[slot]
    }

    /// R4a: 0 when not connected.
    pub fn since(&self, a: usize, b: usize) -> u32 {
        self.since[pair(a, b)]
    }

    /// R4a: a connected pair counts as connected now. False if it is not connected.
    pub fn touch(&mut self, a: usize, b: usize) -> bool {
        let connected = a != b && self.connected(a, b);
        if connected {
            self.link(a, b, true);
        }
        connected
    }

    /// The same connections, whatever their order.
    pub fn same_connections(&self, other: &Self) -> bool {
        self.rows == other.rows
    }

    fn link(&mut self, a: usize, b: usize, on: bool) {
        self.rows[a].set(b, on);
        self.rows[b].set(a, on);
        self.since[pair(a, b)] = if on {
            self.clock += 1;
            self.clock
        } else {
            0
        };
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Range {
    start: u16,
    count: u16,
}

/// Connected components of the graph without its power effects. Each sums its sources into its post
/// effects in series.
#[derive(Clone, Debug)]
pub struct Chains {
    members: [u16; MAX_BLOCKS],
    ranges: [Range; MAX_BLOCKS],
    chain_of: [Option<u16>; MAX_BLOCKS],
    count: usize,
}

impl Default for Chains {
    fn default() -> Self {
        Self {
            members: [0; MAX_BLOCKS],
            ranges: [Range::default(); MAX_BLOCKS],
            chain_of: [None; MAX_BLOCKS],
            count: 0,
        }
    }
}

impl Chains {
    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Slots, in the order their effects run.
    pub fn members(&self, chain: usize) -> &[u16] {
        let Range { start, count } = self.ranges[chain];
        &self.members[usize::from(start)..usize::from(start) + usize::from(count)]
    }

    pub fn chain_of(&self, slot: usize) -> Option<usize> {
        self.chain_of[slot].map(usize::from)
    }

    /// The members of the chain `slot` is in.
    pub fn around(&self, slot: usize) -> &[u16] {
        self.chain_of(slot).map_or(&[], |chain| self.members(chain))
    }

    /// Does `other` hold chain `chain` with the same members in the same order?
    pub fn unchanged_in(&self, chain: usize, other: &Self) -> bool {
        let members = self.members(chain);
        members.first().is_some_and(|&first| other.around(usize::from(first)) == members)
    }

    /// Depth first (v1 _ParseConnections) from each block of `order`, the creation order, taking a
    /// block's neighbours in the order they connected to it (R4a).
    pub fn rebuild(&mut self, blocks: &[Block], graph: &ConnectionGraph, order: &[u16]) {
        let mut open = BlockSet::EMPTY;
        for &slot in order {
            let slot = usize::from(slot);
            open.set(slot, !blocks[slot].kind.is_power_effect_like());
        }
        self.count = 0;
        self.chain_of = [None; MAX_BLOCKS];
        let mut placed = 0;
        let mut path = [0u16; MAX_BLOCKS];
        for &first in order {
            if !open.contains(usize::from(first)) {
                continue;
            }
            let start = placed;
            let mut depth = 0;
            let mut next = Some(usize::from(first));
            loop {
                if let Some(slot) = next {
                    open.set(slot, false);
                    self.chain_of[slot] = Some(self.count as u16);
                    self.members[placed] = slot as u16;
                    placed += 1;
                    path[depth] = slot as u16;
                    depth += 1;
                } else {
                    depth -= 1;
                }
                if depth == 0 {
                    break;
                }
                let current = usize::from(path[depth - 1]);
                let neighbours = graph.row(current).iter().filter(|&slot| open.contains(slot));
                next = neighbours.min_by_key(|&slot| graph.since(current, slot));
            }
            self.ranges[self.count] = Range { start: start as u16, count: (placed - start) as u16 };
            self.count += 1;
        }
    }
}
