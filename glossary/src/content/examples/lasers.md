---
title: "Lasers"
seoTitle: "How Lasers Work"
description: "Using stationary and rotating laser beams to play sustained chords and sequences of notes."
group: "The Basics"
related:
  - /blocks/laser/
  - /blocks/tone/
  - /blocks/power/
  - /blocks/reverb/
  - /examples/laser-clock/
  - /examples/laser-circuit/
---

## How it works

While a laser beam passes through a Source block, it keeps that block powered. Both [Lasers](/blocks/laser/) in this patch are connected to [Power](/blocks/power/). At the top, a stationary beam passes through three [Tones](/blocks/tone/), so their notes sound together, with a [Reverb](/blocks/reverb/) adding a sense of space. Below, a rotating Laser completes one turn per bar. The four Tones arranged around it are played in turn, one on each beat.

## Things to try

Drag one of the top Tones out of the beam to hear the chord change. Open the rotating Laser and change its ‘Turn’ to hear how the speed of the sequence changes.
