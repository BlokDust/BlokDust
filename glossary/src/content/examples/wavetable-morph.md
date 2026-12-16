---
title: "Wavetable Morphing"
seoTitle: "Explore Wavetable Synthesis and Morphing"
description: "Using an LFO to move through the different waveforms of a wavetable synthesiser."
group: "Synthesis & Sound Design"
related:
  - /blocks/wavetable/
  - /blocks/lfo/
  - /blocks/chord/
  - /blocks/chorus/
  - /blocks/reverb/
  - /examples/lfo-sweeps/
  - /examples/granular/
  - /examples/prism-harp/
---

## How it works

A wavetable oscillator uses a collection of waveforms, and can move between them while a note is playing. Here a [Wavetable](/blocks/wavetable/) block uses its voice table and is kept playing by [Power](/blocks/power/), with a [Chord](/blocks/chord/) block creating a sustained chord. An [LFO](/blocks/lfo/) modulates the Wavetable’s ‘Position’, travelling through the waveforms and back over a cycle of around ten seconds. The changing waveform gives the chord an evolving timbre, with [Chorus](/blocks/chorus/) and [Reverb](/blocks/reverb/) adding depth to the sound.

## Things to try

Open the Wavetable and try another table. Listen to how the same movement produces a different character. Try changing the speed of the LFO or moving the ‘Position’ manually after disconnecting the LFO.
