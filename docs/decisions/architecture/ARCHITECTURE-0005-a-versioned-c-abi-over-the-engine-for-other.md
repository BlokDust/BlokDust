---
id: ARCHITECTURE-0005
title: A versioned C ABI over the engine for other products
status: accepted
date: 2026-12-19
domain: architecture
tags: [engine, sdk, plugin]
supersedes: []
---
# ARCHITECTURE-0005: A versioned C ABI over the engine for other products

## Context
Other products, first FUNPUTS's instrument plugins, want BlokDust as their sound engine. Linking the engine as it stands makes its internals the API: `engine.hpp` brings in `Block` and every DSP class, `patch_loader.hpp` brings in nlohmann_json, and nothing is versioned. Each consumer also rewrites the same host loop: MPE parsing, splitting the render at each MIDI event, and building and swapping engines on a patch load (the BlokDust plugin swaps under `suspendProcessing`, which stalls the audio thread and cuts held notes). `wasm/bindings.cpp` already shows a flat C API working for the web.

## Decision
We will put a C ABI, `blokdust.h`, in front of the engine, with opaque handles, `bd_version()` and a header-only C++ wrapper (`blokdust.hpp`). It starts at the instrument level: create, load a patch, process MIDI to stereo, all notes off, destroy (SPEC-ARCHITECTURE-ENGINE-SDK).

- `bd_version()` is the BlokDust release, and it is part of the determinism contract (SIMULATION-0001): a consumer can pin it and hash its factory sounds.
- A load builds and primes the next engine off the audio thread and hands it over through a single atomic slot. The audio thread crossfades briefly, replays what the player is holding into it, and hands the old engine back through a second slot. The next load or destroy frees it, never the audio thread.
- The CMake target `BlokDust::sdk` is a static library whose only public include directory holds the two SDK headers. The engine, the patch loader and JSON are linked privately. It is static only: hosts load each plugin `RTLD_LOCAL`, and two plugins built on different SDK versions must never share one copy.
- Consumers build it from source for now (`add_subdirectory`), but include only the SDK headers.

## Consequences
- Engine internals can change without breaking consumers. Once nothing outside this repository includes `engine/include`, the engine can ship as a prebuilt archive plus the header, or move to a private repository, and consumers do not change. Shipping prebuilt then needs one combined archive per platform.
- The BlokDust plugin should become a consumer too; an SDK that only a second project uses drifts from the engine. The plugin needs more than the instrument level (host tempo and transport, world power, Dust automation, samples, Stage editing, snapshots), so a whole-world API grown from `wasm/bindings.cpp` comes next, and the WASM build should move onto it.
- Every new capability is a new function. Named controls are added that way, and the config grows through its `struct_size` field.
- The instrument does not yet play samples, hear host audio or follow host tempo.
- The replaced engine's memory stays allocated until the next load or destroy.

## Alternatives considered
- **Link the engine as a source dependency**: the internals become the API, any refactor breaks consumers, and the engine can never go private.
- **A C++ facade over a prebuilt library**: hides internals, but ties consumers to the same compiler and standard library, and does not reach WASM.
- **A shared library**: two plugins in one host would share or clash over one copy of the engine.
- **Swap engines under a lock**: the audio thread waits for the lock, the switch clicks, and held notes stop.
- **Free the old engine on the audio thread**: deallocation is not real-time safe.
