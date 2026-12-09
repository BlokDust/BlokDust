---
id: CHG-0052
title: MCP server for making patches
status: proposed
date: 2026-12-07
specs: [SPEC-SHARING-MCP]
adrs: [SHARING-0003]
---
# CHG-0052: MCP server for making patches

## Why
Anyone with an MCP client (Claude.ai, Claude Code, ChatGPT) should be able to say "a dreamy synth with a slow filter"
and get a BlokDust patch that loads, connects the way the model meant and plays in the chat (roadmap: MCP App).
Models can't do that from the generated block list alone: they need what each block and param does, how close blocks
must be to connect, what makes a block sound, and a way to check their patch against the real engine.

## What changes
- **Block knowledge in the manifests** (DATA-0002): every param gets a plain-English `description` (what it does, its
  unit and useful range); `bd codegen --check` fails on a param without one (SPEC-SHARING-MCP R2).
- **`mcp/` package**: one transport-free `createServer` (SPEC-SHARING-MCP R1), served
  - over stdio for local clients (`pnpm bd mcp stdio`), and
  - over stateless Streamable HTTP at `/mcp` on its own Worker behind the site, public, no auth, rate-limited (R1a).
- **Resources** (R3): the patch guide (format, grid, proximity, power, chains, LFO targets, samples), the block
  catalogue, and one resource per block; numbers in them come from the manifests.
- **Tools**
  - `find_blocks` (R4): one call filters by text, kind, category, param or id, with summary or full detail. Replaces
    one-call-per-block lookups.
  - `validate_patch` (R5): structural checks, then the WASM engine loads the patch and reports the connections it
    actually made, blocks nothing connects to, and, given the intended connections, what is missing or extra, with
    the distance and catchment for each. A valid patch comes back with its share link (`?c=p…`, R5b).
  - `layout_patch` (R6): the model gives blocks and the connections it wants; a solver places them on the grid so
    proximity yields exactly that graph, checked by the engine.
  - `show_patch` (R7): an MCP App that plays the patch in the chat (the embed player), and the share link for hosts
    without MCP Apps.
- **Prompt** `make_patch` (R8): idea → read the guide → find blocks → layout or place → validate until valid → show.
- **Embeds take URL patches**: `/embed/p<token>` plays a patch carried in the URL, as `?c=p…` does
  (SPEC-PATCH-FORMAT-V2 R5b, SHARING-0002).
- **Tool** `bd mcp` (stdio server, `inspect` to call any tool from the command line, `selftest`).

## Out of scope
- Accounts, saving to the server or the gallery from the chat; live-editing a patch while it plays (SHARING-0003).
- Samples beyond Freesound refs the model already knows; audio rendering to judge the sound.

## Acceptance
- `pnpm test:mcp` passes: every requirement of SPEC-SHARING-MCP cited by at least one test.
- `pnpm check`, `pnpm lint`, `pnpm bd size check`, `pnpm test:sharing` pass.
- `pnpm bd mcp inspect validate_patch --file web/src/patch/presets/05-step-sequencer.blokdust` reports the engine's
  connections and a share link that opens the same patch.
- `pnpm test:mcp` lays out multi-chain requests whose engine connections equal the requested ones.
- On staging, Claude.ai with `<staging>/mcp` as a custom connector turns "dreamy synth with a slow filter" into a
  valid patch that plays in the chat (owner check).

## Risks and unknowns
- Workers can't compile WASM at runtime: the Worker bundles the engine module at deploy, so the site build must make
  the WASM first.
- The solver can't satisfy every graph (one effect's catchment can't reach two sources far apart without also
  reaching others); it must say which connections it couldn't make rather than return a wrong layout.
- MCP Apps hosts sandbox the player: audio needs a click inside the frame, and the embed origin must be allowed as a
  frame domain. ChatGPT's support may differ from Claude's.
- Claude.ai calls `/mcp` from a few shared addresses, so the per-IP limit is shared by all its users; watch 429s on
  staging before production.
- 34 manifests are still drafts with `unit: null`; their param descriptions must come from v1 source and the engine,
  not guesses.
