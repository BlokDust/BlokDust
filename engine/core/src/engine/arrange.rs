//! Arranged sources (AUDIO-0002): note effects (Random Note, Chord, Arpeggiator) and keyboards whose
//! keys only set the pitch.
use super::Engine;
use super::voices::NoteOn;
use crate::block::{ArrangedKey, ArrangedNote, Block, HeldKey, Voice, Voicing};
use crate::command::Command;
use crate::config::{BlockId, TICK_RATE, VOICES};
use crate::generated::BlockType;
use crate::generated::param::*;
use crate::num::{choice, clamp, lround, max, min};
use crate::sort::sort_by_less;

/// What makes a source play its notes anew; without one, only what changed starts or stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trigger {
    /// Power arrived, or a hit struck it.
    Power,
    Key,
}

/// The note effects in a source's chain, by slot.
#[derive(Clone, Copy, Debug)]
struct NoteEffects {
    random: Option<usize>,
    chord: Option<usize>,
    arpeggiator: Option<usize>,
}

const MAX_NOTES: usize = 64;

/// The notes a source should be sounding.
struct Notes {
    list: [ArrangedNote; MAX_NOTES],
    count: usize,
}

impl Notes {
    fn new() -> Self {
        Self { list: [ArrangedNote::default(); MAX_NOTES], count: 0 }
    }

    fn push(&mut self, note: ArrangedNote) {
        if self.count < MAX_NOTES {
            self.list[self.count] = note;
            self.count += 1;
        }
    }

    fn sounding(&self) -> &[ArrangedNote] {
        &self.list[..self.count]
    }

    fn sort(&mut self) {
        sort_by_less(&mut self.list[..self.count], |a, b| a.pitch() < b.pitch());
    }
}

impl ArrangedNote {
    fn pitch(&self) -> f64 {
        f64::from(if self.key >= 0 { self.key } else { 60 }) + self.offset + self.bend
    }

    fn is_played_by(&self, voice: &Voice) -> bool {
        voice.active
            && voice.controller == self.controller
            && voice.key == self.key
            && voice.channel == self.channel
            && voice.offset == self.offset
    }
}

/// Semitones, bottom to top: none, sus2, minor, major, sus4, minor 7th, 7th, major 7th (R10f).
const CHORDS: [&[i32]; 8] = [
    &[0],
    &[0, 2, 7],
    &[0, 3, 7],
    &[0, 4, 7],
    &[0, 5, 7],
    &[0, 3, 7, 10],
    &[0, 4, 7, 10],
    &[0, 4, 7, 11],
];
/// Random Note's range (MIDI): C1 to B7.
const RANDOM_LOW: i32 = 24;
const RANDOM_HIGH: i32 = 107;

fn key_param(value: f64) -> i32 {
    lround(value).rem_euclid(12)
}

impl Block {
    /// A source's own tuning in whole semitones, so a Chord picks by the note heard.
    fn tuning(&self) -> i32 {
        let param = match self.block_type {
            BlockType::SourceTone => source_tone::TRANSPOSE,
            BlockType::SourceWavetable => source_wavetable::TRANSPOSE,
            BlockType::SourceSample | BlockType::SourceGranular => source_sample::PLAYBACK_RATE,
            _ => return 0,
        };
        lround(self.params[param])
    }

    /// Random Note's pick (R10h): every note in its range, weighted by its bar after Key, or none
    /// when no note has weight.
    fn pick_random(&mut self) -> Option<i32> {
        use fx_random_note::{HIGH, KEY, LOW, W0};
        let key = key_param(self.params[KEY]);
        let a = choice(self.params[LOW], RANDOM_LOW, RANDOM_HIGH);
        let b = choice(self.params[HIGH], RANDOM_LOW, RANDOM_HIGH);
        let bars = &self.params[W0..W0 + 12];
        let weight = |note: i32| clamp(bars[(note - key).rem_euclid(12) as usize], 0.0, 1.0);
        let notes = a.min(b)..=a.max(b);
        let total = notes.clone().fold(0.0, |sum, note| sum + weight(note));
        if total.is_nan() || total <= 0.0 {
            return None;
        }
        let mut left = f64::from(self.rng.next_u32()) * (1.0 / 4294967296.0) * total;
        let mut last = None;
        for note in notes {
            let weight = weight(note);
            if weight <= 0.0 {
                continue;
            }
            last = Some(note);
            left -= weight;
            if left < 0.0 {
                break;
            }
        }
        last
    }

    /// The panel's light-up (UI-0016): the note picked or voiced, and how many so far.
    fn show_note(&mut self, midi: i32) {
        self.monitor[0] = midi.rem_euclid(12) as f32;
        self.monitor[1] += 1.0;
    }
}

/// One chord note's interval. Smooth moves it to the octave nearest the previous chord's notes,
/// within an octave of the note in.
fn voice_interval(interval: i32, root: i32, previous: &[f64]) -> i32 {
    let mut best = (1e9, interval);
    for shift in [-24, -12, 0, 12] {
        let moved = interval + shift;
        if !(-12..=12).contains(&moved) {
            continue;
        }
        let distance = previous
            .iter()
            .fold(1e9, |nearest, note| min(nearest, (f64::from(root + moved) - note).abs()));
        let closer = (moved - interval).abs() < (best.1 - interval).abs();
        if distance < best.0 || (distance == best.0 && closer) {
            best = (distance, moved);
        }
    }
    best.1
}

impl Engine {
    pub(super) fn keys_set_pitch(&self, controller: &Block) -> bool {
        match controller.block_type {
            BlockType::InputStageIn => self.outside_keys.pitch_only,
            BlockType::InputComputerKeyboard => {
                controller.on(input_computer_keyboard::KEYS_SET_PITCH)
            }
            BlockType::InputMidiController => controller.on(input_midi_controller::KEYS_SET_PITCH),
            BlockType::InputTouchpad => controller.on(input_touchpad::KEYS_SET_PITCH),
            _ => false,
        }
    }

    fn note_effects(&self, slot: usize) -> NoteEffects {
        NoteEffects {
            random: self.last_in_chain(slot, BlockType::FxRandomNote),
            chord: self.last_in_chain(slot, BlockType::FxChord),
            arpeggiator: self.last_in_chain(slot, BlockType::FxArpeggiator),
        }
    }

    pub(super) fn wants_arranged(&self, slot: usize) -> bool {
        let effects = self.note_effects(slot);
        effects.random.is_some()
            || effects.chord.is_some()
            || effects.arpeggiator.is_some()
            || self.controllers(slot).any(|controller| self.keys_set_pitch(controller))
    }

    /// A controller's key joins or leaves the held ones; pressing a sounding key is a trigger.
    pub(super) fn arranged_key(
        &mut self,
        slot: usize,
        controller: BlockId,
        key: i32,
        channel: i32,
        on: bool,
        pitch_only: bool,
        poly: bool,
    ) {
        let held = HeldKey { key: key as i16, channel: channel as i16, controller };
        let arrangement = &mut self.blocks[slot].arrangement;
        let mut kept = 0;
        for i in 0..arrangement.key_count {
            if arrangement.keys[i].held != held {
                arrangement.keys[kept] = arrangement.keys[i];
                kept += 1;
            }
        }
        if on {
            if kept == arrangement.keys.len() {
                arrangement.keys.copy_within(1.., 0);
                kept -= 1;
            }
            arrangement.keys[kept] = ArrangedKey { held, pitch_only, poly, ..Default::default() };
            kept += 1;
        }
        arrangement.key_count = kept;
        self.arrange(slot, (on && !pitch_only).then_some(Trigger::Key));
        self.blocks[slot].update_note_power();
    }

    /// The held key itself slides, so the note effects work from where it is.
    pub(super) fn bend_arranged_keys(&mut self, slot: usize, id: BlockId, command: &Command) {
        let (key, channel) = (i16::from(command.param), command.channel() as i16);
        let played = HeldKey { key, channel, controller: id };
        let arrangement = &mut self.blocks[slot].arrangement;
        let mut held = false;
        for key in &mut arrangement.keys[..arrangement.key_count] {
            if key.held == played {
                key.bend = clamp(command.value, -96.0, 96.0);
                held = true;
            }
        }
        if held {
            self.arrange(slot, None);
        }
    }

    /// Works out the notes an arranged source should be sounding and makes its voices match. The
    /// notes in are its held keys, or with none its own note; they sound while it has power or a
    /// sounding key is held.
    pub(super) fn arrange(&mut self, slot: usize, trigger: Option<Trigger>) {
        let block = &mut self.blocks[slot];
        let arrangement = &mut block.arrangement;
        let sounding_key =
            arrangement.keys[..arrangement.key_count].iter().any(|key| !key.pitch_only);
        let gate = block.power_on || sounding_key;
        let started = gate && !arrangement.gate;
        arrangement.gate = gate;
        if !gate {
            arrangement.random_note = None;
            self.release_all_voices(slot);
            return;
        }
        let effects = self.note_effects(slot);
        let mut notes = self.notes_in(slot);
        if let Some(random) = effects.random {
            self.randomise(slot, random, &mut notes, trigger);
        }
        if let Some(chord) = effects.chord {
            notes = self.voice_chords(slot, chord, &notes);
        }
        if let Some(arpeggiator) = effects.arpeggiator {
            self.arpeggiate(slot, arpeggiator, &mut notes, trigger, started);
        }
        notes.count = notes.count.min(self.blocks[slot].voice_count);
        self.sound(slot, &notes, sounding_key);
    }

    /// Of a sounding mono keyboard's keys only the newest counts.
    fn notes_in(&self, slot: usize) -> Notes {
        let arrangement = &self.blocks[slot].arrangement;
        let keys = &arrangement.keys[..arrangement.key_count];
        let mut notes = Notes::new();
        for (i, key) in keys.iter().enumerate() {
            let mono = !key.pitch_only && !key.poly;
            let newer = |later: &ArrangedKey| {
                later.held.controller == key.held.controller && !later.pitch_only
            };
            if mono && keys[i + 1..].iter().any(newer) {
                continue;
            }
            notes.push(ArrangedNote {
                controller: key.held.controller,
                key: i32::from(key.held.key),
                channel: i32::from(key.held.channel),
                offset: 0.0,
                bend: key.bend,
                source: Some(i as u8),
            });
        }
        if notes.count == 0 {
            notes.push(ArrangedNote::default());
        }
        notes
    }

    /// R10h: each held key keeps its own pick until power or a hit picks again for all; the source's
    /// own note picks at each trigger.
    fn randomise(
        &mut self,
        slot: usize,
        random: usize,
        notes: &mut Notes,
        trigger: Option<Trigger>,
    ) {
        if notes.list[0].source.is_none() {
            let kept = self.blocks[slot].arrangement.random_note;
            notes.list[0] = kept.filter(|_| trigger.is_none()).unwrap_or_else(|| {
                let pick = self.blocks[random].pick_random();
                self.blocks[random].show_note(pick.unwrap_or(60));
                ArrangedNote { key: pick.unwrap_or(-1), ..ArrangedNote::default() }
            });
            self.blocks[slot].arrangement.random_note = Some(notes.list[0]);
            return;
        }
        let again = trigger == Some(Trigger::Power);
        for note in &mut notes.list[..notes.count] {
            let Some(source) = note.source else { continue };
            let kept = self.blocks[slot].arrangement.keys[usize::from(source)].random;
            let pick = kept.filter(|_| !again).unwrap_or_else(|| {
                let effect = &mut self.blocks[random];
                let pick = effect.pick_random().unwrap_or(note.key);
                effect.show_note(pick);
                pick as i16
            });
            self.blocks[slot].arrangement.keys[usize::from(source)].random = Some(pick);
            note.offset = f64::from(i32::from(pick) - note.key);
        }
    }

    /// R10f: each note in plays the chord on its own note's bar, after Key.
    fn voice_chords(&mut self, slot: usize, chord: usize, notes: &Notes) -> Notes {
        let key = key_param(self.blocks[chord].params[fx_chord::KEY]);
        let smooth = self.blocks[chord].on(fx_chord::SMOOTH);
        let tuning = self.blocks[slot].tuning();
        let mut out = Notes::new();
        for note in notes.sounding() {
            let root = if note.key >= 0 { note.key } else { 60 };
            let root = lround(f64::from(root) + note.offset);
            let bar = (root + tuning - key).rem_euclid(12) as usize;
            let bars = &self.blocks[chord].params[fx_chord::Q0..fx_chord::Q0 + 12];
            let quality = choice(bars[bar], 0, CHORDS.len() as i32 - 1);
            let tag = quality + if smooth { CHORDS.len() as i32 } else { 0 };
            let arrangement = &mut self.blocks[slot].arrangement;
            let voicing = match note.source {
                Some(source) => &mut arrangement.keys[usize::from(source)].voicing,
                None => &mut arrangement.own_voicing,
            };
            if i32::from(voicing.root) != root || i32::from(voicing.quality) != tag {
                let intervals = CHORDS[quality as usize];
                let previous = if smooth {
                    &arrangement.last_chord[..arrangement.last_chord_count]
                } else {
                    &[]
                };
                *voicing = Voicing {
                    root: root as i16,
                    quality: tag as i8,
                    count: intervals.len() as u8,
                    offsets: voicing.offsets,
                };
                for (k, (offset, &interval)) in
                    voicing.offsets.iter_mut().zip(intervals).enumerate()
                {
                    let moves = k > 0 && !previous.is_empty();
                    let interval =
                        if moves { voice_interval(interval, root, previous) } else { interval };
                    *offset = interval as i8;
                }
                // A chord, not a lone note, is what the next one leads from.
                if intervals.len() > 1 {
                    arrangement.last_chord_count = intervals.len();
                    let chord = arrangement.last_chord.iter_mut().zip(voicing.offsets);
                    for (last, offset) in chord.take(intervals.len()) {
                        *last = f64::from(root + i32::from(offset));
                    }
                }
                let voiced = *voicing;
                self.blocks[chord].show_note(root + tuning);
                push_chord(&mut out, note, &voiced);
            } else {
                push_chord(&mut out, note, voicing);
            }
        }
        out
    }

    /// Plays one note at a time: timed, from its first note on the beat it is in; or per hit, where
    /// every trigger is the next note.
    fn arpeggiate(
        &mut self,
        slot: usize,
        arpeggiator: usize,
        notes: &mut Notes,
        trigger: Option<Trigger>,
        started: bool,
    ) {
        use fx_arpeggiator::{OCTAVES, PATTERN, PER_HIT};
        let beat_slot = self.arp_slot(arpeggiator);
        let effect = &mut self.blocks[arpeggiator];
        let per_hit = effect.on(PER_HIT);
        let octaves = choice(effect.params[OCTAVES], 1, 3);
        let pattern = choice(effect.params[PATTERN], 0, 3);
        let advance = if per_hit { trigger.is_some() } else { self.arp_stepping };
        let restart = started && !per_hit;
        let random = (restart || advance).then(|| effect.rng.next_u32());
        let arrangement = &mut self.blocks[slot].arrangement;
        if let Some(random) = random {
            arrangement.arp_random = random;
        }
        if restart {
            arrangement.arp_step = 0;
            // This tick's own step makes it 0.
            arrangement.arp_ticks = -1;
            arrangement.arp_slot = beat_slot;
        } else if advance {
            arrangement.arp_step += 1;
        }
        notes.sort();
        let base = notes.count;
        for octave in 1..octaves {
            for i in 0..base {
                let note = notes.list[i];
                notes.push(ArrangedNote { offset: note.offset + 12.0 * f64::from(octave), ..note });
            }
        }
        let count = notes.count;
        let step = arrangement.arp_step.max(0) as usize;
        let at = match pattern {
            0 => step % count,
            1 => count - 1 - step % count,
            2 if count > 1 => {
                let there_and_back = 2 * count - 2;
                let at = step % there_and_back;
                if at < count { at } else { there_and_back - at }
            }
            3 => arrangement.arp_random as usize % count,
            _ => 0,
        };
        notes.list[0] = notes.list[at];
        notes.count = 1;
        // Each step is struck again.
        if advance {
            self.release_all_voices(slot);
        }
    }

    fn arp_slot(&self, arpeggiator: usize) -> i64 {
        let division = self.blocks[arpeggiator].params[fx_arpeggiator::DIVISION];
        (self.beat / max(1.0 / 64.0, division) + 1e-9).floor() as i64
    }

    /// Lets go of voices no longer wanted and starts notes not yet sounding; the rest carry on.
    fn sound(&mut self, slot: usize, notes: &Notes, sounding_key: bool) {
        for index in 0..VOICES {
            let voice = &self.blocks[slot].voices[index];
            if voice.active && !notes.sounding().iter().any(|note| note.is_played_by(voice)) {
                self.release_voice(slot, index);
            }
        }
        // v1: a source held by a Power block alone plays the default envelope (R10b).
        let envelope_from_chain = sounding_key || self.blocks[slot].default_envelope_power == 0;
        for note in notes.sounding() {
            if !self.blocks[slot].voices.iter().any(|voice| note.is_played_by(voice)) {
                let on = NoteOn {
                    controller: note.controller,
                    key: note.key,
                    channel: note.channel,
                    poly: true,
                    glide: 0.0,
                    envelope_from_chain,
                    offset: note.offset,
                };
                self.voice_on(slot, &on);
            }
            for index in 0..VOICES {
                let voice = &mut self.blocks[slot].voices[index];
                if note.is_played_by(voice) && voice.bend != note.bend {
                    voice.bend = note.bend;
                    self.set_pitch(slot, index, 0.0);
                }
            }
        }
        self.blocks[slot].update_note_power();
    }

    /// Timed Arpeggiators move on, on the beat or at their own speed.
    pub(super) fn step_arpeggiators(&mut self) {
        use fx_arpeggiator::{PER_HIT, SPEED, SYNC};
        for k in 0..self.order.len() {
            let slot = self.slot_at(k);
            let arrangement = &self.blocks[slot].arrangement;
            if !arrangement.on || !arrangement.gate {
                continue;
            }
            let Some(arpeggiator) = self.last_in_chain(slot, BlockType::FxArpeggiator) else {
                continue;
            };
            let effect = &self.blocks[arpeggiator];
            if effect.on(PER_HIT) {
                continue;
            }
            let step = if effect.on(SYNC) {
                let beat_slot = self.arp_slot(arpeggiator);
                let arrangement = &mut self.blocks[slot].arrangement;
                std::mem::replace(&mut arrangement.arp_slot, beat_slot) != beat_slot
            } else {
                let speed = clamp(effect.params[SPEED], 0.25, 60.0);
                let every = lround(f64::from(TICK_RATE) / speed).max(1);
                let arrangement = &mut self.blocks[slot].arrangement;
                arrangement.arp_ticks += 1;
                let due = arrangement.arp_ticks >= every;
                if due {
                    arrangement.arp_ticks = 0;
                }
                due
            };
            if step {
                self.arp_stepping = true;
                self.arrange(slot, None);
                self.arp_stepping = false;
            }
        }
    }
}

fn push_chord(out: &mut Notes, note: &ArrangedNote, voicing: &Voicing) {
    for &offset in &voicing.offsets[..usize::from(voicing.count)] {
        out.push(ArrangedNote { offset: note.offset + f64::from(offset), ..*note });
    }
}
