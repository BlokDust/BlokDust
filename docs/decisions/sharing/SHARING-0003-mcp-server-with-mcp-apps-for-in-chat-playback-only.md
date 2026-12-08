---
id: SHARING-0003
title: MCP server with MCP Apps for in-chat playback only
status: proposed
date: 2026-12-07
domain: sharing
tags: [mcp, ai]
supersedes: []
---
# SHARING-0003: MCP server with MCP Apps for in-chat playback only

## Context
MCP Apps lets a tool show an iframe in Claude, ChatGPT and other hosts. Models place blocks badly by coordinates alone.

## Decision
One MCP server definition, over stdio locally and stateless HTTP at `/mcp` on the existing Worker (owner). It teaches
blocks from the manifests, checks patches in the WASM engine, lays out a wanted graph with a solver, and plays the
result as an MCP App framing the embed player. **Playback only:** the chat cannot live-edit a playing patch.

## Consequences
- The Worker bundles the engine WASM (Workers can't compile it at runtime).
- Patches travel in the link (`?c=p…`, `/embed/p…`); nothing from a chat is stored until a user saves it.
- Hosts without MCP Apps get the share link.
