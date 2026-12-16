---
title: "Sample Player"
seoTitle: "Play and Pitch Audio Samples"
description: "Using a single recorded piano note to create a sequence of different pitches."
group: "Synthesis & Sound Design"
related:
  - /blocks/sample/
  - /blocks/laser/
  - /blocks/power/
  - /examples/laser-clock/
  - /examples/granular/
  - /examples/sample-gen/
---

## How it works

A [Sample](/blocks/sample/) block plays back a recording when it receives power, rather than generating its sound from an oscillator. In this patch six Samples contain the same piano note from Freesound. Each is set to play back at a different rate, changing the pitch and the speed of the recording. They are arranged around a [Laser](/blocks/laser/) which completes one turn per bar, playing C, E, G, high C, G and E as it moves clockwise around the stage.

## Things to try

Open one of the Samples and change its playback setting to create a different melody. Try loading a different recording from Freesound, then listen to how changing the playback rate affects both its pitch and duration.
