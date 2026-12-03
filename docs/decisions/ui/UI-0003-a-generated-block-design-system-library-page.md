---
id: UI-0003
title: A generated block design-system library page
status: accepted
date: 2026-11-05
domain: ui
tags: [ui, design-system, blocks]
supersedes: []
---
# UI-0003: A generated block design-system library page

## Context
New blocks (including new physics blocks) must match v1's visual language: palette roles, isometric faceted polygons on
the grid, outlines that double as hit areas.

## Decision
`library.html` shows every block from its manifest, in any colour theme. Every block, new or ported, appears there.

## Consequences
- New blocks are reviewed on one page before they reach the stage.
- The web build's smoke test captures it in every theme.
