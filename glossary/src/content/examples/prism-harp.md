---
title: "Prism Harp"
seoTitle: "Create a Strummed Chord with a Prism"
description: "Splitting a particle into four to create the sound of a strummed chord."
group: "Circuits & Arrangements"
related:
  - /blocks/prism/
  - /blocks/particle-emitter/
  - /blocks/wavetable/
  - /blocks/envelope/
  - /examples/particles/
  - /examples/particle-circuit/
  - /examples/touchpad-chords/
---

## How it works

Every two beats, a [Particle Emitter](/blocks/particle-emitter/) fires a slow particle towards a [Prism](/blocks/prism/), which splits it into four particles travelling in different directions. Four [Wavetable](/blocks/wavetable/) blocks, each tuned to a note of a chord, sit at different distances from the Prism. The particles reach them one after another, creating the effect of strings being plucked in succession rather than simultaneously. Two [Envelope](/blocks/envelope/) blocks give the sounds time to fade away.

## Things to try

Try moving one of the Wavetable blocks towards or away from the Prism, keeping it in the path of its particle. Listen to how the timing of the strum changes. Try bringing the blocks to similar distances to hear the difference.
