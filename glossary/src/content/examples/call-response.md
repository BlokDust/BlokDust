---
title: "Call and Response"
seoTitle: "Trigger Sounds with a Sound Laser"
description: "Using a Sound Laser to trigger one sound in response to another."
group: "Circuits & Arrangements"
related:
  - /blocks/sound-laser/
  - /blocks/particle-emitter/
  - /blocks/tone/
  - /blocks/stereo-delay/
  - /examples/audio-in/
  - /examples/laser-circuit/
---

## How it works

In this patch a [Particle Emitter](/blocks/particle-emitter/) plays a kick once per beat. A [Sound Laser](/blocks/sound-laser/) is connected to the kick and set to listen to its low frequencies. Whenever the level exceeds its ‘Threshold’, the laser beam appears and powers a second [Tone](/blocks/tone/), creating a bell-like sound. A [Stereo Delay](/blocks/stereo-delay/) gives the bell a series of echoes. Instead of using a separate clock to play the bell, we are using the sound of the kick itself to trigger it.

## Things to try

Open the Sound Laser and change its ‘Threshold’ to see how sensitive it is to the kick. Try listening to a different frequency ‘Band’ and see whether the bell is still triggered.
