# Architecture overview

> Decisions are recorded in [docs/decisions](../decisions/README.md); this page shows how they fit together.

## The system in one picture

```
                    blocks/*.block.json  (each block's params and geometry, DATA-0002)
                             │  pnpm bd codegen
                 ┌───────────┴──────────────┐
                 ▼                          ▼
   engine/ (C++20, no JUCE)            web/ (TypeScript: PixiJS stage, v1's ported UI)
   patch, proximity, simulation,         │  one app, adapting to where it runs (ARCHITECTURE-0003)
   DSP, commands and snapshots           │
        │ native        │ Emscripten     │
        ▼               ▼                ▼
   plugin/ (JUCE 8)   AudioWorklet ◀─MessagePort─▶ website and embeds
   VST3·AU·AUv3·SA      (ARCHITECTURE-0004)
   + WebView editor ──────────────────────▶ the same app, with the host bridge

   tools/render (native and WASM, headless) → golden audio
   server/ (Cloudflare Worker + D1)        → patches, accounts, gallery, pages, oEmbed, Freesound proxy
```

## Responsibilities

| Layer | Owns | Never does |
|---|---|---|
| **engine** | Patch state, proximity graph, simulation, DSP, voices, command application, snapshots | Drawing, DOM, networking, file dialogs |
| **web stage** | Drawing blocks, particles, beams and lines from snapshots; hit-testing pointer input; the camera | Deciding connections, timing or audio |
| **web chrome** | Menus, options panels, Patches, Settings (v1 look) | Behaviour rules |
| **plugin** | Host I/O, MIDI, tempo and transport, state save and restore (patch JSON), the WebView bridge | Any BlokDust behaviour |
| **server** | Patch storage, accounts, gallery, oEmbed and Open Graph pages, Freesound proxy | Storing audio (DATA-0005) |

## Data flow

1. **Input**: pointer → stage hit-test → a command → the engine's transport.
2. **Engine** applies commands at the start of an audio block, re-evaluates the moved block's connections and fades
   only the chains that change (SPEC-CONNECTIONS-PROXIMITY R5).
3. **Simulation** advances in fixed ticks inside `process()`; hits become gate events with sample offsets.
4. **Snapshots** carry changed block states, particles, beams, power and meters at a capped rate; the UI draws them.

## Determinism contract
Seeded PRNG per patch, fixed tick, no wall-clock reads and no fast-math in the engine (SIMULATION-0001). The same
patch renders bit-identically natively, in WASM and in the plugins; the golden renders check it. This is what makes
golden tests, embeds and offline renders trustworthy.
