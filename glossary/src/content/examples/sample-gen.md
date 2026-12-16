---
title: "SampleGen Sounds"
seoTitle: "Generate Sounds with SampleGen"
description: "Exploring procedurally generated sounds and switching between them using Toggle Power."
group: "Synthesis & Sound Design"
related:
  - /blocks/sample-gen/
  - /blocks/toggle-power/
  - /blocks/prism/
  - /blocks/reverb/
  - /blocks/stereo-delay/
  - /examples/ab-toggles/
  - /examples/sample-player/
  - /examples/granular/
---

## How it works

Unlike [Sample](/blocks/sample/), which plays a recording, [SampleGen](/blocks/sample-gen/) generates a sound from a number. The same number produces the same sound, allowing us to return to a sound we like. Here two SampleGen blocks use the numbers 42 and 317. A [Particle Emitter](/blocks/particle-emitter/) fires towards a [Prism](/blocks/prism/) every two bars, switching both connected [Toggle Powers](/blocks/toggle-power/) at once. One SampleGen switches on as the other switches off. The upper sound has [Reverb](/blocks/reverb/) and the lower has [Stereo Delay](/blocks/stereo-delay/), giving the two contrasting characters.

## Things to try

Open a SampleGen block and change its number to explore the sounds it can produce. Keep a number you like and try it in the other SampleGen to hear how the different effects change its character.
