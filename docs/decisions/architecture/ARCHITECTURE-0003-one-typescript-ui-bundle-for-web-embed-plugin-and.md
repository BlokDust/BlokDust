---
id: ARCHITECTURE-0003
title: One TypeScript UI bundle for web, embed and plugin
status: accepted
date: 2026-11-05
domain: architecture
tags: [ui, webview, mcp]
supersedes: []
---
# ARCHITECTURE-0003: One TypeScript UI bundle for web, embed and plugin

## Context
The website, embeds and the plugin editor must look identical. Building native UIs per surface would multiply work and
break visual parity.

## Decision
`web/` builds one app (TypeScript, PixiJS stage, v1's ported UI) that adapts to where it runs: the full editor on the
website, the player on an embed's page (stage and play, no editing chrome), and inside the plugins, which show it
through JUCE 8's WebView and give it a host bridge in place of the WASM engine.

## Consequences
- The engine sits behind one interface: the AudioWorklet's MessagePort on the web (ARCHITECTURE-0004), the WebView's
  native functions and events in the plugins.
- Plugin UI performance depends on the system WebView (WKWebView, WebView2).
- A chat-app surface (SHARING-0003) would be one more place the same app adapts to.
