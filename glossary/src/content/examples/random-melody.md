---
title: "Random Melody"
seoTitle: "Create Random Melodies with Random Note"
description: "Creating a changing melody by choosing notes at random from a musical scale."
group: "Sequences & Rhythms"
related:
  - /blocks/random-note/
  - /blocks/pulse-power/
  - /blocks/tone/
  - /blocks/stereo-delay/
  - /blocks/reverb/
  - /examples/chance-hats/
  - /examples/arp-chord/
---

## How it works

A [Particle Emitter](/blocks/particle-emitter/) fires twice per beat towards a [Pulse Power](/blocks/pulse-power/), giving a [Tone](/blocks/tone/) a series of short triggers. Its [Random Note](/blocks/random-note/) block chooses a new pitch each time the Tone plays. Here the available notes are C, D, E, G and A, making up the C major pentatonic scale. Each note has its own weighting, so some notes can be chosen more frequently than others. An [Envelope](/blocks/envelope/) shapes the notes and [Stereo Delay](/blocks/stereo-delay/) and [Reverb](/blocks/reverb/) allow them to linger after they have been played.

## Things to try

Open Random Note and try adding or removing notes to create a different scale. Change the weight of one note to make it more prominent, or increase the pitch range to spread the melody across more octaves.
