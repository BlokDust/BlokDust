---
id: PROCESS-0007
title: Docs hold only what the code cannot tell; changes fold into specs and are deleted
status: accepted
date: 2026-12-02
domain: process
tags: [docs, agents]
supersedes: []
---
# PROCESS-0007: Docs hold only what the code cannot tell; changes fold into specs and are deleted

## Context
Agents read docs as instructions and trust them completely. A paragraph that was true once looks the same as a
rule in force, and a doc that restates the code goes stale the first time the code moves. Studies of agent context
files find they help only with what the code cannot tell a reader, and cost tokens on every read otherwise.

## Decision
- **Write only what the code cannot tell a reader**: requirements a test proves, why a choice was made, constraints,
  owner decisions and external facts. Never describe how the code works, list its files or restate a config or a
  tool's usage; point to the source of truth instead.
- **One current truth**: specs and ADRs say what is true now. No change IDs and no account of how it changed; git has that.
  A released decision that is reversed gets a new ADR that lists the old one in `supersedes:`, and the old file is
  deleted.
- **Change folders are open work**: `docs/specs/changes/` holds only proposed, approved or in-progress work. The PR
  that finishes a change folds its lasting facts into specs and ADRs and runs `pnpm bd docs close`, which deletes the
  folder (`pnpm bd docs show` reads it back from git). Work that fits one PR may skip the change folder: the PR
  description is the proposal.
- **Checked, not remembered**: `pnpm bd docs check` (in `pnpm check` and `bd release tag`) fails on a closed or shipped
  change still open, a proposed ADR or draft spec no open change owns, a superseded ADR still on disk, citations of
  closed changes or replaced ADRs, missing repo paths, history words over the baseline, and any doc tree over its word
  budget. Budgets and baselines (`tools/docs/`) only fall; raising one is a visible `bd docs raise <tree>` in review.

## Consequences
Docs shrink as work ships instead of growing with every change. Agents load less and are not steered by dead plans.
The story of a change lives in git and the PR, one `bd docs show` away.

## Alternatives considered
- **Archive closed changes in a folder**: agents still find and read them; the pile still grows.
- **Fold at release, not at merge**: specs would describe the last release while the code on `main` moved on.
