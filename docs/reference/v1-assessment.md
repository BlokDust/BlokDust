# v1 facts

Source: github.com/BlokDust/BlokDust @ `c427998` (fetch with `pnpm bd v1 fetch` → `.cache/v1`). The prebuilt `dist/` is byte-identical in rendering to femurdesign.com/blokdust (verified by screenshot hash).

## Shape
- ~25k lines of TypeScript (2015-era: RequireJS, Grunt + Gulp, Bower, TS namespaces), plus a vendored **Tone.js r6 (0.6)** and the team's own Canvas2D framework (Fayde/etch/minerva).
- Global `App` singleton used everywhere (`declare var App`).
- **32 blocks**: 7 sources, 17 effects, 6 power, 2 interaction (`app/BlockCreator.ts`).
- Fonts: Dosis, Merriweather Sans (both OFL). 13 colour themes (`Core/Visual/ThemeManager.ts`) built from palette GIFs (`config.json` lists 18 images; 5 are unused). Extracted to `blocks/v1-palettes.json`.
- Dead dependencies: SoundCloud API (Sample, Granular), the old save backend, statcounter/GA.

## Useful facts for porting
- `app/Blocks/BlockSprites.ts` (1,060 lines) holds all block drawing: the source for manifest geometry (`bd v1 extract`).
- `app/Core/Visual/ThemeManager.ts` holds palette roles.
- Each block's `Outline` points (grid-relative) are its hit area.
- `App.CompositionLoadComplete(json)` accepts a v1 composition at runtime, which is how `bd v1 capture` injects fixtures.
- `Laser` + `Void` behaviour depended on iteration order (blocks behind a Void could still be powered), which v2 does not copy (SPEC-SIMULATION-POWER-AND-PARTICLES R7).
