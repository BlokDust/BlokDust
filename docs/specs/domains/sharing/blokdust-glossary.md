---
id: SPEC-SHARING-BLOKDUST-GLOSSARY
title: BlokDust glossary
status: active
domain: sharing
adrs: []
updated: 2026-12-18
---
# BlokDust glossary

## Requirements

- **R1.** The main website serves static, directly linkable HTML at `/guide/`, `/about/`, `/blocks/`, `/downloads/`, `/privacy/`, and the article paths. The cover’s first tile opens the V2 updates article. The Get Started article follows the original guide’s two illustrated tutorials. Keyboard Shortcuts pairs each action with its keys, shows playable notes in piano layouts and describes relevant touchscreen gestures below. Each page offers related guide links. The pages work without JavaScript. The canvas app remains the entry point at `/`.
- **R2.** Every manifest has one block article under `/blocks/`. The index and four category pages list those articles once in their Related sections. The copy lives in Markdown.
- **R3.** Pages share a mobile-first layout based on the original guide, including its tiled cover, illustrated article banners and menu drawer. Screenshots have alternative text and intrinsic dimensions. New block screenshots come from the V2 app in several of its built-in themes.
- **R4.** Each page has a unique title and description, a canonical URL, social preview metadata and a sitemap entry. Page titles end in "| BlokDust 2 Guide". `/sitemap.xml` lists the app's page (`/`) first, then every guide page; `robots.txt` names it. No page links to blokdust.com or guide.blokdust.com, which now serve spam. The footer links to BlokDust on Instagram and TikTok. The downloads page reads the published desktop installers from the app’s release manifest and shows the iPad app’s availability.
- **R5.** `/examples/` tiles the example patches in topic groups. Each page links its blocks and the next example, opens the patch from its link alone and loads the embed on request. Block pages link their examples.
- **R6.** *(owner)* Settings › ABOUT opens with a row linking to the guide's Get Started, Blocks, Examples and FAQ: left-aligned in the about text's type, equally spaced between the tabs and that text. Links underline on hover. No row where links can't open.

## Verification

`pnpm test:ui-regressions` checks R6. `pnpm site:build && pnpm test:glossary` builds the Worker’s public assets and checks the glossary’s pages, links, screenshots, metadata and layout in Chromium. Astro also checks the article list against the manifests during the build.
