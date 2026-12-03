---
id: SHARING-0004
title: One public base URL and a configurable base path
status: accepted
date: 2026-11-05
domain: sharing
tags: [hosting, domain]
supersedes: []
---
# SHARING-0004: One public base URL and a configurable base path

## Context
Where the app is hosted can change (SHARING-0006 chose blokdust.funputs.com), and shared links must survive a move.

## Decision
Every absolute URL (share links, oEmbed, Open Graph tags, embed `src`) is built from one `PUBLIC_BASE_URL` setting,
and every route works under a base path (`/` or `/blokdust`). Share ids are domain-independent.

## Consequences
Moving host is a configuration change plus redirects from the old one, so links made before the move keep working.
No deployed env uses a base path; the local `based` env and `pnpm test:sharing:base` keep it tested.
