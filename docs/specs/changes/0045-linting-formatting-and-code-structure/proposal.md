---
id: CHG-0045
title: Empty the lint and size baselines
status: in-progress
date: 2026-11-23
carried: v2.1.4
specs: []
adrs: [PROCESS-0006]
---
# CHG-0045: Empty the lint and size baselines

## Why
The checks gate new code (PROCESS-0006); the old code's findings sit in baselines that may only shrink. This change
empties them, area by area, without changing behaviour.

## What changes
- Type `tools/` JSON (`no-unsafe-*`, `any`) and the block designer: empty `eslint-suppressions.json`.
- Shorten the remaining long comments (mostly `tools/`): empty `tools/comments/baseline.json`.
- Descriptive C++ names where they help (`readability-identifier-*`): shrink `tools/lint/clang-tidy-baseline.json`.
- Split the C++ files and the block designer page over the size limit: empty `tools/size/baseline.json`.

## Acceptance
- `pnpm lint` and `pnpm bd size check` pass with smaller baselines; `pnpm bd render --check --configs release,dev`
  hashes are unchanged; `pnpm bd ci` passes.
