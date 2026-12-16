---
id: SPEC-PATCH-FORMAT-V2
title: Patch format v2
status: active
domain: patch-format
adrs: [DATA-0001, DATA-0005, DATA-0004, SCOPE-0006, PLUGIN-0003]
updated: 2026-12-03
---
# Patch format v2

## Purpose
The one portable form of a BlokDust creation (DATA-0001), read and written by the website, embeds, the plugins'
state and files, and the backend.

## Requirements
**The format**
- **R1.** A patch is JSON with `format: "blokdust.patch"` and `version: 2`; readers refuse another version.
- **R2.** It holds `seed`, optional `tempo` (R6a), `view` (R2a), `blocks` (`{ id, type, x, y, z, params }`), and the
  optional `refs` (R5), `connectionOrder` (R4), `labels` (R2c), `macros` (R7), `sources` (R11), `automation` (R5a) and
  `meta.title` (R10).
- **R2a.** *(owner)* `view` is the view the patch was saved at (`x`, `y`: the stage offset in grid units; `zoom`).
  Every save records it; opening shows it; Insert ignores it; the engine never reads it. Without one, opening fits
  blocks and labels below the menus, as close as one step past the default zoom.
- **R2b.** *(owner)* Params hold a block's state as it is now, including what the engine changes itself: a Toggle's
  `logic` follows its hits, so every reopened patch has each Toggle as it was (v1 kept `Params.logic`). That change
  alone is not an unsaved edit.
- **R2c.** *(UI-0011)* `labels` are notes on the stage: `{ id, text, x, y }`, `x`/`y` in grid units (half cells
  allowed), `text` length-limited, newlines break lines. The engine never reads them; Insert brings them along, moved with the blocks.
- **R3.** Block `type` is a stable namespaced id from the manifests (`source.*`, `fx.*`, `power.*`, `input.*`). Params
  are in the manifest's real units; unknown params are dropped with a warning; missing ones take defaults.
- **R3a.** *(AUDIO-0003)* An LFO names what it moves in `target`, `"<block id>:<param key>"` (patch ids; Insert rewrites
  it when ids change). Loaders resolve it once every block is known; the engine's resolved target is never read from a
  patch. An unresolved target leaves the LFO idle.
- **R3b.** *(CHG-0045)* The plugin never fails on a field of the wrong type (a DAW project, an opened file): it drops
  the field, as if absent, and loads the rest; a block without a string `id` and `type` is dropped whole.
- **R4.** Connections are never stored (SPEC-CONNECTIONS-PROXIMITY R7). `connectionOrder`, `[[blockId, blockId], …]`,
  lists connected pairs oldest first (SPEC-CONNECTIONS-PROXIMITY R4a); loaders replay it after adding the blocks,
  ignoring unknown or unconnected pairs. Without it, pairs connect in block order.
- **R5.** Samples are references into `refs`, never audio (DATA-0005). A sampler's `track` param is the ref key:
  `freesound:<id>` (portable) or `file:<name>` (the user's own file, with a fingerprint; native builds add its path).
  Only refs a block uses are kept. A patch with a `file` ref is marked non-portable when shared
  (SPEC-SHARING-BACKEND R12–R14).
- **R5a.** *(PLUGIN-0003)* `automation` maps the plugins' fixed host slots to block params, one entry per slot and per
  param; an entry may carry a learned MIDI CC. Entries for missing blocks are dropped on load. The plugin editor sets
  it (right-click a slider → DUST n / CLEAR).
- **R5b.** A patch can travel in a URL as `?c=p<base64url(deflate-raw(JSON))>`, and `/embed/p<…>` plays it as an embed;
  tokens without the `p` are server share ids (SPEC-SHARING-BACKEND R1).
- **R6.** The server refuses a patch over its size limit; typical patches are a few KB.
- **R6a.** `tempo` (BPM) is written once the user sets one (SIMULATION-0003). In the plugins the host's tempo wins.
- **R7.** *(SCOPE-0006)* `macros` holds what is inside each Stage: `{ block, blocks, connectionOrder?, labels?, view? }`,
  `block` being the Stage's id and the rest read as in a patch (R2a–R4). Ids inside a macro are their own namespace; an
  LFO `target` there names a block of the same macro. A macro whose `block` is not a `source.stage` in `blocks` is
  dropped; a Stage inside a macro has no world. Refs are patch-wide. Insert brings the macros of the Stages it adds.
- **R8.** v1 save files (`{Composition: […]}`) are imported (DATA-0004).

**Files and the Patches panel** (drawn only with v1 panel pieces; nothing in SAVE / SHARE replaces the patch)
- **R10.** A `.blokdust` file is a patch as UTF-8 JSON, titled by `meta.title`; the same file opens in the plugins and
  on the web, and so do v1 save files.
  - **Open** replaces the scene: blocks, refs and tempo (the plugins keep the host's tempo); `automation` is dropped.
    Over unsaved changes (the patch differs from what was last saved, shared or opened) it asks: CANCEL · SAVE FIRST ·
    OPEN ANYWAY.
  - **Insert** adds the file's blocks with their layout, ids that don't clash, and their refs; tempo and automation are
    ignored. The blocks follow the pointer (drawn pressed) until a click puts them down; on touch they start mid-view
    and a finger drags them. Esc cancels; Cmd/Ctrl+Z right after takes the Insert out. With a Stage open, Insert (file,
    OPEN or gallery) puts the blocks inside it, leaving out Stage blocks and their macros: this is how a Stage takes a
    patch (owner). Insert never asks.
  - A picked or dropped file asks Open or Insert; a file that isn't a patch says so.
  - OPEN lists the user's own patches in one scrolling list (owner: no pages): in the plugins the patches folder, above
    the built-in presets; on the web, the patches this browser saved (one per title, in local storage) and the
    signed-in account's. The web has no presets here (owner: they are @blokdust's EXAMPLES in the gallery,
    SPEC-SHARING-GALLERY R16). Each has a bin (asks "Delete <name>?"): the web forgets it in this browser (files and
    links untouched); the plugins move the file to the Trash (iPad deletes it).
  - *(owner)* Patches opens on the tab last chosen. OPEN FROM YOUR DEVICE is a bordered button like RANDOMISE TITLE at
    the right of the row under OPEN's list, not shown in a phone's browser. OPEN has no hint line; its list and
    GALLERY's start at the same height, clear of the tabs, in same-size windows. On a phone (portrait)
    OPEN and GALLERY run from the tabs to the foot of the screen with taller rows in larger type, and the video view from
    the tabs down.
  - *(owner)* The web's SAVE tab is SAVE · SAVE AS · DOWNLOAD PATCH, no help lines. SAVE makes the link the first time
    and then saves changes onto it (v1 SAVE; a link made elsewhere gets a new one); unchanged, it is off. SAVE AS makes
    a new link, leaving the old one, and is offered only while the patch differs from its link. While saving the button
    reads SAVING (no spinner). SAVE and SAVE AS take v1 SharePanel's colours; DOWNLOAD PATCH is black on v1's third
    options colour, or the options colour most readable with black where that falls below WCAG AA (every palette).
  - *(owner)* Saved and unchanged, SAVE gives way to "Saved. Share your creation with this unique URL:", the link small
    on a rule (a click copies it) and a bordered COPY LINK; on a phone COPY LINK and SHARE (the share sheet) go under it.
    Changed since, SAVE CHANGES (SAVE for a link this device can't save over) returns and the link dims under it. v1's
    message bar confirms (LINK COPIED, SAVED · LINK COPIED).
  - *(owner)* The user's patches never share a name: a save making a new link under a name OPEN already lists gets
    " (2)", " (3)"… in the name field first; saving over a link may keep its name.
  - *(owner)* The video view (SAVE with MAKE VIDEO on) shows the player, its button and the link to copy, with BACK at
    the top left and no name or RANDOMISE TITLE.
  - *(owner)* The plugins' SAVE tab has SAVE TO COMPUTER, then CREATE SHARE LINK, which opens the public site with the
    patch in the address; the site makes the link as it loads and the address bar shows it.
  - A `file` sample the machine can't find shows as missing and is relinked by dropping a file on the block or with
    LOCATE FILE.
  - SAVE TO COMPUTER (the web's DOWNLOAD PATCH) asks where: the plugins start in `~/Music/BlokDust/Patches`; the web
    uses the browser's save dialog where there is one (Music first, then the folder last used), else a download. Names
    may use any characters; the file name drops only those a file system can't hold.
  - iPad: the patches folder is `BlokDust/Patches` in an App Group shared by the app and its AUv3. SAVE TO COMPUTER
    exports through the document picker and FROM YOUR COMPUTER opens a file picked there.
  - Built-in presets are `.blokdust` files in the repo, published as @blokdust's gallery patches.
- **R11.** *(owner)* A patch lists where its blocks came from, so a gallery family tree can follow it one day:
  - `sources`: one entry per saved (server) patch Insert brought in, `{ id, rev, title, by, blocks }`, `blocks` being
    the ids here of its blocks still present. Entries with none left are dropped on save; only the newest are kept.
  - Opening keeps `sources`; inserting carries the inserted patch's `sources` along under the new ids, so the chain
    survives a local file in the middle.
  - A patch opened from a link and saved again is a remix: the server keeps `parent` (SPEC-SHARING-GALLERY R11).
  - The plugins have no gallery, so what they insert from files carries no `sources`.

## Verification
The web and plugin load tests and `pnpm test:ui-regressions` cite these IDs; v1 import is checked against
`tests/visual/fixtures/v1/`.
