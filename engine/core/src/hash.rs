//! Canonical hashes for golden tests, shared by unit tests, `bd render`, WASM and the plugin test
//! host: FNV-1a 64 over little-endian bytes.
use crate::events::Event;

pub const FNV_OFFSET: u64 = 14695981039346656037;

pub fn fnv1a(bytes: impl IntoIterator<Item = u8>, seed: u64) -> u64 {
    bytes.into_iter().fold(seed, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(1099511628211))
}

/// One channel's float32 samples; feed the result back in to hash a stream in pieces.
pub fn audio(samples: &[f32], seed: u64) -> u64 {
    fnv1a(samples.iter().flat_map(|x| x.to_le_bytes()), seed)
}

pub fn stereo(left: u64, right: u64) -> u64 {
    fnv1a(right.to_le_bytes(), left)
}

/// Each event as five int64s: sample, tick, type, block, other.
pub fn events(events: &[Event], seed: u64) -> u64 {
    events.iter().fold(seed, |hash, event| {
        let fields = [
            event.sample,
            i64::from(event.tick),
            event.kind as i64,
            i64::from(event.block),
            i64::from(event.other),
        ];
        fnv1a(fields.iter().flat_map(|x| x.to_le_bytes()), hash)
    })
}
