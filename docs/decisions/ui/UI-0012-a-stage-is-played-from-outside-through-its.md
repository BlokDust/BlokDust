---
id: UI-0012
title: A Stage is played from outside through its controllers and Stage In
status: accepted
date: 2026-11-14
domain: ui
tags: [stage, controllers, selection]
supersedes: []
---
# UI-0012: A Stage is played from outside through its controllers and Stage In

## Context
Power alone can't play the inside of a Stage: the owner wants Keyboards, Touchpads and MIDI Inputs outside a Stage to
reach the blocks inside, whether or not it is open, any selection to go into a Stage whole, and an obvious way to make
a Stage from a selection.

## Decision
We will let notes into a Stage (SPEC-SIMULATION-POWER-AND-PARTICLES R13a):
- **Keys and MIDI everywhere.** The computer's keys and MIDI in reach every Keyboard and MIDI Input, inside Stages too,
  whether or not the Stage is open.
- **Through the Stage block.** A controller touching a Stage block sends its notes in, to every controller inside:
  its Keyboards, MIDI Inputs and Touchpads, and **Stage In**, a new Interaction block offered only inside a Stage
  (a keyboard without keys: Mono/Poly, Octave, Glide; poly by default so chords stay chords). Each plays what it
  touches with its own settings; the outer controller adds its octave.
- **Make Stage.** While blocks are selected, a MAKE STAGE button puts them inside a new Stage block where they were,
  as Cmd/Ctrl+G does; the new Stage is then selected. It is one undo step, as is a drop onto a Stage: Cmd/Ctrl+Z
  takes the blocks and labels back out where they were, and the history before it stays (owner). It sits beside the selection's top: on its right, or its left
  when there is no room on the right. Only with every block selected and some out of view (or no place beside the
  selection on screen) does it sit at the stage's top right, under the SIGNED IN AS line; it never covers the corner
  text. It looks like the plugin's Dust menu (right-click a slider): a one-item menu, 13 px Dosis, the row lit in a
  menu colour under the mouse, both on v1's panel layer (OptionsPanel, Header: palette 2 at 90% over the same at 16%
  reaching 5 units lower; no blurred shadow, as BlokDust has no gradients) (owner).
- **Everything goes in, or nothing.** Samplers (with their audio), the Microphone and Audio In go inside like any
  block. A selection that holds a Stage cannot go in (one level, SCOPE-0006): no button, no drop ring.
- **Opening a Stage shows its blocks** (owner). The view saved with the Stage is kept while every block
  shows in the window; otherwise the view centres the blocks in the window, at the largest of v1's zoom levels (no
  larger than the saved one) that fits them all, so a Stage never opens on an empty window.

## Consequences
- The engine keeps, per Stage, the notes each outer controller holds inside, so they end on the key they started on.
- The host keeps inner samplers' audio and attaches it to the inner world; MIDI Inputs inside Stages get MIDI from
  outside. The web and the plugins behave alike.

## Alternatives considered
- **The Stage as a tape** (a note re-pitches and re-times the whole inner world): one note at a time, drums move with
  the melody, and its clock leaves the outer tempo. Kept as a possible later mode.
- **Only a Stage In receives** (inner Keyboards ignore the outside): the owner wanted Keyboards inside to just work.
