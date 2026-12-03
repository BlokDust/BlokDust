---
id: DATA-0001
title: Patch format v2: versioned flat JSON in real units; connections derived
status: accepted
date: 2026-11-05
domain: data
tags: [patch, schema]
supersedes: []
---
# DATA-0001: Patch format v2: versioned flat JSON in real units; connections derived

## Context
v1 saves (`Serializer.ts`) nest blocks recursively with id back-references, use `constructor.name` as the type (fragile
under minification), and store parameters as UI slider values (e.g. `rate = 510 - slider`).

## Decision
Patches are flat, versioned JSON (SPEC-PATCH-FORMAT-V2): a list of blocks, each with a stable namespaced type
(`fx.reverb`), a position and params in real units. Connections are **never stored**; they follow from positions
(SIMULATION-0002). Typical size is a few KB, under a hard cap.

## Consequences
- Small patches fit in a URL, so sharing works without the backend.
- Moving a block can never leave a stale connection in a file.
- A new version needs an explicit migration from the one before.
