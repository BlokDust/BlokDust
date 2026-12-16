---
title: "Laser Circuit"
seoTitle: "Chain Lasers into a Musical Sequence"
description: "Using delayed bursts of power to pass a sequence from one Laser to the next."
group: "Circuits & Arrangements"
related:
  - /blocks/laser/
  - /blocks/pulse-power/
  - /blocks/particle-emitter/
  - /blocks/tone/
  - /examples/particle-circuit/
  - /examples/lasers/
---

## How it works

A [Particle Emitter](/blocks/particle-emitter/) fires once per bar towards the first [Pulse Power](/blocks/pulse-power/). This briefly powers a [Laser](/blocks/laser/), whose beam passes through a [Tone](/blocks/tone/) and reaches the next Pulse Power. Each subsequent Pulse Power waits half a beat before firing its own Laser. Three Lasers carry the sequence along the stage, with the last Pulse Power triggering a Tone directly. The delay in each Pulse Power gives us control over the timing of the notes, even though the laser beams themselves are instantaneous.

## Things to try

Open one of the Pulse Powers and change its ‘Delay’ to alter the timing of the sequence. Try a longer delay in one section and a shorter one in another.
