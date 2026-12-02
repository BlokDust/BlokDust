---
id: SPEC-SHARING-USAGE-ANALYTICS
title: Usage analytics
status: active
domain: sharing
adrs: [SHARING-0010]
updated: 2026-11-16
---
# Usage analytics

## Purpose
What BlokDust records about how it is used, how, and how the user turns it off: anonymous product events from the
website, embeds and plugins into Workers Analytics Engine, error reports from the website into Sentry, and the private
dashboard that reads them. It matters because it must answer the owner's questions without a cookie banner, without
identifying anyone, and without endangering the shared Cloudflare account.

## Requirements
- **R1.** Nothing MUST identify a person: no cookies, no stored ids on the web, no raw IP, user agent, patch content,
  search text, file or sample names, share ids or titles in any event.
- **R2.** Only the events and properties in `server/src/events.ts` MAY be recorded. Block additions SHOULD be summed
  per block type and sent in batches or when the page hides, so a session sends few events. The OS and browser MUST be reduced to a coarse name by the Worker.
- **R2a.** Each event is one Analytics Engine data point whose columns MUST NOT move once released: stored data and
  the dashboard's queries read them by position. New properties take new columns.
- **R3.** `POST /api/events` MUST accept a batch `{surface, v, w?, install?, os?, events[]}` only if the surface is
  listed, the version is a short token, and the batch is small; otherwise it is refused. Unknown events and server-only events MUST be dropped, string properties MUST match their list, token
  or domain rule (else stored empty), numbers MUST be finite and clamped. It MUST be rate-limited per IP.
- **R4.** Web visitors MUST be counted by a hash of a daily random salt, the IP and the user agent. The salt MUST be
  shared by all isolates on a day (D1) and earlier days' salts MUST be deleted.
- **R5.** The Worker MUST tell each page the share of sessions that send events (`ANALYTICS_RATE`). At zero nothing MUST
  be sent or recorded (kill switch). A sampled session's events MUST carry its weight, the inverse of the rate.
  Production MUST default to zero.
- **R6.** The Worker MUST record shares (`patch_shared`), Freesound searches and Freesound errors itself, without
  changing the responses; a client MUST NOT be able to send these events. It MUST record each finished sign-in
  on the website (`sign_in`: method, new or existing account), never which account.
- **R7.** Settings › About MUST show a small switch, "Anonymous usage stats: on/off", beside the version number. On
  the website it turns events and error reports off in that browser (remembered); a browser sending Global Privacy
  Control MUST be treated as off. In a plugin it MUST set the install's choice (all projects on that computer), and
  the page MUST read it from the plugin when it starts and each time it comes back into focus, so a change made in
  another BlokDust (another DAW; on iPad the app and the hosts) shows; no timers.
- **R8.** A plugin MUST send at most one `plugin_active` event a day per install, when its window opens, never on the
  audio thread, with: format, instrument or FX, DAW name and version, OS, CPU architecture, BlokDust version and a
  random install id (stored by the Worker only as a hash). It MUST NOT send when the user has turned it off (and
  turning it off MUST forget the install id), under validators and test hosts (an environment
  switch) or for formats
  other than VST3, AU, AUv3 and the standalone app, nor from the iPad Simulator. On iPad the app and both AUv3
  extensions MUST share one switch and one install id (a settings file in the App Group), so the About switch in any
  of them covers the iPad. The event MUST go to the server the plugin's page uses (review builds: staging; installers:
  the live site; an https `/api/events` URL, else the live site). The Worker MUST accept plugin events only from a
  plugin surface with a well-formed install id. The reply MUST be ignored beyond its status.
- **R9.** The website MUST load Sentry only when the Worker names a DSN and usage stats are on, with errors only (no
  tracing, no replay, no breadcrumbs), no user, cookie, header, body or query-string collection (`dataCollection`), IP
  storage off in the project, query strings removed from URLs and file names and share ids removed from messages.
  Plugins MUST NOT install a crash handler.
- **R10.** The dashboard (`/admin/analytics`) MUST not exist unless Cloudflare Access is configured for it (or, in
  local tests only, a test switch), and MUST refuse a request without a valid Access token (the team's keys, issuer,
  audience, expiry). It MUST run only fixed queries; only a bounded day count and the left-out handles (R14, as bound parameters) vary. The query token MUST stay on the server.
- **R11.** The dashboard MUST show client-sent values as text only and send a CSP that allows only its own (nonce)
  script and style, no framing. Long lists show their top rows and a button for the rest. It MUST show time on page
  (from `session_summary`: median and spread), sign-ins by method and download-button presses.
- **R12.** A privacy note (`/privacy/`, a page of the BlokDust guide; `/privacy` and `/privacy.html` redirect to it)
  MUST describe what is recorded, why, for how long, Sentry as a processor, and how to turn it off, and be live, and
  linked from the About footer, before production's rate is above zero (owner). Until then the footer has no link.

- **R13.** Test traffic MUST NOT be counted: a request carrying the no-stats cookie, or signed in as an account whose
  handle is in `ANALYTICS_EXCLUDE_HANDLES` (by session cookie or plugin key; a failed lookup counts as excluded),
  MUST record nothing, neither client batches nor the Worker's own events.
  Tests against a deployed Worker MUST send the cookie; the dashboard MUST let the owner set and clear it for their
  browser. `session_start`'s `signed_in` MUST be set by the Worker from the session cookie, whatever the client sends. A
  website with usage stats off (R7, GPC included) MUST set the cookie itself, so the Worker's own events skip it too,
  and clear it when they are on again.
- **R14.** The dashboard MUST show, from D1 for the day range: new and all accounts, accounts per sign-in method
  (Google, Apple, passkey), saved patches (all, and by signed-in users), updates, remixes, gallery posts, likes, and
  per user their saves and gallery posts. It MUST leave out the handles in `ANALYTICS_EXCLUDE_HANDLES`, or those the
  page's filter names instead, and deleted patches.

## Scenarios
- **S1.** Given a visitor on the website with usage stats on, when they start audio and add three Tone blocks, then
  the Worker records session_start, patch_opened, audio_started and one block_added {type: source.tone, count: 3}.
  (R2, R4)
- **S2.** Given a zero `ANALYTICS_RATE`, when any page loads or any batch arrives, then nothing is recorded. (R5)
- **S3.** Given a visitor presses "Anonymous usage stats: on", when they reload and play, then nothing is sent. (R7)
- **S4.** Given BlokDust FX opened in a DAW on a Mac for the first time today, then one plugin_active with the
  format, DAW, its version and the CPU is sent; opening it again that day sends nothing. (R8)
- **S5.** Given a request to /admin/analytics without Access's token, then it is refused. (R10)
- **S6.** Given the production smoke test, when it shares, embeds and searches, then nothing is recorded. (R13)

## v1 reference
v1 used Google Analytics (`App.Analytics`, removed in the port). v2 deliberately records far less and nothing personal.

## Verification
`pnpm test:analytics` and `pnpm test:ui-regressions` cite these IDs; `pnpm bd plugin test` checks the plugins send
nothing under the tool. Sending from a plugin to a local Worker, and Sentry with a staging DSN, are checked by hand.
