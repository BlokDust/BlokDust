---
id: CHG-0053
title: iPhone app
status: in-progress
date: 2026-12-18
carried: v2.4.0
specs: [SPEC-SHARING-ACCOUNTS, SPEC-SHARING-BLOKDUST-GLOSSARY]
adrs: [UI-0017, SHARING-0012, LICENSING-0003]
---
# CHG-0053: iPhone app

## Why
The iOS app is iPad only, but the website already works on a phone held upright, and the app shows the same page.
Owner: ship the app (and its AUv3s) on iPhone too, as an update after the iPad release, never blocking it (UI-0017).

## What changes
- The iOS app and both AUv3 extensions declare iPhone and iPad; iPhone gets portrait and both landscapes.
- `bd plugin ios test` runs every check on an iPad and an iPhone Simulator; `ios device|log --iphone` use a real
  iPhone; `ios archive` checks that the build declares iPhone and iPad.
- Wherever docs and the site say "the iPad app", they name the iOS app (SPEC-SHARING-ACCOUNTS,
  SPEC-SHARING-BLOKDUST-GLOSSARY R4, SHARING-0012, LICENSING-0003).
- Fixes for whatever the iPhone checks find, each with a test that fails first.

## Out of scope
- Any phone redesign of the stage or blocks (UI-0017).
- The iPad release: it ships without waiting for this.
- Visuals delayed to match Bluetooth output latency (owner: worth doing later).

## Acceptance
- `pnpm bd plugin ios test` passes on both Simulators: golden hashes ≡ native, state round-trips, editor ready,
  app checks (including `iphoneAndIpad`).
- `pnpm bd plugin ios archive` passes its checks, `iphoneAndIpad` included.
- The owner has played the app and the AUv3 on a real iPhone (see tasks) and said go.

## Risks and unknowns
- **One-way:** once iPhone ships, the App Store doesn't let the app drop it.
- **Host windows:** GarageBand, AUM, Loopy Pro and Cubasis give a plugin a small pane on iPhone; the page's layout
  there is untested (the iPad's short GarageBand view was the nearest case).
- **Memory:** extensions get less memory on an iPhone; each instance runs a web view and the engine.
- **Audio:** the Simulator can't play the app's audio on this Mac, so speaker, headphones, ringer switch and
  interruptions (calls, alarms) are device-only checks.
- **New iPhone sizes in App Store Connect:** iPhone screenshots are required for the listing.

<!-- Open work only. The PR that finishes it folds what lasts into specs/ADRs: `pnpm bd docs close CHG-0053`. -->
