# Testing strategy

Everything an agent changes must be provable without a human (PROCESS-0004).

## Which gates to run
`pnpm bd ci` runs all of them. Otherwise, by what changed:

| Changed | Run |
|---|---|
| Docs, `blocks/` | `pnpm check` (indexes, `bd docs check`, codegen); `pnpm bd v1 verify` for manifests |
| Any code | `pnpm lint`, `pnpm bd size check` |
| `engine/` | `pnpm engine:configure && pnpm engine:build && pnpm test:engine`; `pnpm bd render --check --configs release,dev`; `pnpm bd wasm test`, `pnpm test:worklet`; `pnpm bd ci --only parity,miri` (a commit line `behaviour-change: <what>` skips parity) |
| Sound | `pnpm bd v1 audio`, `pnpm bd audio compare` (SPEC-AUDIO-V1-PARITY) |
| Stage drawing, UI | `pnpm web:build`, then `pnpm bd visual diff --full` and `pnpm bd ui capture\|diff` |
| `web/` | `pnpm web:build && pnpm test:web`, `pnpm test:e2e`, `pnpm test:ui-regressions` |
| `server/`, sharing, `mcp/` | `pnpm test:mcp`, `pnpm test:sharing`, `test:gallery`, `test:accounts`, `test:analytics`, `test:support`; `pnpm test:video` (Chrome; `--chromium` for the WASM AAC path) |
| MIDI / MPE | `pnpm test:mpe` (the engine tests run the same streams) |
| `plugin/` | `pnpm bd plugin test`, `pnpm bd plugin au`; Windows: `pnpm bd win engine\|plugin` |

## 0. Static checks (PROCESS-0006)
`pnpm lint` (`bd lint`) runs tsc over all TypeScript, Prettier, ESLint (strict type-checked, no `any`), `bd comments`,
rustfmt, clippy, clang-format and clang-tidy; `pnpm bd size check` keeps files to about 5,000 tokens. Findings already recorded in a
baseline may only shrink: after fixing or splitting code, run `pnpm bd lint prune` / `pnpm bd size baseline`. The
pre-commit hook (`pnpm bd lint install`) checks staged files; Rust and C++ warnings fail the build. A deliberate exception is a
`NOLINT(check): reason` on its line.

## 1. Engine unit tests
Catch2 tests use the plugins' C++ headers; Rust tests cover what those hide.
Table-driven tests per spec requirement (`// SPEC-CONNECTIONS-PROXIMITY R1`). Run natively; a subset also runs under WASM in Node.

## 2. Golden event streams and audio
Fixtures live in `tests/golden/*.json` (patch v2 + optional timeline `script` and MIDI Input `midi`); expected results in `tests/golden/expected/`. `pnpm bd render --check --configs release,dev` must pass. Engine maths uses `engine/core/src/dmath.rs`, not libm, so hashes do not depend on the platform.

`bd render` plays fixture patches for N seconds offline and outputs:
- an **event log** (tick, sample offset, block, event): compared **exactly** (hash);
- a **WAV**: compared by hash for determinism (same build) and by tolerance (spectral/RMS) across DSP changes;
- **descriptors** (loudness, clipping, silence, voices, expression): for sanity checks and auditioning.

Reference updates require an explicit `--update` and a commit line `golden-update: <reason>`.

## 3. Visual parity (SPEC-VISUAL-V1-PARITY)
- References: `pnpm bd v1 capture` from the pinned v1 build (deterministic: seeded `Math.random`, fixed viewport, tutorial suppressed, scene paused).
- Candidates: v2 renders the same fixtures (converted by the v1 importer) in headless Chromium.
- Compare: perceptual diff with thresholds from `tests/visual/thresholds.json`; outputs side-by-side + heatmap to `tests/visual/output/`.
- **Manifest geometry check:** `pnpm bd v1 verify` re-renders each block manifest with Canvas2D at v1's recorded stage metrics and diffs it against the v1 per-block references. It is proven to fail on a quarter-cell vertex shift (2.6%) and a wrong palette index (21%).
- The `/library` page is itself a visual fixture for every block × theme.

## 4. Black-box end-to-end (Playwright)
Drive the real app like a user: open, add blocks from the menu, drag into catchment, press play, and assert on **observable** outputs only: connection lines appear, the AudioWorklet output buffer is non-silent, share link round-trips, embed plays after tap. No reaching into internals except a read-only test probe (`window.__bd_probe`) that exposes engine snapshots.

### Bug regressions (owner rule)
Every bug, reported or found, is reproduced first as an automated test that **fails on the buggy build**, then fixed, and the test is kept. Browser and UI bugs go in `tests/e2e/ui-regressions.ts` (`pnpm test:ui-regressions`, one named check per bug, part of `bd ci`); engine and DSP bugs go in `engine/tests/` (e.g. `test_review_fixes.cpp`). Record the failing-then-passing evidence in the commit or change notes.

### Sharing backend
`pnpm test:sharing` (`tests/e2e/sharing.ts`, part of `bd ci`) runs the real Worker locally (`wrangler dev`, local D1). `pnpm test:sharing:base` runs it with the app under a base path, `/blokdust` (wrangler env `based`; SHARING-0004). The deployed envs serve the app at the root (SHARING-0006); test `legacy-path` covers their `/blokdust` redirect.
It uses Cloudflare's test Turnstile key, a siteverify mock and a Freesound mock (`tests/e2e/mock-services.ts`), and
answers Freesound's CDN with generated audio, so it never touches the network beyond Turnstile's script.

`pnpm bd server smoke --env staging` runs the same suite against the deployed Worker. It drives the installed Google
Chrome over CDP without automation flags, because Turnstile refuses automated browsers but passes a normal one. That
proves the real bot check and real Freesound end to end.

## 5. Plugin
pluginval (strictness ≥ 5) on VST3/AU; a headless host harness (JUCE `AudioPluginHost`-style CLI) loads the plugin, restores a patch, renders 10 s without the editor, and compares to the golden render.

## 6. Performance budgets
Stress fixtures (100 blocks, 2k particles): frame time p95 < 8 ms on the M-series baseline; engine < 15% of a 128-frame block at 48 kHz. `pnpm bd perf` records baselines in `docs/engineering/perf-baselines.md`; it is not a gate.
