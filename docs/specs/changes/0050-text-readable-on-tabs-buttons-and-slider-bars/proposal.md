---
id: CHG-0050
title: Text readable on tabs, buttons and slider bars
status: proposed
date: 2026-11-29
specs: [SPEC-VISUAL-V1-PARITY]
adrs: []
---
# CHG-0050: Text readable on tabs, buttons and slider bars

## Why

v1 draws text in the theme's text colour on whatever colour sits under it: a selected tab's fill, a filled button, a dragged slider's bar. In IKKO the ACCOUNT tab is the text's own dark grey (contrast 1.0) and the name vanishes once picked; DOWNLOAD's blue is 1.6. Reviewing every theme (owner, 2026-11-29), Volcanologist's FEEDBACK tab and MACOS/WINDOWS buttons (3.0 and below), its POWER OFF label, Lucky Sign's ABOUT tab (2.2) and Fjord's WINDOWS button (1.7) are hard to read too. CHG-0049 fixed slider values below 2:1, which missed these.

## What changes

- One rule for text on a colour (SPEC-VISUAL-V1-PARITY R24, R25): where the theme's text colour contrasts less than 4.5:1 (WCAG AA) with the colour under it and the panel's colour (palette 2) contrasts more, the text is drawn in the panel's colour. On every current theme that is the same as "whichever of the two contrasts more". CHG-0049's slider values move from 2:1 to this threshold.
- Where it applies: selected tab names (settings tabs, the header's block categories, Patches tabs; only the part over the fill while a tab fills or empties), slider values over their bars, filled buttons (DOWNLOAD's platforms, Patches and account buttons, the feedback SEND), POWER OFF and the host hint, MAKE STAGE's lit row and the plugin's Dust menu items on hover. Everything else looks as in v1.
- `web/src/v1ui/textOverBar.ts` holds the rule: `App.TextOverBar` (text partly over a bar) and `App.TextColourOn` (text wholly on a fill). v1 code reaches them through port-ui rewrites (`MenuCategory`, `OptionSlider`); nothing in `ported/` is hand-edited.

What switches to the panel colour (menu 4 is MACOS, SAVE, SEND; menu 2 is WINDOWS, SAVE AS; red is POWER OFF):

| Theme | Settings tabs | Header | Patches tabs | Buttons | Slider values |
| --- | --- | --- | --- | --- | --- |
| MODE STEREO | SETTINGS, FEEDBACK, ABOUT, DOWNLOAD, ACCOUNT | SOURCE, EFFECT, POWER, INTERACTION | SAVE / SHARE, OPEN, GALLERY | menu 4, menu 2, red | 1, 2, 3, 4, 5 |
| PENCIL CONTROL | ABOUT, ACCOUNT | POWER | GALLERY | red | 1, 4 |
| FJORD | FEEDBACK, DOWNLOAD | EFFECT, INTERACTION | OPEN | menu 4, menu 2, red | 2, 5 |
| CONSOLE | FEEDBACK, ACCOUNT | EFFECT | OPEN | menu 2 | 3, 5 |
| FRIENDS | SETTINGS | SOURCE | SAVE / SHARE | red | 1, 3 |
| KORAL | ACCOUNT |  |  |  | 5 |
| SEA CUCUMBER | ABOUT, ACCOUNT | POWER | GALLERY |  | 4, 5 |
| RIKI | FEEDBACK, ABOUT | EFFECT, POWER | OPEN, GALLERY | menu 2, red | 4, 5 |
| ARROW MOUNTAIN |  |  |  |  | 3 |
| ASH PEAK | SETTINGS, ACCOUNT | SOURCE | SAVE / SHARE |  | 1, 4, 5 |
| VOLCANOLOGIST | SETTINGS, FEEDBACK, DOWNLOAD, ACCOUNT | SOURCE, EFFECT, INTERACTION | SAVE / SHARE, OPEN | menu 4, menu 2, red | 1, 2, 3, 5 |
| IKKO | FEEDBACK, DOWNLOAD, ACCOUNT | EFFECT, INTERACTION | OPEN | menu 4, menu 2, red | 1, 2, 5 |
| LUCKY SIGN | SETTINGS, ABOUT, ACCOUNT | SOURCE, POWER | SAVE / SHARE, GALLERY |  | 1, 2, 3, 4 |

## Out of scope

v1's old SharePanel (replaced by Patches), the Freesound result under the pointer (a v1 rewrite left for later) and icons drawn on a fill (Create New's icon) are unchanged.

## Acceptance

- `pnpm web:build && pnpm test:ui-regressions --only tab-text-readable-on-tab,button-text-readable-on-fill,slider-value-readable-on-bar` passes. The tab test: IKKO ACCOUNT (SIGN IN), DOWNLOAD and INTERACTION, ASH PEAK SAVE / SHARE, VOLCANOLOGIST FEEDBACK and LUCKY SIGN ABOUT show their names in the panel's colour; FJORD SETTINGS keeps the text colour. The button test: VOLCANOLOGIST MACOS, WINDOWS and POWER OFF and FJORD WINDOWS in the panel's colour; LUCKY SIGN MACOS in the text colour. Each failed before its fix (no panel-coloured text pixels).
- `pnpm bd ui diff` and `pnpm bd visual diff --full` pass.

## Risks and unknowns

The default theme (MODE STEREO) changes most: its cream text is under 4.5:1 on all its menu and slider colours, so every coloured tab, button and slider value there gets dark text. `MIN_CONTRAST` is the one constant if the owner wants a different threshold.
