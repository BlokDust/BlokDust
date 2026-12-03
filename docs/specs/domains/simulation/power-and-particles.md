---
id: SPEC-SIMULATION-POWER-AND-PARTICLES
title: Power, particles, lasers and logic
status: active
domain: simulation
adrs: [SIMULATION-0001, SIMULATION-0003, SIMULATION-0010]
updated: 2026-12-03
---
# Power, particles, lasers and logic

## Purpose
BlokDust's "physics": what powers a source, how particles and beams travel and hit, and how logic blocks react, in
deterministic engine time (SIMULATION-0001). "(v2)" marks behaviour v1 did not have.

## Requirements
**Power**
- **R1.** A source is *powered* while its power count > 0 (v1 `AddPower`/`RemovePower`). Powered, it sounds (gate
  on); unpowered, it releases.
- **R1a.** *(owner: v1 muted it unless powered)* The website's `Microphone` passes its input only while one of its
  voices sounds (power, a held key, a hit's pulse), ramping 5 ms each way. In the plugins it is the host's Audio Input
  and always on (PLUGIN-0002), as is `AudioIn`.
- **R1b.** *(owner)* Trashing an emitter leaves its particles flying (v1); CLEAR and opening a patch remove every
  particle in flight, in Stages too (engine `Reset` with id 0).
- **R2.** `Power` powers its connected sources. `Toggle` powers them while `on`. `Pulse` powers them for `pulseLength`
  seconds (default 0.15 s, v1 `Config.PulseLength`) each time it is triggered.
- **R2a.** *(v2, SIMULATION-0009)* `Power` with `cutByHits`: a particle that hits it is consumed and cuts its power for
  0.15 s (a new hit restarts the cut); a beam cuts it while it touches. Its sources let go at once and are struck
  again when power returns. Off (default), particles and beams pass through as in v1.
- **R2b.** *(v2, SIMULATION-0010)* A `Pulse` with `delay` > 0 (synced: `delayBeats` > 0, at the tempo when hit) fires
  that long after each hit, at the start of a tick, powering what is connected then for its length then. Each hit
  keeps its own wait; at most 16 wait per Pulse, more are dropped. The world POWER switch off and a transport start
  forget waiting hits. 0 (default) is R2.
- **R2c.** *(v2, SIMULATION-0005)* `Counter` is a switch with steps. Each hit (R5, R8) takes the next step of the
  Euclidean pattern E(`hits`, `steps`) read from `rotate` (step i is active iff ((i + rotate) mod steps) × hits mod
  steps < hits) or, when `pattern` ≥ 0, of its hand-set steps (step i active iff bit i is set; moving Steps, Hits or
  Rotate sets `pattern` to −1). On an active step it powers its connected blocks as an on Toggle does; a hit on an
  empty step turns it off. It goes back to step 1, off, when its world powers on (the world POWER switch, a transport
  start, its Stage gaining power) and on the panel's Reset (engine `ResetCounter`).
- **R2d.** *(v2, SIMULATION-0005)* `Chance` is a switch set at random: each hit (R5, R8) rolls once, on with
  probability `chance` (event `Pass`, it powers as an on Toggle does), else off (event `Block`), until the next hit. It
  starts off when its world powers on. Rolls come from the block's own stream, seeded by block id (R12).
- **R3.** Emitters and Lasers run when powered or when `selfPowered` is true.

**Particles**
- **R4.** A running Emitter emits one particle every `interval` seconds (v1 `rate` 80 frames → 1.333 s), at `angle`
  degrees (−90 = up), with `speed` (v1 3 units/frame → 180 units/s) and `range` (600 units); lifetime = range / speed.
  As v1, a new emitter's counter starts at 0, so a self-powered one first fires after one interval, and an unpowered
  one is primed, so it fires at once when powered.
- **R4a.** *(v2)* `offset` (0–1, default 0) makes an emitter late by that fraction: synced, its beat grid by
  `offset × division`; unsynced, the first particle after power by `offset × interval`, the rest an interval apart.
- **R5.** Each tick a particle hits the topmost block (highest z) whose hit outline contains it, Emitters excepted
  (R5b), and is consumed. `Void` (and a closed `Gate`, R5c) absorbs it; `Toggle`/`Pulse`/`Counter`/`Chance` perform
  their logic; a source gets a **pulse** of power for 0.15 s.
- **R5b.** *(v2, owner, SIMULATION-0004)* A particle that enters another Emitter (inside its hit outline now, outside
  the tick before) is consumed (event `Hit`) and that emitter fires one particle at once, powered or not. An emitter
  never catches particles born inside it: its own, or an overlapping emitter's.
- **R5c.** *(v2, SIMULATION-0011)* A `Gate` is open while a power block connected to it (Power, Toggle, Pulse, Counter,
  Chance) powers it, else closed; `invert` swaps the two. Closed, it absorbs particles as `Void` (event `Absorb`);
  open, they pass. Particles and beams never switch it. Its state is read every tick.
- **R5d.** *(v2, SIMULATION-0006)* A particle that enters a `Prism` is consumed (event `Split`); after the particle
  pass, `streams` (1–4) particles leave the Prism's centre fanned evenly across `spread` degrees around `angle`, at the
  particle's speed with the life it had left. The Prism never catches them. `rotate` turns `angle` as a Laser's (R9)
  while the world is on. With the particle pool full, the rest are dropped.
- **R5e.** *(v2, SIMULATION-0008, SIMULATION-0012)* A hit (or a Pulse or Counter firing) on a source that only earlier
  hits' pulses hold strikes it again on that tick (envelope from the start; an arranged source re-triggers its notes,
  so Random Note picks again). Power ends when the last pulse ends.
- **R6.** Particle size is 2 + rand(0..1) units from the patch PRNG (visual only).

**Lasers**
- **R7.** A running Laser casts a beam from its position at `angle` for `range` units (v1 default 275). The beam MUST
  stop at the nearest `Void` it crosses; every source and logic block whose outline it crosses before that is *hit*.
- **R7a.** *(v2)* The nearest `Void`, closed `Gate` (R7c) or `Prism` stops a beam. At a Prism it carries on from the
  centre as its streams (R5d's angles), each with the length left. A path crosses at most 8 Prisms and never one twice
  (it goes straight through instead); a laser casts at most 64 beams and is never hit by its own.
- **R7b.** *(v2, SIMULATION-0007)* A `Sound Laser` casts a beam as a Laser (R7, R7a; it does not turn), on while the
  level of its connected sources is above `threshold` dB (`invert`: below) and for at least `hold` seconds after. It
  hears each chain after its effects, mono, through `band` (0 all; 1 < 250 Hz; 2 250 Hz–2.5 kHz; 3 > 2.5 kHz), as a
  peak falling with a 50 ms time constant, read at each tick's sample. Nothing powers it; particles pass through it.
  Up to 8 listen at once; more stay dark.
- **R7c.** *(v2, SIMULATION-0011)* A closed `Gate` stops a beam as `Void`; an open one lets it through, from the tick it
  opens.
- **R8.** A newly hit source gains power while hit (not a pulse) and loses it when the beam leaves; a newly hit logic
  block performs its logic once.
- **R9.** With `rotate` ≠ 0 and running, the angle advances `rotate` × 0.6 deg/s (v1: rotate/100 deg per frame).
- **R9a.** *(v2)* With `restart`, a Laser starts from its `angle` each time it starts turning: free, when it gains
  power (Toggle, Pulse, Counter step, Power, a beam or a press); synced, when it starts running, counting its turn from
  then instead of beat 0. A transport start counts as a start. Off (default, v1), it carries on from where it stopped.
- **R10.** Lasers hit and power other Emitters and Lasers (they are sources in v1).
- **R10a.** *(v2, SIMULATION-0012)* A pulse (a particle hit, a Pulse firing, a Counter's active step) reaching an
  Emitter or Laser that only hits hold (no Power, Toggle, press, key or `selfPoweredMode`) fires it on its next tick:
  an Emitter fires one particle and starts its timing over; a Laser's beam hits everything it is on again (R8's
  actions; R5e for sources; an Emitter or Laser only hits hold fires again). Power is unchanged.

**Sources and notes**
- **R10b.** A source's ADSR at gate-on: the default (A 0.01, D 0.5, S 0.5, R 0.01 s) when Power or Toggle holds the
  gate; otherwise the last Envelope block in its chain's (v1, where pre-effects apply after Power triggers;
  docs/reference/v1-audio.md).
- **R10c.** Holding the pointer on a source (audio source, Emitter, Laser: v1 `Source`) powers it until release
  (v1 `MouseDown/MouseUp`), including a block just dragged out of a menu; engine `Press`. Pressing effects, Power,
  Toggle or Pulse does nothing. A press uses the chain's Envelope (R10b).
- **R10d.** Sources have voices as v1 `Source`: voice 0 is shared by power and mono controllers; a connected
  controller with Poly gives 9 voices, a key each (none free: the oldest is stolen without retrigger). A mono key
  pressed while the mono voice sounds changes pitch without retriggering, gliding linearly over `glide` seconds (only
  with ≤ 1 voice active); a Granular's next grains take the new note at once and sounding grains keep theirs (v1
  `Granular.SetPitch`). Releasing the sounding key releases the voice (an older held key does not take over); if the
  source is powered, power takes the voice back at the default note. Disconnecting a controller releases its voices.
- **R10e.** *(v2, AUDIO-0002)* A source is **arranged** while a note effect (Chord, Arpeggiator, Random Note) is in its
  chain or a connected keyboard has `keysSetPitch`; otherwise R10d applies. Changing over starts clean (voices
  released, held keys forgotten). An arranged source has up to 9 voices. *Notes in:* the keys held on its keyboards,
  else its own note; a sounding mono keyboard counts only its newest key; one with Silent Keys counts every held key
  and never sounds by itself. *Gate:* the notes sound while the source has power (R1) or a sounding key is held; a
  *trigger* is power arriving or a sounding key pressed. Notes that stay keep sounding, ones that leave are released,
  new ones start (envelope as R10b). No glide. Per-note expression follows each note's key and channel.
- **R10f.** *(CHG-0040)* `Chord` has a quality for each of the 12 notes (`q0`…`q11`, C…B), bottom to top: None, Sus2,
  Minor, Major, Sus4, Minor 7th, 7th, Major 7th; defaults C Maj, C♯ Maj7, D m7, E♭ Maj, E m, F Maj7, F♯ Maj7, G 7,
  A♭ Maj7, A m7, B♭ Maj, B m. `key` (0…11) shifts the pattern: a note in with pitch class `n` plays the quality at
  `(n − key) mod 12` above it (None: the note alone). `smooth` (default on): the note in stays and each other chord
  note goes to the octave closest to the previous chord's notes, within an octave of the note in; the first chord
  after changing over (R10e), and every chord with `smooth` off, are in root position. With several notes in, a new
  chord leads from the newest.
- **R10g.** `Arpeggiator` sounds one note at a time, struck afresh each step, in pitch order repeated up through
  `octaves`: `pattern` up, down, up-and-down or random (its own seeded stream). With `perHit` each trigger moves on.
  Otherwise it starts on its first note when the source starts sounding and steps every `division` beats (`sync`) or
  `speed` times a second; keys and hits change the notes, not where it is.
- **R10h.** *(CHG-0040)* `Random Note` has a weight per note (`w0`…`w11`, 0…1; default C major: white 1, black 0),
  shifted by `key` as R10f, and a MIDI range `low`…`high` (24…107, default 60…71, `low` ≤ `high`). Each note in gets
  its own note, drawn from the range weighted by pitch class from the block's own seeded stream, when it starts and at
  each trigger (R5e), keeping its velocity and expression. With all weights 0 or no weighted note in range, the note
  in plays unchanged. Note effects sharing a chain apply in order Random Note, Chord, Arpeggiator.

**Stages**
- **R13.** *(v2, SCOPE-0006)* A `Stage` is an audio source whose sound is an **inner world**: its own blocks,
  connections, particles and beams that nothing outside touches. Its power is that world's power switch (R1: Power,
  Toggle, Pulse, a beam, a particle's pulse, a held pointer); unpowered, the inner world is off. It steps on the outer
  world's ticks and tempo, has no master stage, and its stereo mix × `gain` enters the Stage's chain like any source's
  sound. No Stage inside an inner world has a world (depth 2); at most 8 Stages hold one. Note effects outside do not
  reach in. Samplers inside play the audio the host attaches to the inner world; Microphone and Audio In reach it.
- **R13a.** *(v2, UI-0012)* Notes reach inside a Stage two ways. (1) A note sent to every controller of a type (the
  computer's keys, MIDI in) reaches that type in every inner world too. (2) A note on a controller touching a Stage
  goes to every controller of its inner world (Keyboards, MIDI Inputs, Touchpads, Stage Ins), each playing what it
  touches with its own settings; Stage In has none and plays as the outer controller is set (Mono/Poly, Glide, Silent
  Keys; owner). The key moves by the outer controller's octave; controllers that heard it by (1) are skipped. A note
  ends on the key it went in as, and when its controller stops touching the Stage. Notes play while the Stage is
  unpowered.
- **R13b.** *(owner)* With `keepParticles` (off by default), a Stage that loses power keeps its particles in flight
  (moving, ageing, hitting as R5–R5e) while the inner world is otherwise off (no emission, Power, Toggle or beams).
  Off, or turned off while unpowered, they vanish. The world POWER switch clears particles in every world.

**Time and tempo** (SIMULATION-0003)
- **R11.** All of the above runs on a fixed 240 Hz tick derived from the sample clock; events carry sample offsets.
- **R12.** Same patch + seed + inputs ⇒ bit-identical events and audio on every platform. The patch seed is visual only.
- **R14.** The engine keeps a tempo (default 120 BPM) and a beat position advanced each tick. The website's tempo is the
  patch's `tempo`, set in Settings; the plugins follow the host's tempo, and its position while the transport plays.
  A position is applied at the next tick, so the host's block size never changes the result.
- **R14a.** Synced blocks: an Emitter fires each time the beat crosses a multiple of `division` (1/64 note to 4 bars,
  with 1/16T–1/2T triplets), at once when started mid-slot; `swing` (0–1) makes every second one late by up to a third
  of a division. A Pulse lasts `pulseBeats`. A Laser turns once every |`turnBeats`| beats (negative: anticlockwise),
  pointing at `angle` on beat 0 (R9a). A Stereo Delay's `delayBeats` (at most 1 s) follows tempo changes with a moved
  slider's glide. New Emitters and Pulses start synced, new delays at 1/8; patches without `sync` keep v1 timing.
- **R14b.** With the host transport stopped, synced blocks keep running at the host's tempo. When it starts, the tick
  grid restarts at that sample, particles in flight and pulses end, and emitters start their timing again (synced: on
  the next slot, or at once on one), so each take from one position plays the same.

## Scenarios
- **S1.** A self-powered Emitter aimed at a Tone 10 gu away: the Tone gets a 0.15 s gate every 1.333 s, the first at a
  deterministic sample.
- **S2.** A Laser through Tone A, then Void, then Tone B: A is powered, B is not (R7).
- **S3.** A particle hits a Toggle connected to a Tone: the Tone turns on; the next particle turns it off.

## v1 reference
`app/Blocks/Power/ParticleEmitter.ts`, `Laser.ts`, `Power.ts`, `Logic/Toggle.ts`, `Logic/Pulse.ts`, `Void.ts`;
`app/ParticleLayer.ts`; `app/LaserBeams.ts`; `app/Blocks/Source.ts` (`ParticleCollision`). Intentional deviations:
frame timing → seconds (SIMULATION-0003); v1's beams could power blocks *behind* a Void, depending on block order (R7
fixes it); `setTimeout` pulses → sample-accurate (R11).

## Verification
`engine/tests/` (each test cites its requirements) and the render goldens (`pnpm bd render --check`), identical on
every platform for R12.
