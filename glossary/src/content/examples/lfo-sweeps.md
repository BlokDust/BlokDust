---
title: "LFO Sweeps"
seoTitle: "Modulate Filters and Volume with an LFO"
description: "Using low-frequency oscillators to create moving filters and rhythmic changes in volume."
group: "Effects & Modulation"
related:
  - /blocks/lfo/
  - /blocks/filter/
  - /blocks/volume/
  - /blocks/tone/
  - /blocks/chord/
  - /examples/fx-motion/
  - /examples/lfo-emitter/
  - /examples/wavetable-morph/
---

## How it works

An [LFO](/blocks/lfo/) (low-frequency oscillator) can repeatedly change an option of another block, without us having to adjust it by hand. Here a sustained [Tone](/blocks/tone/) plays a chord using a [Chord](/blocks/chord/) block. The upper LFO moves its [Filter](/blocks/filter/)’s frequency slowly up and down, taking four bars to complete a cycle. This changes the brightness of the chord over time. The lower LFO controls a [Volume](/blocks/volume/) block much more quickly, cycling twice per beat to give the sound a rhythmic pulse.

## Things to try

Open each LFO and try different waveform shapes or speeds. Listen to the difference between a smooth sweep and a more abrupt change. Try slowing down the volume modulation or speeding up the filter modulation.
