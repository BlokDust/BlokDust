---
title: "Particles"
seoTitle: "How Particle Emitters Work"
description: "Using Particle Emitters to trigger notes at different rates, speeds and distances."
group: "The Basics"
related:
  - /blocks/particle-emitter/
  - /blocks/tone/
  - /blocks/power/
  - /blocks/envelope/
  - /examples/particle-circuit/
  - /examples/polyrhythm/
  - /examples/prism-harp/
---

## How it works

A particle travelling across the stage will briefly power a [Tone](/blocks/tone/) when it collides with it. Here a [Power](/blocks/power/) block runs three [Particle Emitters](/blocks/particle-emitter/). The top emitter fires a slow particle every second and a half, while the middle one fires three faster particles a second. The bottom emitter is aimed at the low Tone, but the particles disappear before reaching it. The ‘Fire Rate’ determines how often particles are fired, ‘P. Speed’ how quickly they travel, and ‘Range’ how far they can go.

## Things to try

Open the bottom Particle Emitter and increase its ‘Range’ until the particles reach the Tone. Try changing the ‘Angle’ of an emitter to play a different Tone, or vary ‘P. Speed’ to change the time between firing and hearing a note.
