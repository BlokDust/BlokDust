---
title: "Switching Between Parts with Toggles"
seoTitle: "Alternate Musical Sections with Toggle Power"
description: "Using two Toggle Power blocks to alternate between different musical parts."
group: "Circuits & Arrangements"
related:
  - /blocks/toggle-power/
  - /blocks/prism/
  - /blocks/particle-emitter/
  - /blocks/chord/
  - /blocks/arpeggiator/
  - /examples/power-toggle-pulse/
  - /examples/song-form/
  - /examples/sample-gen/
---

## How it works

Part A and part B each have a [Toggle Power](/blocks/toggle-power/), with one starting on and the other off. Every two bars a [Particle Emitter](/blocks/particle-emitter/) fires towards a [Prism](/blocks/prism/), which splits the particle so that both Toggle Powers are hit at once. As one switches on, the other switches off, and the two parts take turns playing. Their [Tones](/blocks/tone/) are connected to [Chord](/blocks/chord/) and [Arpeggiator](/blocks/arpeggiator/) blocks to create repeating patterns. A separate emitter plays a kick on each beat, keeping the rhythm going underneath both parts.

## Things to try

Set the ‘Division’ of the emitter feeding the Prism to ‘1 BAR’ to switch parts every bar instead. Try changing the sound of one part to make the contrast between them more pronounced.
