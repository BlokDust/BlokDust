---
title: "Polyrhythm"
seoTitle: "Create a 3:4 Polyrhythm"
description: "Playing three equally spaced notes against four to create a 3:4 polyrhythm."
group: "Sequences & Rhythms"
related:
  - /blocks/particle-emitter/
  - /blocks/power/
  - /blocks/tone/
  - /blocks/envelope/
  - /examples/counter-patterns/
  - /examples/laser-clock/
---

## How it works

A polyrhythm combines rhythms which divide the same period of time in different ways. Three [Particle Emitters](/blocks/particle-emitter/) are connected to [Power](/blocks/power/) here. The left emitter fires three times per bar and plays a high [Tone](/blocks/tone/), while the one on the right fires once per beat, four times per bar. Although the notes fall at different points in the bar, the two rhythms come together again at the start of the next. A third emitter plays a kick at the beginning of each bar, making this easier to hear.

## Things to try

Open the left Particle Emitter and set its ‘Division’ to 1/4T to hear six notes against four. Listen to where the two rhythms coincide and how the pattern changes.
