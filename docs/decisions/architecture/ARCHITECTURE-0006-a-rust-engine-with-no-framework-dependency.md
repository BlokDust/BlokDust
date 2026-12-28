---
id: ARCHITECTURE-0006
title: A Rust engine with no framework dependency
status: accepted
date: 2026-12-23
domain: architecture
tags: [engine, rust, wasm, juce]
supersedes: [ARCHITECTURE-0001]
---
# ARCHITECTURE-0006: A Rust engine with no framework dependency

## Context
The same audio and simulation must run in the browser, DAW plugins and a standalone app with the same results. JUCE
does not target WebAssembly. The engine plays strangers' patches, where a stray C++ index reads other memory: one
crafted wavetable pitch did.

## Decision
`engine/` is Rust with no JUCE, no OS APIs and no allocation or locks on the audio thread. `unsafe` is denied except
at the C, C++ and WASM boundaries. It builds to WebAssembly for the web and one static library for everything else.
The plugins stay JUCE and C++, on thin classes (`engine/include/blokdust`) over that library.

A rewrite or optimisation must not change the sound: `pnpm bd parity` compares it with a reference commit's engine
bit for bit.

## Consequences
- A bad index aborts, so indexes a patch can influence are bounded first.
- Building a plugin needs a Rust toolchain; the web needs no Emscripten.

## Alternatives considered
- **C++ with sanitizers**: they catch only what tests run.
- **Plugins in Rust too**: loses JUCE's AUv3, AU and standalone wrappers.
- **Web Audio on the web, native code in the plugin**: two engines that drift apart.
