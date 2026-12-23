---
id: SPEC-PLUGIN-UPDATE-NOTICE
title: Update notice
status: draft
domain: plugin
adrs: [PLUGIN-0005, SHARING-0010]
updated: 2026-12-20
---
# Update notice

## Purpose
The desktop plugins and standalone app have no updater: they say when newer installers are published. The App Store
updates iOS.

## Requirements
- **R1.** `GET /api/releases/latest` MUST answer only the published release's version and date: cacheable, no cookies
  or identifiers, readable by the plugins' page.
- **R2.** The desktop page (not iOS) MUST ask when the editor opens and on a focus return at most daily, never on a
  timer, sending nothing but the request whatever the usage stats switch says.
- **R3.** It MUST offer only a newer x.y.z version, downloading that version's installer for the computer's OS from
  the downloads host; nothing else in the answer becomes a link or text.

## Open questions
- How a major release is made more noticeable (owner).
