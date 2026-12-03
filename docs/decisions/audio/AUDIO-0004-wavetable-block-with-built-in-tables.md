---
id: AUDIO-0004
title: Wavetable block with built-in tables
status: accepted
date: 2026-11-17
domain: audio
tags: [audio, source, post-2-0]
supersedes: []
---
# AUDIO-0004: Wavetable block with built-in tables

## Context
The owner wants a wavetable source for unusual sounds (bells, chimes) rather than more basic waveforms.
v1 had no such block, so this is a v1 deviation (SCOPE-0004, SCOPE-0005): there is no v1 sound to match. The engine
already has a deterministic, band-limited wavetable bank for the Tone (AUDIO-0001, `wavetable.hpp`). Audio must not
be stored or uploaded (DATA-0005), and the block must sound the same on the web, in the plugins and on the iPad.

## Decision
We will add **Wavetable** (`source.wavetable`, Sources menu) with four params: **Table** (a carousel of built-in
tables), **Position** (fades between neighbouring frames), **Note** and **Fine** (as the Tone). Keys, MIDI, power and
particles play it with the Tone's voice rules. Modulation stays with other blocks (LFO, Envelope, Dust automation).

Tables are **made from maths in the engine**: each frame is a spectrum, band-limited per octave with the Tone's
deterministic inverse FFT. The inharmonic tables (BELL, CHIME, GLASS, GONG) span several note cycles per table cycle,
so partials can sit at bell and bar ratios; VOICE, SWEEP, SYNC, FOLD and PULSE are harmonic. Band sizes follow their
top harmonic, so memory does not grow with the sample rate; the tables are built once with the engine and shared by
every voice and every Stage world. Position glides, so stepped modulation does not click, and never re-pitches a
voice.

## Consequences
- No files and no audio anywhere: a patch stores the table's index and the position.
- Adding a table changes nothing that exists (append to the carousel); changing a table's maths changes the
  golden hashes of fixtures that use it.
- The options panel draws the frame with the WASM module on the main thread (as the Convolver draws its built-in
  impulse), so the picture is the engine's own table.
- Inharmonic tables repeat over many note cycles: very slow, inaudible as a pitch, heard as the beating real
  bells and bowls have.

## Alternatives considered
- **64 frames at Chromium's table sizes, three bands per octave:** 15–35 MB per table, far more at 192 kHz.
- **Building each table on first use:** no audio-thread allocation is allowed and the worklet has no other thread;
  20 ms at start-up is cheaper than that machinery.
- **Tables from samples or drawn by hand:** later changes (the patch would reference the sample, or store a few
  dozen harmonic numbers); not needed for the built-in sounds.
- **More params on the block (envelope, position modulation):** the owner prefers separate blocks for modulation.
