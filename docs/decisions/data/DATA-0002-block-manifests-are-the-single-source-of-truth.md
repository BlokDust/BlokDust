---
id: DATA-0002
title: Block manifests are the single source of truth, with code generation
status: accepted
date: 2026-11-05
domain: data
tags: [blocks, codegen]
supersedes: []
---
# DATA-0002: Block manifests are the single source of truth, with code generation

## Context
Each block's definition is needed in the engine (DSP params), the plugins and TypeScript (UI, panels, patch loading). Hand-syncing them would
drift.

## Decision
Each block is one manifest, `blocks/<category>/<id>.block.json`: id, category, v1 name, connection role, geometry
(polygons with palette roles) and params (unit, range, curve, default, v1 mapping). `pnpm bd codegen` generates the
engine's Rust and C++ catalogues and the web's TypeScript block and palette modules.

## Consequences
- Adding a block means one manifest plus its Rust DSP.
- Generated files are never edited by hand; `pnpm check` fails when they are stale.
