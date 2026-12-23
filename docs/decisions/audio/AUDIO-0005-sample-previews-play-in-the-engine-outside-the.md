---
id: AUDIO-0005
title: Sample previews play in the engine, outside the patch
status: accepted
date: 2026-12-20
domain: audio
tags: [audio, samples, freesound, plugin]
supersedes: []
---
# AUDIO-0005: Sample previews play in the engine, outside the patch

## Context
The owner wants to hear Freesound results before loading one into a block. A preview must work in the plugins (whose
page cannot play audio of its own into the host), start fast, and stay off the Freesound API quota. Preview files on
Freesound's CDN take no API key, so playing them costs no quota; a search does.

## Decision
We will play previews with one engine voice that is not part of the patch. The host streams a capped start of
the sound's preview file (an HTTP Range request), decodes what has arrived so far and hands the engine the frames as
they come; the voice waits when it runs out and fades back in. Hosts mix the voice into their output at master volume
after the Recorder takes its copy. Offline renders and videos use their own engine, which never previews.

## Consequences
- The same preview works on the web, in the plugins and on iPad; in a DAW it reaches the track like any output.
- First sound comes after a few tens of kilobytes rather than the whole file.
- The Recorder, renders, offline bounces and videos never contain a preview.
- A fixed cap bounds the memory a preview holds (for iPad).

## Alternatives considered
- **An HTML audio element in the page:** not heard in the plugins (owner: a deal breaker).
- **Loading the sound into the block to hear it:** what the panel did; slow, and it changes the patch.
- **A limiter or own volume for previews:** owner: master volume is enough.
