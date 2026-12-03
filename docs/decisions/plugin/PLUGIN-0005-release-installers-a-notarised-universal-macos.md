---
id: PLUGIN-0005
title: "Release installers: a notarised universal macOS pkg and an unsigned Windows installer, from downloads.funputs.com"
status: accepted
date: 2026-11-11
domain: plugin
tags: [distribution, release-1]
supersedes: []
---
# PLUGIN-0005: Release installers: a notarised universal macOS pkg and an unsigned Windows installer, from downloads.funputs.com

## Context
Release 1 offers the plugins for download. macOS refuses plugins it can't vouch for, often without
saying why; FUNPUTS already ships notarised installers from downloads.funputs.com (R2 `funputs-releases` behind its
download-analytics Worker). Our builds had silently required the build machine's macOS (minos 26) and Apple silicon.
There is no Windows code-signing certificate.

## Decision
We will ship, per version, from `downloads.funputs.com/releases/blokdust/<version>/` (owner):
- **macOS**: `BlokDust-<version>-Mac.pkg`: the instrument as VST3, AU and Standalone, BlokDust FX as VST3 and AU,
  universal (arm64 + x86_64), macOS 11+, Developer ID signed, the package signed with Developer ID Installer,
  notarised and stapled (`bd plugin package`).
- **Windows**: `BlokDust-<version>-Windows.zip`: an **unsigned** Inno Setup installer (both VST3s to Common
  Files\VST3, the instrument's Standalone, x64) and a `README.txt` with the SmartScreen steps (`bd win package`, which
  also installs and uninstalls it silently in the VM).
- One version everywhere: the root `package.json`'s. `bd release publish` uploads new files only (a published URL never
  changes), checks each URL serves the built bytes, and writes the release list Settings › DOWNLOAD reads.

## Consequences
- The deployment target is set before `project()` (FUNPUTS' lesson), so every binary runs on macOS 11. The golden
  renders through the built VST3 are bit-identical on arm64 and under Rosetta (x86_64).
- SmartScreen warns about the Windows installer until it has a reputation; the README explains how to run it. Signing can be added later without changing anything else.
- Downloads are counted (owner): Funputs' download-analytics Worker records them as product `blokdust`
  with their version (a FUNPUTS change: an optional product folder that must name the file's product). The file
  names follow its `<PRODUCT>-<version>-Mac|Windows` pattern; it counts installers, not this zip, so Windows downloads
  go uncounted until it learns the zip (a FUNPUTS change).
- Notarisation needs the `blokdust` notarytool profile in the build machine's login keychain (docs/engineering/signing.md).

## Alternatives considered
- **GitHub Releases**: free, but the repo was private until launch.
- **A new R2 bucket served by the BlokDust Worker**: keeps projects apart, but a new resource for the same job.
- **Windows signing now** (Azure Trusted Signing): a monthly cost and days of identity checks before a quiet launch.
- **A zip of bundles** instead of installers: users would have to know where VST3s and AUs go.
