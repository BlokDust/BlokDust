---
id: CHG-0050
title: Tab name readable over its tab
status: proposed
date: 2026-11-29
specs: [SPEC-VISUAL-V1-PARITY]
adrs: []
---
# CHG-0050: Tab name readable over its tab

## Why

A selected tab fills with its menu colour and v1 draws the name over it in the theme's text colour. In IKKO the fifth settings tab (ACCOUNT, or SIGN IN) is the text's own dark grey (contrast 1.0), so its name vanishes once picked, and DOWNLOAD's blue is 1.6. Ten of the thirteen themes have at least one such tab across the settings tabs, the header's block categories and the Patches tabs. v1 had the same bug. It is the tab version of CHG-0049's slider value.

## What changes

- A selected tab's name follows SPEC-VISUAL-V1-PARITY R24's rule (R25): where the name is over the tab's colour, and the text colour contrasts less than 2:1 with it while the panel's colour (palette 2) contrasts more, that part is drawn in the panel's colour. While the tab fills or empties, only the part over the fill changes. Every other tab looks as in v1 (owner, 2026-11-29).
- CHG-0049's helper becomes `web/src/v1ui/textOverBar.ts` (`App.TextOverBar`), used by the slider value, v1 `MenuCategory` (settings tabs and the header's categories, one port-ui rewrite) and the Patches tabs (`patches/frame.ts`). Nothing in `ported/` is hand-edited.

Tabs that change (text colour vs tab colour, under 2:1):

| Theme | Settings | Header | Patches |
| --- | --- | --- | --- |
| MODE STEREO | ABOUT, ACCOUNT | POWER | GALLERY |
| PENCIL CONTROL | ABOUT, ACCOUNT | POWER | GALLERY |
| FJORD | FEEDBACK | EFFECT | OPEN |
| CONSOLE | FEEDBACK, ACCOUNT | EFFECT | OPEN |
| KORAL | ACCOUNT | | |
| SEA CUCUMBER | ABOUT, ACCOUNT | POWER | GALLERY |
| ASH PEAK | SETTINGS | SOURCE | SAVE / SHARE |
| VOLCANOLOGIST | SETTINGS, DOWNLOAD, ACCOUNT | SOURCE, INTERACTION | SAVE / SHARE |
| IKKO | DOWNLOAD, ACCOUNT | INTERACTION | |

FRIENDS, RIKI, ARROW MOUNTAIN and LUCKY SIGN are unchanged.

## Out of scope

Buttons that put text-coloured words on a menu colour (the guide button, DOWNLOAD's platform buttons, Patches and account buttons) are not tabs and are unchanged here.

## Acceptance

- `pnpm web:build && pnpm test:ui-regressions --only tab-text-readable-on-tab` passes: IKKO's ACCOUNT (SIGN IN) and DOWNLOAD settings tabs, IKKO's INTERACTION header category and ASH PEAK's SAVE / SHARE Patches tab show their names in the panel's colour; FJORD's SETTINGS tab keeps the text colour. It failed before the fix (no panel-coloured name pixels on the four tabs).
- `pnpm test:ui-regressions --only slider-value-readable-on-bar` still passes.

## Risks and unknowns

The default theme (MODE STEREO) changes: ABOUT, ACCOUNT, POWER and GALLERY show a dark name when selected instead of cream. The 2:1 threshold is `MIN_CONTRAST`, shared with the slider value.
