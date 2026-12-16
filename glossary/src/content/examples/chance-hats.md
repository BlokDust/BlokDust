---
title: "Chance Hats"
seoTitle: "Random Hi-Hat Patterns with Chance"
description: "Using probability to introduce variation into a repeating hi-hat pattern."
group: "Sequences & Rhythms"
related:
  - /blocks/chance/
  - /blocks/particle-emitter/
  - /blocks/noise/
  - /blocks/filter/
  - /blocks/envelope/
  - /examples/counter-drum-machine/
  - /examples/random-melody/
---

## How it works

The kick in this patch plays once per beat, while a second [Particle Emitter](/blocks/particle-emitter/) fires towards a [Chance](/blocks/chance/) block four times per beat. Rather than triggering the hi-hat every time it is hit, the Chance block randomly decides whether to pass on power. With the probability set a little above half, we get a constantly varying hi-hat rhythm over a regular kick. The hi-hat itself is made from [Noise](/blocks/noise/), shaped by a [Filter](/blocks/filter/) and a short [Envelope](/blocks/envelope/).

## Things to try

Open the Chance block and try changing its probability from very low to very high. Listen to how the rhythm becomes more sparse or dense, without changing the timing of the emitter.
