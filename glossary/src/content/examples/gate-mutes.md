---
title: "Muting with a Gate"
seoTitle: "Mute Drum Patterns with a Gate"
description: "Using a Counter to open and close a Gate, muting part of a drum pattern at regular intervals."
group: "Circuits & Arrangements"
related:
  - /blocks/gate/
  - /blocks/counter/
  - /blocks/particle-emitter/
  - /blocks/noise/
  - /blocks/envelope/
  - /examples/song-form/
  - /examples/void-drop/
  - /examples/counter-drum-machine/
---

## How it works

A [Gate](/blocks/gate/) allows particles to pass through while it has power, and absorbs them when it is closed. Here particles headed towards the hi-hat pass through a Gate on their way. A [Counter](/blocks/counter/) controls the Gate, advancing once per bar, with three of its four steps switched on. The hi-hats play for three bars, then disappear in the fourth, while a separate [Particle Emitter](/blocks/particle-emitter/) keeps the kick playing. We are muting the triggers rather than turning down the audio.

## Things to try

Open the Gate and switch on ‘Invert’ to reverse the pattern, playing the hi-hats only in the fourth bar. Try changing the active steps of the Counter to create a different arrangement.
