---
title: "Counter Patterns"
seoTitle: "Program Rhythms with Counters"
description: "Comparing evenly distributed and manually programmed rhythmic patterns using Counters."
group: "Sequences & Rhythms"
related:
  - /blocks/counter/
  - /blocks/particle-emitter/
  - /blocks/prism/
  - /blocks/stereo-delay/
  - /examples/counter-drum-machine/
  - /examples/song-form/
  - /examples/polyrhythm/
---

## How it works

Both [Counters](/blocks/counter/) receive particles from the same [Particle Emitter](/blocks/particle-emitter/), via a [Prism](/blocks/prism/). The emitter fires twice per beat, and each Counter has eight steps, so both patterns repeat once a bar. The Counter on the left uses three hits, spaced as evenly as possible over its eight steps. This is a simple example of a Euclidean rhythm. The Counter on the right has been programmed by hand, with steps 1, 3, 5, 6 and 8 switched on. A [Stereo Delay](/blocks/stereo-delay/) adds echoes to its [Tone](/blocks/tone/).

## Things to try

Try changing the number of ‘Hits’ on the left and compare the different rhythms. On the right, click individual steps on and off to make a rhythm of your own.
