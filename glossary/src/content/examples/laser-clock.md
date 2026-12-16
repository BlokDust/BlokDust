---
title: "Laser Clock"
seoTitle: "Make a Drum Sequencer with a Laser"
description: "A rotating Laser used as a drum sequencer, with the position of each drum determining when it plays."
group: "Sequences & Rhythms"
related:
  - /blocks/laser/
  - /blocks/tone/
  - /blocks/noise/
  - /blocks/envelope/
  - /blocks/filter/
  - /examples/lasers/
  - /examples/counter-drum-machine/
---

## How it works

A rotating [Laser](/blocks/laser/) works a little like the hand of a clock. Here it makes one revolution per bar, passing through eight drums arranged in a ring. Each time the beam reaches a drum, it plays a short sound. The drums are made using [Tone](/blocks/tone/) or [Noise](/blocks/noise/) blocks with short [Envelopes](/blocks/envelope/). Starting at the top and going clockwise, the pattern is kick, hi-hat, snare, hi-hat, kick, kick, snare and hi-hat. The equal spacing gives us eight evenly timed steps.

## Things to try

Move a drum around the ring to change where it falls in the rhythm. Try changing the Laser’s ‘Turn’ to make the pattern repeat more quickly or slowly.
