---
id: UI-0017
title: iPhone and iPad app; no mobile redesign
status: accepted
date: 2026-12-18
domain: ui
tags: [ui, scope, ios, app-store]
supersedes: [UI-0004]
---
# UI-0017: iPhone and iPad app; no mobile redesign

## Context
The website already works on a phone held upright: the stage and blocks keep v1's look and the panels a phone needs
lay out for it. The iOS app shows the same page in a web view, so it gets that layout on an iPhone unchanged. Owner:
ship the app on iPhone as well as iPad, without holding up the iPad release.

## Decision
We will target desktop browsers, tablets and phones. The iOS app (with its AUv3s) runs on iPhone and iPad as one App
Store product. Nothing is redesigned for a phone: the stage and blocks are v1's, and the panels a phone needs
(Settings, Patches, accounts, options) lay out for a phone held upright (owner).

## Consequences
- Apple doesn't let an app drop iPhone once it has shipped there, so iPhone ships only after the owner has played it
  on a real iPhone, in the app and inside iPhone hosts.
- An iPhone host gives a plugin a far smaller window than an iPad host; the page has to stay usable there.
- The App Store listing needs iPhone screenshots, and App Review tests the app on iPhone too.
- The Simulator tests run on an iPad and an iPhone.

## Alternatives considered
- **iPad only:** simpler to test and review, but leaves out phone users, and the website already works on phones.
- **A separate iPhone app:** two listings and two purchases for the same app.
