---
title: "Song Form with Counters"
seoTitle: "Arrange Song Sections with Counters"
description: "Arranging musical sections into a repeating four-bar form using Counters."
group: "Circuits & Arrangements"
related:
  - /blocks/counter/
  - /blocks/particle-emitter/
  - /blocks/prism/
  - /blocks/chord/
  - /blocks/arpeggiator/
  - /examples/counter-patterns/
  - /examples/ab-toggles/
  - /examples/gate-mutes/
---

## How it works

[Counters](/blocks/counter/) can be used to sequence whole musical sections as well as individual notes. A [Particle Emitter](/blocks/particle-emitter/) sends one particle per bar through a [Prism](/blocks/prism/) to two four-step Counters. The first Counter powers part A in bars one, two and four, while the second powers part B in bar three. This gives us a familiar AABA form, with a contrasting section before a return to the first idea. A separate emitter plays the kick throughout.

## Things to try

Click the steps on and off in the two Counters to rearrange the parts. Try alternating them every bar, or enabling both on the same step to hear the two parts together.
