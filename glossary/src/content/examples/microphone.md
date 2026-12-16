---
title: "Microphone Effects"
seoTitle: "Process Live Microphone Audio with Effects"
description: "Using BlokDust as a live effects processor for your voice or other sounds picked up by a microphone."
group: "Playing & Processing Audio"
related:
  - /blocks/microphone/
  - /blocks/pitch-shifter/
  - /blocks/chorus/
  - /blocks/stereo-delay/
  - /blocks/reverb/
  - /examples/fx-space/
  - /examples/fx-motion/
  - /examples/audio-in/
---

## How it works

Use headphones before starting this patch to avoid feedback between your speakers and microphone. Once microphone access has been allowed, a [Power](/blocks/power/) block keeps the [Microphone](/blocks/microphone/) active. Its sound passes through a chain of effects: [Pitch Shifter](/blocks/pitch-shifter/) adds a lower copy of the voice, [Chorus](/blocks/chorus/) adds a slightly modulated doubling effect, [Stereo Delay](/blocks/stereo-delay/) creates echoes and [Reverb](/blocks/reverb/) gives the voice a sense of space. You can hear the effects change in real time as you speak or sing.

## Things to try

Try changing the pitch shift, or disconnecting an effect and listening to the voice without it. Keep the volume low as you experiment, especially when changing delay or reverb settings.
