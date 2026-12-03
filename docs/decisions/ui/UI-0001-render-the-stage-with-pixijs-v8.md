---
id: UI-0001
title: Render the stage with PixiJS v8
status: accepted
date: 2026-11-05
domain: ui
tags: [ui, rendering, pixi]
supersedes: []
---
# UI-0001: Render the stage with PixiJS v8

## Context
v1 redraws everything on a Canvas2D every frame through a custom framework (Fayde/etch). This is slow with many blocks
and particles.

## Decision
Use **PixiJS v8** (WebGL2, WebGPU when available) for the stage. The static stage is one Canvas2D layer Pixi composites
(UI-0005); particles and beams are native Pixi on top.

## Consequences
- Fonts are Dosis and Merriweather Sans (OFL), loaded locally.
