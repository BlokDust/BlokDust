---
title: "Particle Snake"
seoTitle: "Chain Particle Emitters and Pulse Power"
description: "Creating a chain of events in which one particle triggers a succession of notes."
group: "Circuits & Arrangements"
related:
  - /blocks/particle-emitter/
  - /blocks/pulse-power/
  - /blocks/tone/
  - /blocks/power/
  - /examples/particles/
  - /examples/laser-circuit/
  - /examples/prism-harp/
---

## How it works

Every four bars, a [Particle Emitter](/blocks/particle-emitter/) on the left fires towards the first of 24 [Pulse Power](/blocks/pulse-power/) blocks. Each Pulse Power briefly powers both a [Tone](/blocks/tone/) and a neighbouring Particle Emitter. The Tone plays a note, and the emitter fires a new particle towards the next Pulse Power. This repeats along the chain as it snakes around the stage, playing 24 notes in succession. Unlike a sequence driven by a separate clock for each note, each event here relies on the one before it.

## Things to try

Drag one of the Pulse Powers out of the particles’ path and see where the sequence stops. Have a play with its length, or move a section further along the stage to change the travel time between notes.
