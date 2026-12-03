---
id: SPEC-SHARING-ACCOUNTS
title: Accounts
status: active
domain: sharing
adrs: [SHARING-0008, SHARING-0011, SHARING-0001, DATA-0005]
updated: 2026-12-02
---
# Accounts

## Purpose
Optional accounts (SHARING-0008), so a user's patches follow them to any device and carry their handle. Saving and
sharing work without one.

## Requirements
**Signing up and in**
- **R1.** CONTINUE WITH PASSKEY first signs in (R2). When no passkey is chosen (the browser does not say whether the
  user had none or closed the dialog) or it is not known here, it asks for a handle (R6), with BACK; CREATE WITH
  PASSKEY then makes a discoverable passkey (resident key required, user verification preferred, no attestation) after
  a Turnstile check. The account exists only once the passkey is verified, and is then signed in.
- **R1b.** A network makes at most `ACCOUNTS_PER_DAY` new accounts a UTC day (default 10: a school class shares one
  address), by any method. Over it a new passkey account is refused (429, saying why) before the device makes a
  passkey, and a new Google or Apple account comes back with `?account=limit`, which Settings › SIGN IN explains.
  Known accounts still sign in and add methods. Counts are kept under a salted daily hash of the address and deleted
  the next day.
- **R2.** A passkey signs in with no name: the device offers its passkeys for this site. The server checks the
  challenge (one use, 5 minutes), origin, RP ID and signature counter.
- **R2a.** SIGN IN WITH GOOGLE: authorisation code flow with PKCE S256 and a state check; only Google's subject id is
  kept. A new Google account makes a new BlokDust account, which then picks a handle (R6); signed in, Google is added
  to the account instead. The page to return to (Google and Apple) is a path on this site only, checked as the URL
  parser reads it (tabs and newlines dropped, `\` as `/`). Shown only when configured.
- **R2b.** SIGN IN WITH APPLE (owner): the same, without PKCE and with no scopes (no name or email), answered by
  redirect; the client secret is an ES256 JWT from the Sign in with Apple key. Only Apple's subject id is kept. Shown
  only when configured.

**Sessions**
- **R3.** A session is a 32-byte random token in an HttpOnly, SameSite=Lax cookie (`__Host-` and Secure on https);
  only its SHA-256 is stored. It lasts 30 days and slides forward once half used.
- **R4.** SIGN OUT ends this session; `POST /api/auth/logout {everywhere: true}` ends all of them (no button: owner).
- **R5.** Every cookie-authenticated request that changes something MUST carry this site's `Origin`, or gets 403.

**The account**
- **R6.** A handle is 3–20 of `a-z 0-9 _`, unique ignoring case, not reserved (admin, blokdust, …) and free of blocked
  words. The word check folds look-alike characters and refuses short roots only as whole words (grape and Scunthorpe
  pass).
- **R7.** ADD PASSKEY (ADD ANOTHER PASSKEY once there is one) adds this device's passkey to the signed-in account. No
  message: its row in SIGN-IN METHODS shows it.
- **R7a.** *(owner)* SIGN-IN METHODS lists every way into the account (Google, Apple, then each passkey with when it
  was added) and adds one: ADD GOOGLE and ADD APPLE (where offered and not yet linked) go to the provider and back
  ("Google added."); ADD PASSKEY as R7. A provider account joins only while signed in and on purpose; accounts are
  never merged by email (none are kept).
- **R7b.** A provider account already used by another BlokDust account is refused while signed in ("That Google
  account is already used by another BlokDust account…"); nothing changes and the session never switches accounts.
- **R7c.** REMOVE (beside each way in, while there is more than one) takes it off. The last way in can never be
  removed (409), even by two removals at once.
- **R8.** OPEN lists the account's patches first, newest first ("Saved …"), then this browser's own copies that
  aren't the account's (a copy remembers its link; older copies match by name).
- **R8a.** Each account patch in OPEN has a bin. Deleting asks first ("Anyone with the link will no longer be able to
  open this save. If it's published, it will also be removed from the gallery.") and really deletes it
  (SPEC-SHARING-BACKEND R4b): it leaves the gallery, its link answers 410, and a stage showing it keeps it, unlinked.
  Unpublishing is how to leave the gallery and keep the link.
- **R9.** A patch saved while signed in is the account's. Signing in claims the patches this browser holds edit tokens
  for. The account can save over its patches from any device, without the edit token.
- **R10.** DELETE ACCOUNT (asked first: "This will permanently delete your account and all patches. Shared links to
  your patches will stop working."; closing Settings cancels) deletes the account, its sign-in methods, sessions and
  patches. Their ids stay taken, so an old link never opens someone else's patch. Its likes come off the patches it
  liked. Rate limited per IP, like sign-in.
- **R11.** A patch says `mine` when the signed-in account owns it, and `by` (the owner's handle) when it has one.

**Plugins** (SHARING-0011)
- **R12.** Embeds have no account. The plugins sign in with their own key:
  - Desktop: SIGN IN WITH YOUR BROWSER shows a code `XXXX-XXXX` (no vowels, no 0/O/1/I) large, a QR code of the
    address (black on white), opens the website at it where it can, and waits (v1's spinner, BACK, OPEN BROWSER
    AGAIN). The website at `?link=CODE` asks "Sign in BlokDust on another device?" with what asks and the code,
    CANCEL · APPROVE (signed out: sign in first; the code waits 10 minutes). The plugin then takes its key once,
    polling no faster than every 5 s.
  - iPad app: SIGN IN WITH APPLE and SIGN IN WITH PASSKEY natively (the site's passkey through Associated Domains;
    Apple's code is exchanged with the app's id and a one-use nonce), answered with a key.
  - A key lasts 180 days from its last use; only its hash is kept. It reads the account and its patches, saves (no bot
    check), likes, reports, names the account and signs itself out. It can't delete the account, change sign-in
    methods, approve a device, or list or remove keys.
  - Signed in, the plugin shows the stats, ON THE WEBSITE · SIGN OUT; OPEN and SAVE use the account as on the website.
    The website's SIGN-IN METHODS lists APPS SIGNED IN, each with REMOVE.

**Panel**
- **R13.** Settings has a tab after ABOUT and DOWNLOAD (owner), SIGN IN until someone is signed in, then ACCOUNT,
  drawn only with v1 panel pieces:
  - signed out: "Sign in to keep your patches on every device.", then full-width GOOGLE, APPLE and CONTINUE WITH
    PASSKEY, in that order (owner: one passkey button);
  - naming: a small heading in the tab type with no rule and no explanation (owner: a large heading over a rule reads
    as a text field), a NAME field, the main button and BACK;
  - signed in: STATS in the tab type with no rule (the stage's corner already says who: owner), the page 35 units
    higher than the other tabs', the stats (R15, R16), SIGN-IN METHODS · SIGN OUT, "Sign-in methods: Google · Apple ·
    2 passkeys", and DELETE ACCOUNT (asked first) at the screen's bottom right, out of the way (owner).
  Signing in with a passkey closes Settings.
- **R13a.** Back from Google or Apple there is no start screen: the stage takes input at once. A new account opens
  Settings at the name step; a known one stays on the stage.
- **R14.** Signed in, the stage's top right reads "SIGNED IN AS NAME" (v1's mid type, under the panels); pressing it
  opens Settings › ACCOUNT.
- **R15.** ACCOUNT shows the account's stats, fetched with the account itself (one request):
  - PATCHES, REMIXES (its patches made from someone else's), LIKES (on its gallery patches) and PLAYS (its patches
    opened in the app, by anyone): numbers in the Settings sliders' light type over mid-type labels; past 9,999 short
    (12.3K, 1.2M);
  - FAVOURITE BLOCKS: up to six block types from its saved patches (in the most patches first, then the most uses),
    each v1's menu icon over its menu name (two lines when wider than its column), or a line saying to save a patch;
    "Most remixed: TITLE, N times" at the right when others have remixed one;
  - on a phone: two rows of four numbers, favourite blocks in two rows of three, the most remixed line under them.
  The stats never read patch JSON (each save keeps its block tally).
- **R16.** A second row: MINUTES PLAYED (HOURS PLAYED from an hour, one decimal under ten), BLOCKS ADDED, PARTICLES
  and LASER TURNS. For fun, not exact (owner: few requests matter more than accuracy), seen only by their owner:
  - counted by the website only: time while the page shows and sound runs; blocks added (what undo would remove);
    every particle the engine emits, however fired; laser turns estimated from each powered Laser's rotation;
  - unsent counts wait in localStorage (shared by tabs) and show on top of the totals; they go with every save and in
    one keepalive request when a signed-in page closes. The server clamps each request (a day of play, 10,000 blocks,
    10 million particles, a million turns);
  - `ACTIVITY_BEACON=off` (a var or secret, in case D1's free writes run short) stops the closing request; saves still
    carry the counts.

## Scenarios
- **S1.** Given a patch saved anonymously, when the user creates an account, then the patch is the account's (R1, R9).
- **S2.** Given a passkey synced to a second device, when the user signs in there, opens the patch from OPEN, changes
  it and saves, then the same link gets revision 2 (R2, R8, R9).

## Verification
`pnpm test:accounts`: R1–R16 (R1b on a second local Worker allowing 2 a day), with mocked siteverify, Google and Apple,
and Chrome's virtual passkey authenticator (copied to a second context to stand in for sync).
