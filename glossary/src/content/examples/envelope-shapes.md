---
title: "Envelope Shapes"
seoTitle: "Shape Sounds with ADSR Envelopes"
description: "Using envelopes to create a plucked sound, a sustained note and a slow swell."
group: "Effects & Modulation"
related:
  - /blocks/envelope/
  - /blocks/tone/
  - /blocks/pulse-power/
  - /blocks/particle-emitter/
  - /examples/noise-drums/
  - /examples/prism-harp/
---

## How it works

An [Envelope](/blocks/envelope/) determines how the volume of a sound changes as a note starts, is held and ends. Here three [Particle Emitters](/blocks/particle-emitter/) trigger three [Pulse Power](/blocks/pulse-power/) blocks in turn, each holding its [Tone](/blocks/tone/) for one beat. The top Tone has a quick attack and decay, creating a plucked sound. The middle one has a full sustain level, so the note keeps its volume while held, a little like an organ. The bottom has a slow attack and long release, allowing the sound to swell and fade away gradually.

## Things to try

Open each Envelope and compare the shapes of its curves. Try increasing the ‘Attack’ of the plucked sound, or shortening the ‘Release’ of the swell. Change the duration of the pulses to hear how the envelopes respond to longer notes.
