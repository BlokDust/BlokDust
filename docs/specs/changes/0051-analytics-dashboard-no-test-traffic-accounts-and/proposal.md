---
id: CHG-0051
title: Analytics dashboard: no test traffic, accounts and patches, tidier tables
status: proposed
date: 2026-12-01
specs: [SPEC-SHARING-USAGE-ANALYTICS]
adrs: [SHARING-0010]
---
# CHG-0051: Analytics dashboard: no test traffic, accounts and patches, tidier tables

## Why
The production smoke test (`bd server smoke --env production`, run at every release) counts as real use: on release
days sessions rose from about 25 to 72–78 and shares from about 5 to 33–54, and its local host page shows up under
"Embedded on" (127.0.0.1). The owner's test accounts count too. The owner also wants accounts, sign-in methods, saved
patches per user and the gallery on the dashboard, signed-in versus signed-out visitors, and tidier lists (owner,
2026-12-01).

## What changes
- SPEC-SHARING-USAGE-ANALYTICS R13: a request with the cookie `bd_no_stats=1`, or signed in as a handle in
  `ANALYTICS_EXCLUDE_HANDLES`, records nothing. The sharing smoke tests set the cookie on every browser context and
  API call; the dashboard has a button that sets or clears it for the owner's browser. `session_start` carries
  `signed_in` (blob10), set by the Worker from the session cookie.
- R14: the dashboard shows accounts, sign-in methods (Google, Apple, passkey), saved patches, updates, remixes,
  gallery posts and likes, and per-user saves, from D1, leaving out the handles in the setting or the page's filter.
- R11: lists show their top 10 and a "Show all N" button. The daily visitor and plugin charts are removed. Referrers
  include "(direct / none)"; OAuth returns are labelled.
- New events: `sign_in` (R6, the Worker, website only: method, new or existing account) and
  `download_clicked` (the DOWNLOAD tab's buttons, by platform). The dashboard shows them and time on page from
  `session_summary` (median, middle half, top tenth); the privacy note lists all three.
- `admin.ts` split into `adminAccess.ts` (Access token), `adminPage.ts` (the page) and `accountStats.ts` (D1).

## Out of scope
Removing test traffic already recorded (Analytics Engine rows can't be deleted or attributed). Per-user filtering of
usage events (they carry no user, R1).

## Acceptance
- `pnpm web:build && pnpm test:analytics`: all checks pass, including R13 (cookie and left-out handle record nothing;
  another signed-in account is counted), R14 (setting and filter leave out handles; methods counted) and R11 (top 10,
  "Show all 12", no charts), a download press sent by platform, and the new sections drawn.
- `pnpm test:accounts`: sign-in still works with `sign_in` recorded (after the response).
- R13 also: a left-out plugin key records nothing; turning usage stats off sets `bd_no_stats=1` in the browser, so
  the Worker's own events (shares, searches, sign-ins) skip it. iPad sign-ins are not recorded: the app's switch
  can't be seen by the Worker.
- After the next production deploy and smoke run, `pnpm bd analytics --env production --days 1` shows no
  127.0.0.1 embed host and no jump in sessions or shares.
