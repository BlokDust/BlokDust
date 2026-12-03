---
id: SHARING-0001
title: Backend on Cloudflare Workers + D1, saving with v1's semantics
status: accepted
date: 2026-11-05
domain: sharing
tags: [backend, cloudflare, cost]
supersedes: []
---
# SHARING-0001: Backend on Cloudflare Workers + D1, saving with v1's semantics

## Context
Free app and plugin, near-zero budget. Patches are small JSON.

## Decision
- **Workers** serve the API and static assets; **D1** stores patches; **Turnstile** protects saving from bots.
- Saving follows v1: **Save** updates the same link, **Save As** makes a new id with `parent` set (v1's lineage).
  Every save is its own revision row, and a link opens the latest one.
- Saving needs no account: it returns an unguessable edit token kept in the browser, which plays v1's `SessionId`
  role (overwrite and delete). Accounts are optional on top (SHARING-0008).

Specified in SPEC-SHARING-BACKEND R2–R4 and R7.

## Consequences
- Fits Cloudflare's limits for a long time, given patches of 64 KB or less.
