---
id: SHARING-0008
title: Optional accounts with passkeys, Google and Apple, sessions in D1
status: accepted
date: 2026-11-15
domain: sharing
tags: [sharing, accounts, security, cost]
supersedes: [SCOPE-0003]
---
# SHARING-0008: Optional accounts with passkeys, Google and Apple, sessions in D1

## Context
The owner wants optional logins: a user's saves follow them to any device, a handle shows on what they
publish (the gallery), and the owner gains hands-on authentication experience. SHARING-0001 makes saving anonymous
with an edit token kept in the browser. Constraints: the Cloudflare free tier, no passwords to store, only trusted and well maintained libraries, and AGPL-compatible licences.

## Decision
- **Accounts are optional.** Saving and sharing without signing in work as before.
- **No passwords and no email addresses.** Users sign in with:
  - a **passkey** (WebAuthn), using `@simplewebauthn/server` and `@simplewebauthn/browser` (MIT, widely used). The
    credentials are discoverable, so signing in needs no name. New accounts pass the Turnstile bot check.
  - **Google** (OpenID Connect authorisation code flow with PKCE), using `arctic` (MIT) with Google's endpoints.
    Only Google's stable subject id is kept. The ID token comes straight from Google's token endpoint over TLS, so the
    Worker checks its issuer, audience and expiry but not its signature (OIDC Core 3.1.3.7).
  - **Apple** (Sign in with Apple, authorisation code flow), alongside Google: no scopes, so no name or email, and
    Apple answers by redirect. The client secret is an ES256 JWT signed with the Sign in with Apple key (a Worker
    secret). Only Apple's stable subject id and refresh token are kept, the token (useless without our key) to
    revoke our access once Apple is removed or the account goes, as App Review requires. The iPad app needs it too (App Store rules), and signs in with
    Apple natively (SHARING-0012).
  - One account can have any of them: Google, Apple and passkeys are added to (or removed from) the same account,
    never the last one.
- **Sessions are server-side.**
  - The token is random, in an HttpOnly, SameSite=Lax cookie, with `__Host-` and Secure on https. D1 keeps only its
    hash.
  - A session expires unless used and slides forward while it is.
  - Signing out deletes the row; signing out everywhere deletes all of the user's sessions.
- **Changes need our Origin.** Every cookie-authenticated request that changes something must carry this site's
  `Origin`, on top of SameSite (CSRF defence).
- **Handles** are short and unique, checked against a reserved list and a small word check
  (SPEC-SHARING-ACCOUNTS R6).
- **Patches** get an `owner_id`.
  - Signing in claims the patches this browser holds edit tokens for (each token's hash is checked).
  - The owner can save over their patches from any device without the token.
  - Deleting an account deletes its patches.
- **D1 limits:** patches are claimed in bounded batches, in one select and one batch, because D1 allows few
  queries and 100 bound values per request.

## Consequences
- Google and Apple need their own OAuth clients; without them only passkeys are offered.
- Personal data is minimal (a handle, provider subject ids, an Apple token, public keys). Account deletion is self-service.
- The plugins sign in with their own key, approved on the website or by Apple and passkeys on iPad (SHARING-0012).

## Alternatives considered
- **Passwords**: storage, reset flows by email, breach risk; no.
- **Magic links by email**: needs email sending and storing addresses; no.
- **Hosted auth (Clerk, Auth0)**: costs at scale, and teaches the owner less; no.
- **JWT sessions**: cannot be revoked; no.
