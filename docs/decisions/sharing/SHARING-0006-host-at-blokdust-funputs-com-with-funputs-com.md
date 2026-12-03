---
id: SHARING-0006
title: Host at blokdust.funputs.com with funputs.com/blokdust redirecting
status: accepted
date: 2026-11-12
domain: sharing
tags: [hosting, domain, release-1]
supersedes: [SHARING-0005]
---
# SHARING-0006: Host at blokdust.funputs.com with funputs.com/blokdust redirecting

## Context
A subdomain keeps a standalone creative application apart from the Funputs
commercial product range. funputs.com/blokdust should still lead to the app; no landing page is planned there
(owner). funputs.com is a Cloudflare zone in the same account, a Custom Domain of the
`funputs-site` Worker.

## Decision
We will serve the production Worker `blokdust` at the root of **blokdust.funputs.com**, a Custom Domain created by
the production deploy (`BASE_PATH` "", `PUBLIC_BASE_URL` `https://blokdust.funputs.com`, the build served from the
asset store's root). A Worker route `funputs.com/blokdust*` sends that path to the same Worker. There, and on any host
under `LEGACY_BASE_PATH` `/blokdust`, pages answer with a **301** to the same page at the root of the public site.
The redirect is permanent, so search engines move those pages and their links to blokdust.funputs.com. The API
under `/blokdust/api/…` keeps answering in place. Staging uses the same layout at the root of its workers.dev host.

## Consequences
- No change to `funputs-site` or its domains. Browsers and search engines remember a 301, so serving anything else
  at funputs.com/blokdust later would reach people slowly.
- The production deploy owns the Custom Domain (Cloudflare manages its DNS record and certificate) and the route
  `funputs.com/blokdust*`; the production Turnstile widget lists blokdust.funputs.com.
- Production's workers.dev pages still redirect to the public site, and its API keeps answering.
- The base-path support from SHARING-0004 stays, but no deployed env uses it. The local `based` env and
  `pnpm test:sharing:base` keep it tested.
- `pnpm test:sharing` checks the legacy and canonical host redirects; `pnpm test:sharing:base` the base path.

## Alternatives considered
- **funputs.com/blokdust as the app's home**: ties the app to the Funputs storefront's URL space.
- **Redirect from `funputs-site`**: couples the two projects' deploys. With a route on this Worker,
  `funputs-site` stays untouched.
