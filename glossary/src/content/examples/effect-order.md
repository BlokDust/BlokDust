---
title: "Effect Order"
seoTitle: "How Effect Order Changes Sound"
description: "How the order in which effects are applied can change the character of a sound."
group: "The Basics"
related:
  - /blocks/filter/
  - /blocks/distortion/
  - /blocks/counter/
  - /blocks/chord/
  - /blocks/arpeggiator/
  - /examples/fx-filters/
  - /examples/fx-dirt/
---

## How it works

Effects connected to a Source form a chain, and the sound passes through them in the order they were connected. Here we have two [Tones](/blocks/tone/) playing the same arpeggiated melody, each with a [Filter](/blocks/filter/) and a [Distortion](/blocks/distortion/). Two [Particle Emitters](/blocks/particle-emitter/) and [Counters](/blocks/counter/) alternate between the Tones every two bars, so we can hear them side by side. On the left, the Filter shapes the sound before it reaches the Distortion. On the right, the Filter comes last, removing some of the brighter frequencies introduced by the Distortion.

## Things to try

Try dragging the Filter away from its Tone and back again. It will reconnect at the end of the effects chain. Compare the sounds again, or try the same experiment with other pairs of Effects.
