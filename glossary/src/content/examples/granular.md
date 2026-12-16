---
title: "Granular Textures"
seoTitle: "Create Textures with Granular Synthesis"
description: "Turning a recording into an evolving soundscape using granular synthesis and modulation."
group: "Synthesis & Sound Design"
related:
  - /blocks/granular/
  - /blocks/lfo/
  - /blocks/power/
  - /examples/sample-player/
  - /examples/lfo-sweeps/
  - /examples/wavetable-morph/
---

## How it works

[Granular](/blocks/granular/) synthesis breaks a recording into small pieces of sound called grains, which can be played together and overlapped to create new textures. A Granular block here is kept running by a [Power](/blocks/power/) block, using its built-in recording. Two [LFOs](/blocks/lfo/) continually change aspects of the grains. One varies their length, while the other varies how far they are spread around a position in the recording. This produces an evolving sound from a single audio source.

## Things to try

Open the Granular block and try changing its ‘Grain Size’ and ‘Density’. Then load a different recording from Freesound. Listen to how the same settings can produce very different textures when given a different source sound.
