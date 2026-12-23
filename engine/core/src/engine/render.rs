//! Audio: the timeline cut at ticks and fades, each chain rendered, the mix and the master stage.
use super::sources::{Bus, Playing};
use super::{Engine, Fade};
use crate::block::Effect;
use crate::block_set::BlockSet;
use crate::config::{MAX_LISTENERS, MAX_SEGMENT, MAX_STAGES};
use crate::generated::param::{power_sound_laser, source_audio_in, source_stage};
use crate::generated::{BlockKind, BlockType};
use crate::num::{clamp, lround, max};

/// The parts a chain is made of besides its own sources.
#[derive(Clone, Copy, Default)]
struct Parts {
    /// Audio In: it skips the master stage, so alone it passes the input through as is.
    host: bool,
    stage: bool,
}

/// The input for one segment.
fn segment(channel: &[f32], from: usize, n: usize) -> Option<&[f32]> {
    (!channel.is_empty()).then(|| &channel[from..from + n])
}

impl Engine {
    /// Renders the next `left.len()` samples. An empty input channel is absent; the right falls
    /// back to the left.
    pub fn process(&mut self, input: [&[f32]; 2], left: &mut [f32], right: &mut [f32]) {
        let frames = left.len();
        let mut done = 0;
        while done < frames {
            let next_tick = self.tick_sample(self.tick);
            if self.sample == next_tick {
                self.prime();
                self.run_tick();
                self.tick = self.tick.wrapping_add(1);
                continue;
            }
            if self.routing_dirty {
                self.begin_routing_fade();
            }
            let mut n = (frames - done).min(MAX_SEGMENT);
            n = n.min((next_tick - self.sample) as usize);
            // The routing switches exactly at a fade's end.
            if self.fade != Fade::Idle {
                n = n.min((self.fade_length - self.fade_position) as usize);
            }
            self.take_input(input, done, n);
            let end = done + n;
            self.render(&mut left[done..end], &mut right[done..end]);
            done = end;
            self.sample += n as i64;
        }
    }

    fn take_input(&mut self, [left, right]: [&[f32]; 2], from: usize, n: usize) {
        self.has_input = !left.is_empty() || !right.is_empty();
        if !self.has_input {
            return;
        }
        match segment(left, from, n) {
            Some(left) => self.input.left[..n].copy_from_slice(left),
            None => self.input.left[..n].fill(0.0),
        }
        let right = segment(right, from, n).unwrap_or(&self.input.left[..n]);
        self.input.right[..n].copy_from_slice(right);
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        self.mix.clear(n);
        self.render_stages(n);
        let heard = self.chains_heard(n);
        let mut any_direct = false;
        for chain in 0..self.audio_chains.len() {
            let direct = self.render_chain(chain, n);
            if let Some(heard) = &heard {
                self.overhear(chain, heard, n);
            }
            if direct && !any_direct {
                any_direct = true;
                self.direct.clear(n);
            }
            self.mix_chain(chain, direct, n);
        }
        if heard.is_some() {
            self.listen(n);
        }
        self.skip_unchained_lfos(n);
        self.master(left, right, any_direct);
        self.advance_fade(n);
    }

    /// Inner worlds render the same samples whether or not their block is in a chain yet, so their
    /// clocks never drift from this one. The host input reaches the blocks in them too.
    fn render_stages(&mut self, n: usize) {
        for place in 0..MAX_STAGES {
            let Some(mut inner) = self.stages[place] else { continue };
            let inner = inner.engine();
            let samples = if self.has_input { n } else { 0 };
            let input = [&self.input.left[..samples], &self.input.right[..samples]];
            let (left, right) = self.stage_output[place].split(n);
            inner.process(input, left, right);
            inner.clear_events();
        }
    }

    /// The chains each Sound Laser hears: those of the sources it touches.
    fn chains_heard(&mut self, n: usize) -> Option<[BlockSet; MAX_LISTENERS]> {
        self.listener_places.taken().next()?;
        let mut heard = [BlockSet::EMPTY; MAX_LISTENERS];
        for (place, slot) in self.listener_places.taken() {
            self.listener_mix[place][..n].fill(0.0);
            for source in self.graph.row(slot).iter() {
                if let Some(chain) = self.audio_chains.chain_of(source) {
                    heard[place].insert(chain);
                }
            }
        }
        Some(heard)
    }

    /// As it sounds: after the chain's effects, in mono.
    fn overhear(&mut self, chain: usize, heard: &[BlockSet; MAX_LISTENERS], n: usize) {
        for (heard, mix) in heard.iter().zip(&mut self.listener_mix) {
            if !heard.contains(chain) {
                continue;
            }
            let chain = self.chain.left[..n].iter().zip(&self.chain.right[..n]);
            for (sum, (l, r)) in mix[..n].iter_mut().zip(chain) {
                *sum += 0.5 * (l + r);
            }
        }
    }

    /// What each Sound Laser heard, through its Band, as a peak that falls away. Per sample, so it
    /// does not depend on how the timeline is cut.
    fn listen(&mut self, n: usize) {
        for (place, slot) in self.listener_places.taken() {
            let laser = &mut self.blocks[slot];
            let filtered = lround(laser.params[power_sound_laser::BAND]) != 0;
            let Effect::Hearing(filters) = &mut laser.effect else { continue };
            let mut level = laser.listen_level;
            for &x in &self.listener_mix[place][..n] {
                let x = if filtered {
                    let x = filters[0].process(x);
                    filters[1].process(x)
                } else {
                    x
                };
                level = max(f64::from(x.abs()), level * self.listen_decay);
            }
            laser.listen_level = if level < 1e-30 { 0.0 } else { level };
        }
    }

    /// Vibrato and Scuzz detune every oscillator in their chain, added up.
    fn detune_chain(&mut self, chain: usize, n: usize) -> bool {
        let mut detuned = false;
        for &member in self.audio_chains.members(chain) {
            let block = &mut self.blocks[usize::from(member)];
            let Effect::Detune(lfo) = &mut block.effect else { continue };
            if !detuned {
                self.detune[..n].fill(0.0);
                detuned = true;
            }
            for cents in &mut self.detune[..n] {
                *cents += lfo.next(&self.shared.wavetables);
            }
        }
        detuned
    }

    /// Tone LFOs run from their creation, in a chain or not.
    fn skip_unchained_lfos(&mut self, n: usize) {
        for &slot in &self.order {
            let slot = usize::from(slot);
            if let Effect::Detune(lfo) = &mut self.blocks[slot].effect
                && self.audio_chains.chain_of(slot).is_none()
            {
                lfo.skip(n);
            }
        }
    }

    /// Leaves the chain's sound in `chain`. True if it holds the host input, and so skips the
    /// master stage.
    fn render_chain(&mut self, chain: usize, n: usize) -> bool {
        self.chain.clear(n);
        let detuned = self.detune_chain(chain, n);
        let mut parts = Parts::default();
        let members = self.audio_chains.members(chain).len();
        for m in 0..members {
            let slot = usize::from(self.audio_chains.members(chain)[m]);
            let block = &self.blocks[slot];
            if block.alive && block.kind == BlockKind::AudioSource {
                self.add_source(slot, detuned, &mut parts, n);
            }
        }
        if parts.stage {
            self.chain.add(&self.chain_stage, n, 1.0);
        }
        if parts.host {
            // Its other sources take the master volume here instead.
            let gain = self.master_gain as f32;
            let (left, right) = self.chain.split(n);
            for (x, host) in left.iter_mut().zip(&self.chain_host.left[..n]) {
                *x = *x * gain + host;
            }
            for (x, host) in right.iter_mut().zip(&self.chain_host.right[..n]) {
                *x = *x * gain + host;
            }
        }
        for m in 0..members {
            let slot = usize::from(self.audio_chains.members(chain)[m]);
            self.run_effect(slot, n);
        }
        parts.host
    }

    fn add_source(&mut self, slot: usize, detuned: bool, parts: &mut Parts, n: usize) {
        let rate = self.rate();
        let block = &mut self.blocks[slot];
        let host_input = block.block_type == BlockType::SourceAudioIn
            || (block.block_type == BlockType::SourceMicrophone && self.host_input);
        if host_input {
            if !parts.host {
                parts.host = true;
                self.chain_host.clear(n);
            }
            if self.has_input {
                let gain = block.params[source_audio_in::GAIN] as f32;
                self.chain_host.add(&self.input, n, gain);
            }
            return;
        }
        let (left, right) = self.chain.split(n);
        let mut bus = Bus { left, right };
        match block.block_type {
            BlockType::SourceMicrophone => {
                let input = (&self.input.left[..n], &self.input.right[..n]);
                block.play_microphone(self.has_input.then_some(input), rate, &mut bus);
            }
            BlockType::SourceStage => {
                let Some(place) = block.pool.filter(|&place| self.stages[place].is_some()) else {
                    return;
                };
                if !parts.stage {
                    parts.stage = true;
                    self.chain_stage.clear(n);
                }
                let gain = clamp(block.params[source_stage::GAIN], 0.0, 4.0) as f32;
                self.chain_stage.add(&self.stage_output[place], n, gain);
            }
            _ => {
                let playing = Playing {
                    shared: &self.shared,
                    detune: detuned.then_some(&self.detune[..n]),
                    rate,
                    gain_glide: self.gain_glide,
                };
                block.play_source(&playing, &mut bus);
            }
        }
    }

    fn mix_chain(&mut self, chain: usize, direct: bool, n: usize) {
        let mix = if direct { &mut self.direct } else { &mut self.mix };
        if self.fade == Fade::Idle || !self.fading_chains.contains(chain) {
            mix.add(&self.chain, n, 1.0);
            return;
        }
        let (left, right) = mix.split(n);
        let chain = self.chain.left[..n].iter().zip(&self.chain.right[..n]);
        for (i, ((sum_left, sum_right), (l, r))) in
            (self.fade_position..).zip(left.iter_mut().zip(right).zip(chain))
        {
            let t = f64::from(i) / f64::from(self.fade_length);
            let gain = if self.fade == Fade::Out { 1.0 - t } else { t };
            *sum_left += (f64::from(*l) * gain) as f32;
            *sum_right += (f64::from(*r) * gain) as f32;
        }
    }

    /// v1's order: the chains, the master compressor, the master volume.
    fn master(&mut self, left: &mut [f32], right: &mut [f32], direct: bool) {
        let n = left.len();
        let (mix_left, mix_right) = self.mix.split(n);
        if self.use_compressor {
            for (l, r) in mix_left.iter_mut().zip(mix_right.iter_mut()) {
                self.compressor.process(l, r);
            }
        }
        for (out, x) in left.iter_mut().zip(mix_left) {
            *out = (f64::from(*x) * self.master_gain) as f32;
        }
        for (out, x) in right.iter_mut().zip(mix_right) {
            *out = (f64::from(*x) * self.master_gain) as f32;
        }
        if direct {
            for (out, x) in left.iter_mut().zip(&self.direct.left[..n]) {
                *out += x;
            }
            for (out, x) in right.iter_mut().zip(&self.direct.right[..n]) {
                *out += x;
            }
        }
        if self.safety_limit_on {
            for (l, r) in left.iter_mut().zip(right) {
                self.safety_limit.process(l, r);
            }
        }
    }
}
