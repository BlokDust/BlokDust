---
title: "Dropping Parts with a Void"
seoTitle: "Mute and Arrange Sounds with Void"
description: "Using Void blocks to bring sounds in and out of a playing scene."
group: "Circuits & Arrangements"
related:
  - /blocks/void/
  - /blocks/particle-emitter/
  - /blocks/tone/
  - /blocks/noise/
  - /examples/gate-mutes/
  - /examples/particles/
---

## How it works

A [Void](/blocks/void/) absorbs particles and stops laser beams, so it can be used to interrupt a self-playing scene. Three [Particle Emitters](/blocks/particle-emitter/) here are aimed at a hi-hat, bass and kick. The Void at the top sits in the path of the hi-hat’s particles, preventing them from reaching the [Noise](/blocks/noise/) block. The lower Void is out of the way, so the bass continues to play. By moving the Voids, we can change the arrangement without altering the sounds or their timing.

## Things to try

Drag the top Void out of the path to bring in the hi-hats. Then move the lower Void into the path of the bass particles to drop out the bass. Try bringing it back on the start of a bar.
