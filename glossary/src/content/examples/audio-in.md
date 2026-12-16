---
title: "Audio In (Plugin Only)"
seoTitle: "Process DAW Audio and Trigger Sounds with Audio In"
description: "Using the audio from a track to trigger new sounds and apply effects in the BlokDust plugin."
group: "Playing & Processing Audio"
related:
  - /blocks/audio-in/
  - /blocks/sound-laser/
  - /blocks/autowah/
  - /blocks/stereo-delay/
  - /blocks/tone/
  - /blocks/envelope/
  - /examples/call-response/
  - /examples/microphone/
---

## How it works

When BlokDust is loaded as an audio effect in a host application, [Audio In](/blocks/audio-in/) receives the sound from the track and does not require a separate [Power](/blocks/power/) block. In this patch the incoming sound is routed through [AutoWah](/blocks/autowah/) and [Stereo Delay](/blocks/stereo-delay/). A [Sound Laser](/blocks/sound-laser/) listens to the low frequencies of Audio In. When the level passes its ‘Threshold’, the laser beam powers a [Tone](/blocks/tone/) shaped by an [Envelope](/blocks/envelope/), producing a bell-like sound in response to the track. This example is designed to be tried in the plugin with audio passing through it.

## Things to try

Play a track with some low-frequency sounds, such as a drum beat. Open the Sound Laser and adjust its ‘Threshold’ to control when the bell is triggered. Try listening to another frequency band.
