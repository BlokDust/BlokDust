#![allow(clippy::disallowed_types)] // Loads wait for each other, never the audio thread.
use crate::MidiEvent;
use crate::held_midi::HeldMidi;
use blokdust_engine::EngineConfig;
use blokdust_engine::memory::{OutOfMemory, boxed, expect_room, filled};
use blokdust_engine::midi::MidiRouter;
use blokdust_engine::stages::EngineTree;
use blokdust_patch::Loaded;
use std::cell::UnsafeCell;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

const FADES_PER_SECOND: i32 = 100;

/// More than reading and loading a patch takes, per byte of its JSON.
const ROOM_PER_BYTE: usize = 256;
/// The same, whatever its length.
const ROOM_PER_PATCH: usize = 1 << 16;

pub enum LoadError {
    Patch(String),
    Memory,
}

impl From<OutOfMemory> for LoadError {
    fn from(_: OutOfMemory) -> Self {
        Self::Memory
    }
}

/// A loaded patch: its engines, and the MIDI parsers of its MIDI Input blocks.
struct World {
    engines: EngineTree,
    router: MidiRouter,
    next_retired: *mut World,
}

impl World {
    fn new(loaded: &Loaded, sample_rate: i32, polyphony: i32) -> Result<Box<Self>, OutOfMemory> {
        let config =
            EngineConfig { sample_rate, seed: loaded.seed, polyphony, ..EngineConfig::default() };
        let mut engines = EngineTree::new(config)?;
        for &command in &loaded.commands {
            if !engines.sender().push(command) {
                engines.root().prime();
                engines.sender().push(command);
            }
        }
        engines.root().prime();
        blokdust_patch::fill_stages(&mut engines, loaded)?;
        let mut router = MidiRouter::default();
        router.sync(engines.root().blocks());
        boxed(Self { engines, router, next_retired: null_mut() })
    }

    fn send(&mut self, message: [u8; 3]) {
        let engine = self.engines.root();
        self.router.message(message, -1, &mut |command| engine.apply_now(command));
    }
}

/// Frees a list of worlds linked by `next_retired`, or one world, or none.
fn free(mut world: *mut World) {
    while !world.is_null() {
        // SAFETY: every world was made by `Box::into_raw` and is freed only here, by whoever took
        // it out of the last place that pointed to it.
        world = unsafe { Box::from_raw(world) }.next_retired;
    }
}

/// Loads patches on any thread while one audio thread plays them.
pub struct Instrument {
    sample_rate: i32,
    max_block: usize,
    polyphony: i32,
    /// One loader at a time.
    loading: Mutex<()>,
    /// Built, not yet playing.
    pending: AtomicPtr<World>,
    /// Faded out; the next load frees them.
    retired: AtomicPtr<World>,
    notes_off: AtomicBool,
    player: UnsafeCell<Player>,
}

// SAFETY: `player` is for the audio thread alone (`player()`'s contract); the rest is atomics and a
// mutex.
unsafe impl Sync for Instrument {}
// SAFETY: it owns everything it points to.
unsafe impl Send for Instrument {}

impl Drop for Instrument {
    fn drop(&mut self) {
        free(*self.pending.get_mut());
        free(*self.retired.get_mut());
        let player = self.player.get_mut();
        free(player.fading);
        free(player.current);
    }
}

impl Instrument {
    pub fn new(
        sample_rate: i32,
        max_block: usize,
        polyphony: i32,
    ) -> Result<Box<Self>, OutOfMemory> {
        let player = Player {
            current: null_mut(),
            fading: null_mut(),
            fade_position: 0,
            fade_length: (sample_rate / FADES_PER_SECOND).max(1),
            fade_left: filled(0.0, max_block)?,
            fade_right: filled(0.0, max_block)?,
            held: HeldMidi::default(),
        };
        boxed(Self {
            sample_rate,
            max_block,
            polyphony,
            loading: Mutex::new(()),
            pending: AtomicPtr::new(null_mut()),
            retired: AtomicPtr::new(null_mut()),
            notes_off: AtomicBool::new(false),
            player: UnsafeCell::new(player),
        })
    }

    /// Builds a patch to crossfade to. Returns what this version dropped from it.
    pub fn load(&self, json: &[u8]) -> Result<Vec<String>, LoadError> {
        expect_room(json.len().saturating_mul(ROOM_PER_BYTE).saturating_add(ROOM_PER_PATCH))?;
        let patch = blokdust_patch::parse(json)
            .ok_or_else(|| LoadError::Patch("patch is not JSON".into()))?;
        let loaded = blokdust_patch::load(&patch).map_err(LoadError::Patch)?;
        let world = World::new(&loaded, self.sample_rate, self.polyphony)?;
        let _one_at_a_time = self.loading.lock().map_err(|_| LoadError::Memory)?;
        free(self.retired.swap(null_mut(), Ordering::Acquire));
        free(self.pending.swap(Box::into_raw(world), Ordering::AcqRel));
        Ok(loaded.warnings)
    }

    pub fn request_all_notes_off(&self) {
        self.notes_off.store(true, Ordering::Release);
    }

    /// # Safety
    /// For the audio thread, one at a time.
    #[expect(clippy::mut_from_ref, reason = "the caller promises there is only one")]
    pub unsafe fn player(&self) -> &mut Player {
        // SAFETY: this function's own contract.
        unsafe { &mut *self.player.get() }
    }

    /// Hands a world the audio thread is done with to the next loader.
    fn retire(&self, world: *mut World) {
        let mut head = self.retired.load(Ordering::Relaxed);
        loop {
            // SAFETY: the caller owns `world` until the exchange below publishes it.
            unsafe { (*world).next_retired = head };
            let swapped = self.retired.compare_exchange_weak(
                head,
                world,
                Ordering::Release,
                Ordering::Relaxed,
            );
            match swapped {
                Ok(_) => return,
                Err(newer) => head = newer,
            }
        }
    }
}

/// What the audio thread owns.
pub struct Player {
    current: *mut World,
    /// The patch before, while it fades out.
    fading: *mut World,
    fade_position: i32,
    fade_length: i32,
    fade_left: Vec<f32>,
    fade_right: Vec<f32>,
    held: HeldMidi,
}

impl Player {
    fn worlds(&mut self) -> impl Iterator<Item = &mut World> {
        // SAFETY: the player owns both, they are never the same one, and `&mut self` keeps them
        // borrowed.
        [self.current, self.fading].into_iter().filter_map(|world| unsafe { world.as_mut() })
    }

    fn send(&mut self, message: [u8; 3]) {
        self.held.message(message);
        for world in self.worlds() {
            world.send(message);
        }
    }

    /// Starts the newest loaded patch, holding what the hands hold.
    fn take_pending(&mut self, instrument: &Instrument) {
        if !self.fading.is_null() {
            return;
        }
        let next = instrument.pending.swap(null_mut(), Ordering::AcqRel);
        // SAFETY: a loader gave it up by publishing it, and the exchange took it.
        let Some(world) = (unsafe { next.as_mut() }) else { return };
        self.fading = self.current;
        self.fade_position = 0;
        self.held.replay(&mut |message| world.send(message));
        self.current = next;
    }

    pub fn process(
        &mut self,
        instrument: &Instrument,
        events: &[MidiEvent],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        self.take_pending(instrument);
        if instrument.notes_off.swap(false, Ordering::AcqRel) {
            for channel in 0..16 {
                self.send([0xB0 | channel, 123, 0]);
            }
        }
        let (mut done, mut next) = (0, 0);
        while done < left.len() {
            let end = left.len().min(done + instrument.max_block);
            let last = end == left.len();
            let rest = &events[next..];
            let count =
                rest.iter().take_while(|event| last || (event.offset as usize) < end).count();
            let piece = (&mut left[done..end], &mut right[done..end]);
            self.render_piece(instrument, &rest[..count], done, piece);
            next += count;
            done = end;
        }
    }

    fn render_piece(
        &mut self,
        instrument: &Instrument,
        events: &[MidiEvent],
        start: usize,
        (left, right): (&mut [f32], &mut [f32]),
    ) {
        for World { engines, router, .. } in self.worlds() {
            router.sync(engines.root().blocks());
        }
        let mut done = 0;
        for event in events {
            let at = (event.offset as usize).saturating_sub(start).min(left.len());
            if at > done {
                self.render_span(instrument, &mut left[done..at], &mut right[done..at]);
                done = at;
            }
            let [status, d1, d2] = event.data;
            if event.size >= 2 && (0x80..0xF0).contains(&status) {
                let d2 = if event.size > 2 { d2 & 0x7F } else { 0 };
                self.send([status, d1 & 0x7F, d2]);
            }
        }
        self.render_span(instrument, &mut left[done..], &mut right[done..]);
        for world in self.worlds() {
            world.engines.root().clear_events();
        }
    }

    fn render_span(&mut self, instrument: &Instrument, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        if n == 0 {
            return;
        }
        // SAFETY: the player owns both worlds, and they are never the same one.
        let (current, fading) = unsafe { (self.current.as_mut(), self.fading.as_mut()) };
        let Some(current) = current else {
            left.fill(0.0);
            right.fill(0.0);
            return;
        };
        current.engines.root().process([&[], &[]], left, right);
        let Some(fading) = fading else { return };
        let (old_left, old_right) = (&mut self.fade_left[..n], &mut self.fade_right[..n]);
        fading.engines.root().process([&[], &[]], old_left, old_right);
        for i in 0..n {
            if self.fade_position >= self.fade_length {
                break;
            }
            self.fade_position += 1;
            let level = self.fade_position as f32 / self.fade_length as f32;
            left[i] = left[i] * level + old_left[i] * (1.0 - level);
            right[i] = right[i] * level + old_right[i] * (1.0 - level);
        }
        if self.fade_position >= self.fade_length {
            instrument.retire(std::mem::replace(&mut self.fading, null_mut()));
        }
    }
}
