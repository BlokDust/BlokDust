---
id: SPEC-SIMULATION-POWER-AND-PARTICLES
title: Power, particles, lasers and logic
status: active
domain: simulation
adrs: [SIMULATION-0001, SIMULATION-0003, SIMULATION-0010]
updated: 2026-12-18
---
# Power, particles, lasers and logic

## Purpose
BlokDust's "physics": what powers a source, how particles and beams travel and hit, and how logic blocks react, in
deterministic engine time (SIMULATION-0001). "(v2)" marks behaviour v1 did not have; everything else is v1's, with
its per-frame values converted as SIMULATION-0003 says.

## Requirements
**Power**
- **R1.** A source is *powered* while its power count is above zero (v1 `AddPower`/`RemovePower`). Powered, it sounds
  (gate on); unpowered, it releases.
- **R1a.** *(owner: v1 muted it unless powered)* The website's `Microphone` passes its input only while one of its
  voices sounds (power, a held key, a hit's pulse), fading in and out without clicks. In the plugins it is the host's
  Audio Input and always on (PLUGIN-0002), as is `AudioIn`.
- **R1b.** *(owner)* Trashing an emitter leaves its particles flying (v1); CLEAR and opening a patch remove every
  particle in flight, in Stages too.
- **R2.** `Power` powers its connected sources. `Toggle` powers them while `on`. `Pulse` powers them for its length
  (v1 `Config.PulseLength` by default) each time it is triggered.
- **R2a.** *(v2, SIMULATION-0009)* `Power` with `cutByHits`: a particle that hits it is consumed and cuts its power for
  a particle hit's length (a new hit restarts the cut); a beam cuts it while it touches. Its sources let go at once
  and are struck again when power returns. Off, particles and beams pass through as in v1.
- **R2b.** *(v2, SIMULATION-0010)* A `Pulse` with a delay (free or synced, at the tempo when hit) fires that long after
  each hit, at the start of a tick, powering what is connected then for its length then. Each hit keeps its own wait;
  the waits per Pulse are bounded and hits beyond them are dropped. The world POWER switch off and a transport start
  forget waiting hits. No delay is R2.
- **R2c.** *(v2, SIMULATION-0005)* `Counter` is a switch with steps. Each hit (R5, R8) takes the next step of its
  pattern: Euclidean, E(`hits`, `steps`) turned by `rotate`, or its steps set by hand (moving Steps, Hits or Rotate
  goes back to Euclidean). On an active step it powers its connected blocks as an on Toggle does; a hit on an empty
  step turns it off. It goes back to its first step, off, when its world powers on (the world POWER switch, a
  transport start, its Stage gaining power) and on the panel's Reset.
- **R2d.** *(v2, SIMULATION-0005)* `Chance` is a switch set at random: each hit (R5, R8) rolls once, on with
  probability `chance` (event `Pass`, it powers as an on Toggle does), else off (event `Block`), until the next hit. It
  starts off when its world powers on. Rolls come from the block's own stream, seeded by block id (R12).
- **R3.** Emitters and Lasers run when powered or when `selfPowered` is true.

**Particles**
- **R4.** A running Emitter emits a particle every interval, at its angle, speed and range; a particle lives until it
  has travelled its range. As v1, a new emitter's counter starts at zero, so a self-powered one first fires after one
  interval, and an unpowered one is primed, so it fires at once when powered.
- **R4a.** *(v2)* `offset` makes an emitter late by that fraction: synced, of its division; unsynced, of the interval
  before its first particle after power, the rest an interval apart.
- **R5.** Each tick a particle hits the topmost block (highest z) whose hit outline contains it, Emitters excepted
  (R5b), and is consumed. `Void` (and a closed `Gate`, R5c) absorbs it; `Toggle`/`Pulse`/`Counter`/`Chance` perform
  their logic; a source gets a **pulse** of power, v1's `PulseLength` long.
- **R5b.** *(v2, owner, SIMULATION-0004)* A particle that enters another Emitter (inside its hit outline now, outside
  the tick before) is consumed (event `Hit`) and that emitter fires one particle at once, powered or not. An emitter
  never catches particles born inside it: its own, or an overlapping emitter's.
- **R5c.** *(v2, SIMULATION-0011)* A `Gate` is open while a power block connected to it (Power, Toggle, Pulse, Counter,
  Chance) powers it, else closed; `invert` swaps the two. Closed, it absorbs particles as `Void` (event `Absorb`);
  open, they pass. Particles and beams never switch it. Its state is read every tick.
- **R5d.** *(v2, SIMULATION-0006)* A particle that enters a `Prism` is consumed (event `Split`); after the particle
  pass, its `streams` leave the Prism's centre fanned evenly across `spread` around `angle`, at the particle's speed
  with the life it had left. The Prism never catches them. `rotate` turns `angle` as a Laser's (R9) while the world is
  on. With the particle pool full, the rest are dropped.
- **R5e.** *(v2, SIMULATION-0008, SIMULATION-0012)* A hit (or a Pulse or Counter firing) on a source that only earlier
  hits' pulses hold strikes it again on that tick (envelope from the start; an arranged source re-triggers its notes,
  so Random Note picks again). Power ends when the last pulse ends.
- **R6.** Particle sizes vary as v1's, from the patch PRNG (visual only).

**Lasers**
- **R7.** A running Laser casts a beam from its position at its angle for its range. The beam MUST stop at the nearest
  `Void` it crosses; every source and logic block whose outline it crosses before that is *hit*.
- **R7a.** *(v2)* The nearest `Void`, closed `Gate` (R7c) or `Prism` stops a beam. At a Prism it carries on from the
  centre as its streams (R5d's angles), each with the length left, never through the same Prism twice (it goes
  straight through instead). Prisms per path and beams per laser are bounded, so facing Prisms end. A laser is never
  hit by its own beams.
- **R7b.** *(v2, SIMULATION-0007)* A `Sound Laser` casts a beam as a Laser (R7, R7a; it does not turn), on while the
  level of its connected sources, in its band, is above `threshold` (`invert`: below) and for at least `hold` after.
  It hears each chain after its effects, as a falling peak read at each tick's sample. Nothing powers it; particles
  pass through it. The number listening at once is bounded; more stay dark.
- **R7c.** *(v2, SIMULATION-0011)* A closed `Gate` stops a beam as `Void`; an open one lets it through, from the tick it
  opens.
- **R8.** A newly hit source gains power while hit (not a pulse) and loses it when the beam leaves; a newly hit logic
  block performs its logic once.
- **R9.** With `rotate` non-zero and running, the angle turns at v1's rate.
- **R9a.** *(v2)* With `restart`, a Laser starts from its `angle` each time it starts turning: free, when it gains
  power (Toggle, Pulse, Counter step, Power, a beam or a press); synced, when it starts running, counting its turn from
  then instead of the first beat. A transport start counts as a start. Off (v1), it carries on from where it stopped.
- **R10.** Lasers hit and power other Emitters and Lasers (they are sources in v1).
- **R10a.** *(v2, SIMULATION-0012)* A pulse (a particle hit, a Pulse firing, a Counter's active step) reaching an
  Emitter or Laser that only hits hold (no Power, Toggle, press, key or `selfPoweredMode`) fires it on its next tick:
  an Emitter fires one particle and starts its timing over; a Laser's beam hits everything it is on again (R8's
  actions; R5e for sources; an Emitter or Laser only hits hold fires again). Power is unchanged.

**Sources and notes**
- **R10b.** A source's envelope at gate-on is v1's default when Power or Toggle holds the gate, otherwise the last
  Envelope block in its chain (v1, where pre-effects apply after Power triggers; docs/reference/v1-audio.md).
- **R10c.** Holding the pointer on a source (audio source, Emitter, Laser: v1 `Source`) powers it until release
  (v1 `MouseDown/MouseUp`), including a block just dragged out of a menu. Pressing effects, Power, Toggle or Pulse
  does nothing. A press uses the chain's Envelope (R10b).
- **R10d.** Sources have voices as v1 `Source`: one voice is shared by power and mono controllers; a connected
  controller with Poly gives a voice per key (none free: the oldest is stolen without retrigger). A mono key pressed
  while the mono voice sounds changes pitch without retriggering, gliding over `glide` (only with one voice active); a
  Granular's next grains take the new note at once and sounding grains keep theirs (v1 `Granular.SetPitch`).
  Releasing the sounding key releases the voice (an older held key does not take over); if the source is powered,
  power takes the voice back at the default note. Disconnecting a controller releases its voices.
  *(v2)* Poly's voice count is a host setting, v1's by default, up to one per MPE member channel; never in a patch or
  the UI, and a Stage's inner world uses its outer world's.
- **R10e.** *(v2, AUDIO-0002)* A source is **arranged** while a note effect (Chord, Arpeggiator, Random Note) is in its
  chain or a connected keyboard has `keysSetPitch`; otherwise R10d applies. Changing over starts clean (voices
  released, held keys forgotten). *Notes in:* the keys held on its keyboards, else its own note; a sounding mono
  keyboard counts only its newest key; one with Silent Keys counts every held key and never sounds by itself. *Gate:*
  the notes sound while the source has power (R1) or a sounding key is held; a *trigger* is power arriving or a
  sounding key pressed. Notes that stay keep sounding, ones that leave are released, new ones start (envelope as R10b).
  No glide. Per-note expression follows each note's key and channel.
- **R10f.** *(CHG-0040)* `Chord` stores a quality (or none) for each of the twelve notes. `key` shifts the pattern: a
  note in plays the quality stored for its pitch class, counted from `key`, above it (none: the note alone). With
  `smooth`, the note in stays and each other chord note goes to the octave closest to the previous chord's notes,
  within an octave of the note in; the first chord after changing over (R10e), and every chord without `smooth`, are in
  root position. With several notes in, a new chord leads from the newest.
- **R10g.** `Arpeggiator` sounds one note at a time, struck afresh each step, in pitch order repeated up through
  `octaves`: `pattern` up, down, up-and-down or random (its own seeded stream). With `perHit` each trigger moves on.
  Otherwise it starts on its first note when the source starts sounding and steps every `division` (`sync`) or at
  `speed`; keys and hits change the notes, not where it is.
- **R10h.** *(CHG-0040)* `Random Note` has a weight per pitch class, shifted by `key` as R10f, and a note range. Each
  note in gets its own note, drawn from the range weighted by pitch class from the block's own seeded stream, when it
  starts and at each trigger (R5e), keeping its velocity and expression. With no weighted note in range, the note in
  plays unchanged. Note effects sharing a chain apply in order Random Note, Chord, Arpeggiator.

**Stages**
- **R13.** *(v2, SCOPE-0006)* A `Stage` is an audio source whose sound is an **inner world**: its own blocks,
  connections, particles and beams that nothing outside touches. Its power is that world's power switch (R1: Power,
  Toggle, Pulse, a beam, a particle's pulse, a held pointer); unpowered, the inner world is off. It steps on the outer
  world's ticks and tempo, has no master stage, and its stereo mix, times `gain`, enters the Stage's chain like any
  source's sound. A Stage inside an inner world has no world (one level), and the Stages holding a world are bounded.
  Note effects outside do not reach in. Samplers inside play the audio the host attaches to the inner world;
  Microphone and Audio In reach it.
- **R13a.** *(v2, UI-0012)* Notes reach inside a Stage two ways. (1) A note sent to every controller of a type (the
  computer's keys, MIDI in) reaches that type in every inner world too. (2) A note on a controller touching a Stage
  goes to every controller of its inner world (Keyboards, MIDI Inputs, Touchpads, Stage Ins), each playing what it
  touches with its own settings; Stage In has none and plays as the outer controller is set (Mono/Poly, Glide, Silent
  Keys; owner). The key moves by the outer controller's octave; controllers that heard it by (1) are skipped. A note
  ends on the key it went in as, and when its controller stops touching the Stage. Notes play while the Stage is
  unpowered.
- **R13b.** *(owner)* With `keepParticles`, a Stage that loses power keeps its particles in flight (moving, ageing,
  hitting as R5–R5e) while the inner world is otherwise off (no emission, Power, Toggle or beams). Off, or turned off
  while unpowered, they vanish. The world POWER switch clears particles in every world.

**Time and tempo** (SIMULATION-0003)
- **R11.** All of the above runs on a fixed tick derived from the sample clock; events carry sample offsets.
- **R12.** Same patch + seed + inputs ⇒ bit-identical events and audio on every platform. The patch seed is visual only.
- **R14.** The engine keeps a tempo and a beat position advanced each tick. The website's tempo is the patch's `tempo`,
  set in Settings; the plugins follow the host's tempo, and its position while the transport plays. A position is
  applied at the next tick, so the host's block size never changes the result.
- **R14a.** Synced blocks: an Emitter fires each time the beat crosses a multiple of its division (triplets included),
  at once when started mid-slot, and `swing` delays every second one. A Pulse's length is in beats. A Laser turns once
  every |`turnBeats`| beats (negative: anticlockwise), pointing at `angle` on the first beat (R9a). A Stereo Delay's
  time follows tempo changes with a moved slider's glide. New Emitters, Pulses and delays start synced; patches without
  `sync` keep v1 timing.
- **R14b.** With the host transport stopped, synced blocks keep running at the host's tempo. When it starts, the tick
  grid restarts at that sample, particles in flight and pulses end, and emitters start their timing again (synced: on
  the next slot, or at once on one), so each take from one position plays the same.

## Scenarios
- **S1.** A self-powered Emitter aimed at a Tone: the Tone gets a pulse each interval, the first at a deterministic
  sample.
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
