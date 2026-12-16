---
title: "Counter Drum Machine"
seoTitle: "Build a Counter Drum Machine"
description: "Making a drum beat with three independently programmable Counters and a shared clock."
group: "Sequences & Rhythms"
related:
  - /blocks/counter/
  - /blocks/particle-emitter/
  - /blocks/prism/
  - /blocks/tone/
  - /blocks/noise/
  - /blocks/envelope/
  - /examples/counter-patterns/
  - /examples/laser-clock/
  - /examples/chance-hats/
---

## How it works

The [Particle Emitter](/blocks/particle-emitter/) at the bottom fires four particles per beat. A [Prism](/blocks/prism/) splits each particle towards three [Counters](/blocks/counter/), so the kick, snare and hi-hat all share the same clock. Each incoming particle advances the Counters by one step, and an active step triggers a drum. The kick has 16 steps and four equally spaced hits, the snare has two hits positioned on beats two and four, and the hi-hat has eight offbeat hits. Each Counter can have its own pattern without changing the clock.

## Things to try

Have a play with ‘Steps’, ‘Hits’ and ‘Rotate’ on the Counters. Try shifting the snare by a step or adding more hi-hat hits. Change the emitter’s ‘Division’ to alter the speed of all three patterns together.
