---
title: "Power, Toggle and Pulse"
seoTitle: "Power, Toggle Power and Pulse Power"
description: "Three ways of using Power blocks to trigger and sustain sounds."
group: "The Basics"
related:
  - /blocks/power/
  - /blocks/toggle-power/
  - /blocks/pulse-power/
  - /blocks/particle-emitter/
  - /blocks/prism/
  - /examples/particles/
  - /examples/lasers/
  - /examples/ab-toggles/
---

## How it works

The [Tone](/blocks/tone/) at the top is connected to a [Power](/blocks/power/) block, so it plays continuously. The other two Tones are connected to a [Toggle Power](/blocks/toggle-power/) and a [Pulse Power](/blocks/pulse-power/). A [Particle Emitter](/blocks/particle-emitter/) fires towards a [Prism](/blocks/prism/) every two beats, splitting each particle so that both blocks are hit at the same time. The Toggle Power changes between its on and off states, allowing its Tone to play for two beats and rest for two. The Pulse Power briefly powers its Tone with each hit, giving us a series of short notes.

## Things to try

Open the Pulse Power and change its length to hear how the notes change. Try dragging the top Tone away from its Power block to stop the sustained sound.
