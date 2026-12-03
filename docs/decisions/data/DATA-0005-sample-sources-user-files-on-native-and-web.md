---
id: DATA-0005
title: "Sample sources: user files on native and web, Freesound as portable fallback"
status: accepted
date: 2026-11-05
domain: data
tags: [samples, files, freesound, plugin, cost]
supersedes: [DATA-0003]
---
# DATA-0005: Sample sources: user files on native and web, Freesound as portable fallback

## Context
The most valuable audio is the user's own: stems and recordings from their DAW project, dropped into Sample or Granular and mangled. That audio belongs to the user, already lives on their disk or in their DAW project, and never needs to touch our servers.

## Decision
Patches store **references**, never audio, in `refs` (SPEC-PATCH-FORMAT-V2 R5). Two providers:

1. **`file`: the user's own audio file**, with a fingerprint (size and a SHA-256 of its first and last 64 KB) to know it
   again.
   - **Plugins:** dropped from Finder/Explorer or the DAW, or picked. The path is kept too; a missing file is looked for
     near where it was, then shows as missing until relinked. The DAW project keeps the reference, so the audio stays
     part of the user's project.
   - **Web:** dropped or picked, for the session. Chromium keeps a File System Access handle (in IndexedDB, by
     fingerprint), so the file reloads next visit after a permission prompt; Safari and Firefox ask for the file again
     and the fingerprint confirms it.
2. **`freesound`: Creative Commons audio from the Freesound API** (CC0, CC-BY and CC-BY-NC, attributed). The only
   **portable** source: shared links and embeds use it, because only it resolves for someone else. The Worker holds
   the API key for search; browsers fetch previews from Freesound's CDN, so we never relay audio.

A patch with `file` samples still saves and shares; recipients see the block as missing, and sharing warns that the
patch is not fully portable. v1's default sounds lived on a host that is gone, so new Sample and Granular blocks start
with CC0 Freesound sounds: they play at once, as in v1, and stay portable.

## Consequences
- Zero audio storage or bandwidth cost, and no copyright liability: the user's audio never leaves their machine.
- Loading and decoding samples is the host's job (JUCE natively, the browser on the web), never on the audio thread.

## Alternatives considered
- **Freesound only**: portable but ignores the user's own material, which is the most compelling use in a DAW.
- **Upload to our storage:** cost, liability, and against the owner's constraints.
