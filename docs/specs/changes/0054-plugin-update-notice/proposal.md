---
id: CHG-0054
title: Plugin update notice
status: in-progress
date: 2026-12-20
carried: v2.4.0
specs: [SPEC-PLUGIN-UPDATE-NOTICE]
adrs: [PLUGIN-0005, SHARING-0010]
---
# CHG-0054: Plugin update notice

## Why
The desktop plugins and standalone app never learn that newer installers exist, so users stay on old versions. Owner:
put the system in place before BlokDust has many desktop users; users already on old builds are not a concern.

## What changes
- The Worker serves the latest release's version to the plugins (SPEC-PLUGIN-UPDATE-NOTICE R1).
- The desktop plugins' page asks for it when the editor opens and on a focus return at most daily (R2, R3).
- Settings › About, above Current Build (owner, mock-up A): "Update available: <version> · Download", in the build
  line's type; Download fetches this OS's installer.

## Out of scope
- A more prominent notice for major releases: the owner rejected every mock-up so far (a mark under the settings
  icon, a header item, the message bar).
- Downloading and installing from inside BlokDust (later; Windows waits for signing).
- Telling users of builds released before this change.
- iOS: the App Store updates it.

## Acceptance
- `pnpm test:sharing --only releases-latest` (and `--base`) pass.
- `pnpm test:ui-regressions --only plugin-update-notice,plugin-update-about` pass.
- The owner has seen the line in a real DAW and the standalone app with a newer release answered.
