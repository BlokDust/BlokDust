---
title: "LFO on a Particle Emitter"
seoTitle: "Modulate Particle Emitter Rate with an LFO"
description: "Modulating the rate of a Particle Emitter to make a rhythm accelerate and decelerate."
group: "Effects & Modulation"
related:
  - /blocks/lfo/
  - /blocks/particle-emitter/
  - /blocks/noise/
  - /blocks/filter/
  - /blocks/envelope/
  - /examples/lfo-sweeps/
  - /examples/polyrhythm/
  - /examples/chance-hats/
---

## How it works

[LFOs](/blocks/lfo/) can be used to change the behaviour of [Power](/blocks/power/) blocks as well as the sound itself. In this patch one [Particle Emitter](/blocks/particle-emitter/) plays a kick once per beat, while another triggers a hi-hat at around four hits per second. An LFO is connected to the hi-hat’s emitter and modulates its ‘Fire Rate’, causing the particles to be fired more or less frequently over a cycle of around seven seconds. The kick keeps a steady beat, while the hi-hat rhythm moves in and out of time with it.

## Things to try

Open the LFO and change its depth to hear a greater or smaller variation in the hi-hat rhythm. Try a faster modulation rate, or listen to how the beat changes when the modulation is much slower.
