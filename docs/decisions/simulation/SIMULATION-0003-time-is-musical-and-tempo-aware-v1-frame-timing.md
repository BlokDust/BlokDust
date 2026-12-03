---
id: SIMULATION-0003
title: Time is musical and tempo-aware; v1 frame timing is not reproduced exactly
status: accepted
date: 2026-11-05
domain: simulation
tags: [simulation, tempo, parity]
supersedes: []
---
# SIMULATION-0003: Time is musical and tempo-aware; v1 frame timing is not reproduced exactly

## Context
v1 counts rendered frames, so its tempo varied with frame rate and load. The owner wants v1's feel, not its exact
timing, and patches that play in time with a DAW.

## Decision
v1 per-frame quantities become per-second ones at a 60 fps reference: an emitter `rate` of 80 frames is 1.333 s, a
particle `speed` of 3 units/frame is 180 units/s, a laser `rotate` is in deg/s. Emitter, Pulse, Laser and Stereo Delay
timing can also be set in beats, following the host's tempo in the plugins and the patch's on the website
(SPEC-SIMULATION-POWER-AND-PARTICLES R14–R14b).

## Consequences
- The v1 importer converts frame-based params at the 60 fps reference, close enough that v1 patches feel the same.
- With the host transport stopped, synced blocks keep running: BlokDust plays by itself, and silence when the DAW stops
  would surprise. Pressing play restarts the world on the beat, so every take from one position plays the same.
- The website sets one tempo in Settings rather than one per synced block.
- New Emitters and Pulses start synced; saved patches without `sync` keep v1 timing.
