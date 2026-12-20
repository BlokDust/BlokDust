---
id: SPEC-ARCHITECTURE-ENGINE-SDK
title: Engine SDK
status: active
domain: architecture
adrs: [ARCHITECTURE-0005, ARCHITECTURE-0001, SIMULATION-0001]
updated: 2026-12-19
---
# Engine SDK

## Purpose
Other products play BlokDust patches through `blokdust.h` without seeing the engine (ARCHITECTURE-0005). This spec owns what that boundary promises: what a consumer can see, what stays deterministic, and how patch loads behave while notes are held.

## Requirements
- **R1.** Consumers MUST see only `blokdust.h` (a C ABI, valid C and C++) and its header-only C++ wrapper. Building against the SDK target MUST NOT make the engine's headers or nlohmann_json includable. The library MUST be static.
- **R2.** `bd_version()` MUST return the BlokDust release. Within one version, the same patch, MIDI and config MUST give audio bit-identical to driving the engine directly.
- **R3.** The instrument's config MUST carry sample rate, largest block and polyphony. Polyphony MUST reach the engine's polyphony setting; leaving it unset keeps the engine's default.
- **R4.** Each MIDI Input block the BlokDust plugin drives MUST hear every MIDI event through its own parser, with the render split at each event's offset. A process call longer than the largest block MUST be rendered in pieces with the same result.
- **R5.** A load MUST build the patch off the audio thread, and process MUST never allocate, lock or block (checked by `-Wfunction-effects` and RealtimeSanitizer). A load while playing MUST crossfade from the old patch without a click, and the old patch MUST be freed off the audio thread. A failed load MUST keep the playing patch and say why; a successful one MUST list what it dropped. The last load MUST play, even mid-crossfade.
- **R6.** Notes held across a load MUST play on in the new patch in the order pressed, with their MPE state (zones, bend ranges, bend, slide, pressure), and releasing them later MUST stop them. No note may be left sounding.
- **R7.** Instances MUST share no mutable state: two in one process render as each would alone.
- **R8.** All notes off MUST release every held note, and MAY be called from any thread.

## Scenarios
- **S1.** Given a patch and a recorded MPE stream, when rendered through the SDK and through the engine directly, then the audio is bit-identical (R2, R4).
- **S2.** Given a chord held on one patch, when another patch loads, then the change has no step larger than either patch makes on its own, the chord sounds on in the new patch, and after release the output falls silent (R5, R6).

## v1 reference
None: v1 had no SDK.
