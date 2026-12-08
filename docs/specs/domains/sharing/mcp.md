---
id: SPEC-SHARING-MCP
title: MCP server for making patches
status: draft
domain: sharing
adrs: [SHARING-0003, DATA-0002, ARCHITECTURE-0002]
updated: 2026-12-07
---
# MCP server for making patches

## Purpose
Lets any MCP client turn an idea into a BlokDust patch: the model learns the blocks and the rules from the server,
checks its patch against the real engine, and hands the user something that plays.

## Requirements
**Serving**
- **R1.** One server definition serves every transport: the same resources, tools and prompt over stdio and HTTP.
- **R1a.** *(owner)* The public endpoint is `/mcp` on the site's Worker: stateless, no sign-in, nothing stored,
  rate-limited per IP like the API (SPEC-SHARING-BACKEND R5a).

**What the model can learn**
- **R2.** *(owner)* Everything the server says about a block or param comes from its manifest (DATA-0002). Every param
  has a plain-English description; codegen refuses a manifest without one.
- **R3.** Resources: a patch guide (the format, the grid, how proximity connects blocks, what powers a source, chain
  order, LFO targets, sample refs, a worked example), a catalogue of every block, and one resource per block. Each
  catchment, range and default in them is the manifest's.
- **R4.** `find_blocks` answers any block question in one call: it filters by free text, kind, category, param (key,
  label or description) and ids, together, and returns a summary or full detail per block.

**Checking a patch**
- **R5.** `validate_patch` reports errors (the patch would not load as meant: wrong format or version, unknown block
  type, duplicate id, unknown or out-of-range param, LFO target that resolves to nothing) and warnings (it loads but
  likely isn't what was meant), each naming the block and field.
- **R5a.** The connections it reports are the engine's own, from loading the patch into the WASM engine
  (ARCHITECTURE-0002); the server never decides a connection itself. Given the intended connections, it lists the
  missing and unexpected ones with the pair's distance and the catchment that decides it.
- **R5b.** A patch with no errors comes back with its share link (`?c=p…`, SPEC-PATCH-FORMAT-V2 R5b), which opens
  that patch unchanged.

**Making a patch**
- **R6.** *(owner)* `layout_patch` takes blocks and the connections wanted and places the blocks on the grid so the
  engine makes exactly those connections. If it can't, it returns the best layout with the connections it couldn't
  make, never a layout that claims a connection the engine doesn't make.
- **R7.** *(owner)* `show_patch` plays a valid patch in the chat as an MCP App (the embed player) and always also
  returns the share link, for hosts without MCP Apps. It refuses a patch with errors.
- **R8.** A `make_patch` prompt takes an idea and leads the model through the guide, `find_blocks`, layout,
  `validate_patch` until there are no errors, then `show_patch`.

## Scenarios
- **S1.** Given a Tone just inside a Filter's catchment and one just outside, then `validate_patch` reports the first
  pair connected and the second not, with both distances (R5a).
- **S2.** Given "every block with a frequency param", then one `find_blocks` call returns them all (R4).
- **S3.** Given Emitter → Power → Tone → Reverb wanted, then `layout_patch` returns a patch the engine connects exactly
  that way, and its link opens it (R6, R5b).

## Open questions
- Which MCP Apps hosts allow the embed's origin as a frame domain, and whether audio starts from a click there.
