---
title: "Noise Drums"
seoTitle: "Make Kick, Snare and Hi-Hat Sounds from Noise"
description: "Making a kick, snare and hi-hat from different types of noise."
group: "Synthesis & Sound Design"
related:
  - /blocks/noise/
  - /blocks/filter/
  - /blocks/envelope/
  - /blocks/particle-emitter/
  - /examples/envelope-shapes/
  - /examples/counter-drum-machine/
  - /examples/chance-hats/
---

## How it works

[Noise](/blocks/noise/) contains a range of frequencies rather than a single musical pitch, making it useful for synthesising percussion sounds. Here three Noise blocks are triggered by [Particle Emitters](/blocks/particle-emitter/) and shaped with short [Envelopes](/blocks/envelope/). The hi-hat uses white noise with a high-pass [Filter](/blocks/filter/), giving it a bright hiss. The snare uses pink noise with a band-pass Filter to emphasise the midrange. The kick uses brown noise with a low-pass Filter for a much darker, lower sound. Together they play a simple drum beat.

## Things to try

Open the Filters and move their cutoff frequencies to change the character of each drum. Try a shorter or longer Envelope on the hi-hat, or swap the type of noise used for the snare.
