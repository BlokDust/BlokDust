//! What the UI draws, packed as flat arrays. Each `bd_pack_…` returns how many entries it wrote.
use crate::Host;

/// [x, y, size] in grid units.
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_particles(host: &mut Host) -> i32 {
    let particles = host.tree.viewed(host.view).particles();
    for (out, particle) in host.particles.chunks_exact_mut(3).zip(particles) {
        out.copy_from_slice(&[particle.x as f32, particle.y as f32, particle.size]);
    }
    particles.len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_particles(host: &mut Host) -> *mut f32 {
    host.particles.as_mut_ptr()
}

/// Connected block ids [a, b], the oldest connection first (R4a).
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_connections(host: &mut Host) -> i32 {
    host.tree.viewed(host.view).connections(&mut host.pairs) as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_pairs(host: &mut Host) -> *mut u32 {
    host.pairs.as_mut_ptr().cast()
}

/// The ids of blocks with power, whose connection lines v1 draws thick.
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_powered(host: &mut Host) -> i32 {
    let blocks = host.tree.viewed(host.view).blocks().iter();
    let powered = blocks.filter(|block| block.alive && block.power() > 0);
    host.powered.iter_mut().zip(powered).map(|(out, block)| *out = block.id).count() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_powered(host: &mut Host) -> *mut u32 {
    host.powered.as_mut_ptr()
}

/// [x0, y0, x1, y1] in grid units.
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_beams(host: &mut Host) -> i32 {
    let beams = host.tree.viewed(host.view).beams();
    for (out, beam) in host.beams.chunks_exact_mut(4).zip(beams) {
        out.copy_from_slice(&[beam.x0, beam.y0, beam.x1, beam.y1].map(|x| x as f32));
    }
    beams.len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_beams(host: &mut Host) -> *mut f32 {
    host.beams.as_mut_ptr()
}

/// [block id, seconds] for each sampler voice and grain sounding.
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_playheads(host: &mut Host) -> i32 {
    let count = host.tree.viewed(host.view).playheads(&mut host.playheads);
    for (out, playhead) in host.playheads_out.chunks_exact_mut(2).zip(&host.playheads[..count]) {
        out.copy_from_slice(&[playhead.block as f32, playhead.seconds]);
    }
    count as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_playheads(host: &mut Host) -> *mut f32 {
    host.playheads_out.as_mut_ptr()
}

/// [block id, v0, v1, v2, v3], the open panels' readouts.
#[unsafe(no_mangle)]
pub extern "C" fn bd_pack_monitors(host: &mut Host) -> i32 {
    let count = host.tree.viewed(host.view).monitors(&mut host.monitors);
    for (out, monitor) in host.monitors_out.chunks_exact_mut(5).zip(&host.monitors[..count]) {
        out[0] = monitor.block as f32;
        out[1..].copy_from_slice(&monitor.values);
    }
    count as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn bd_monitors(host: &mut Host) -> *mut f32 {
    host.monitors_out.as_mut_ptr()
}

/// Is a source sounding?
#[unsafe(no_mangle)]
pub extern "C" fn bd_block_gate(host: &mut Host, id: u32) -> i32 {
    host.tree.viewed(host.view).block(id).is_some_and(|block| block.gated()).into()
}

/// A param's value now, which the engine may have changed itself (a Toggle that was hit), so a
/// saved patch keeps it as v1's did. 0 if there is none.
#[unsafe(no_mangle)]
pub extern "C" fn bd_block_param(host: &mut Host, id: u32, param: i32) -> f64 {
    let block = host.tree.viewed(host.view).block(id);
    block.and_then(|block| block.params.get(param as usize)).copied().unwrap_or(0.0)
}
