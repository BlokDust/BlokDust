---
id: CHG-0040
title: Note bars for Random Note and Chord
status: in-progress
date: 2026-11-18
carried: v2.1.4
specs: []
adrs: []
---
# CHG-0040: Note bars for Random Note and Chord

## Why
The note bars shipped (SPEC-SIMULATION-POWER-AND-PARTICLES R10f, R10h; UI-0016). Patches stored before them still
hold Random Note's key + scale + octaves and Chord's single chord, which the app no longer reads.

## What changes
- Run `pnpm bd patches migrate` on production D1 (staging is done), after its dry run and D1 export.

## Acceptance
- `pnpm bd patches migrate --env production --dry-run` reports nothing left to change.
