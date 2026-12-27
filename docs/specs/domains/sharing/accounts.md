---
id: SPEC-SHARING-ACCOUNTS
title: Accounts
status: active
domain: sharing
adrs: [SHARING-0008, SHARING-0012, SHARING-0001, DATA-0005]
updated: 2026-12-03
---
# Accounts

## Purpose
Optional accounts (SHARING-0008), so a user's patches follow them to any device and carry their handle. Saving and
sharing work without one.

## Requirements
**Signing up and in**
- **R1.** CONTINUE WITH PASSKEY first signs in (R2). When no passkey is chosen (the browser does not say whether the
  user had none or closed the dialog) or it is not known here, it asks for a handle (R6), with BACK; CREATE WITH
  PASSKEY then makes a discoverable passkey after a Turnstile check. The account exists only once the passkey is
  verified, and is then signed in.
- **R1b.** *(owner)* A network makes a limited number of new accounts a day, by any method, enough for a school class
  sharing one address. Over it, a new passkey account is refused, saying why, before the device makes a passkey, and a
  new Google or Apple account returns to Settings › SIGN IN, which explains. Known accounts still sign in and add
  methods. Counts are kept under a salted daily hash of the address and deleted the next day.
- **R2.** A passkey signs in with no name: the device offers its passkeys for this site. The server checks a one-use,
  short-lived challenge, the origin, the RP ID and the signature counter.
- **R2a.** SIGN IN WITH GOOGLE: authorisation code flow with PKCE and a state check; only Google's subject id is
  kept. A new Google account makes a new BlokDust account, which then picks a handle (R6); signed in, Google is added
  to the account instead. The page to return to (Google and Apple) is a path on this site only, checked as the URL
  parser reads it. Shown only when configured.
- **R2b.** SIGN IN WITH APPLE (owner): the same, without PKCE and asking for no name or email. Only Apple's subject id
  and the token that revokes our access (R10a) are kept. Shown only when configured.

**Sessions**
- **R3.** A session is a random token in an HttpOnly, SameSite=Lax cookie (`__Host-` and Secure on https); only its
  hash is stored. It expires unless used, and slides forward while it is.
- **R4.** SIGN OUT ends this session; the API can end all of them (no button: owner).
- **R5.** Every cookie-authenticated request that changes something MUST carry this site's `Origin`, or is refused.

**The account**
- **R6.** A handle is short, of lowercase letters, digits and `_`, unique ignoring case, not reserved (admin,
  blokdust, …) and free of blocked words. The word check folds look-alike characters and refuses short roots only as
  whole words (grape and Scunthorpe pass).
- **R7.** ADD PASSKEY (ADD ANOTHER PASSKEY once there is one) adds this device's passkey to the signed-in account. No
  message.
- **R7a.** *(owner)* SIGN-IN METHODS lists every way into the account (Google, Apple, then each passkey with when it
  was added) and adds one: ADD GOOGLE and ADD APPLE (where offered and not yet linked) go to the provider and back
  ("Google added."); ADD PASSKEY as R7. A provider account joins only while signed in and on purpose; accounts are
  never merged by email (none are kept).
- **R7b.** A provider account already used by another BlokDust account is refused while signed in ("That Google
  account is already used by another BlokDust account…"); nothing changes and the session never switches accounts.
- **R7c.** REMOVE (beside each way in, while there is more than one) takes it off. The last way in can never be
  removed, even by two removals at once.
- **R8.** OPEN lists the account's patches first, newest first ("Saved …"), then this browser's own copies that
  aren't the account's (a copy remembers its link; older copies match by name).
- **R8a.** Each account patch in OPEN has a bin. Deleting asks first, naming the link and the gallery, and really
  deletes it (SPEC-SHARING-BACKEND R4b): it leaves the gallery, its link says it is gone, and a stage showing it keeps it,
  unlinked.
- **R9.** A patch saved while signed in is the account's. Signing in claims the patches this browser holds edit tokens
  for. The account can save over its patches from any device, without the edit token.
- **R10.** DELETE ACCOUNT (asked first: "This will permanently delete your account and all patches. Shared links to
  your patches will stop working."; closing Settings or leaving the tab cancels) deletes the account, its sign-in methods, sessions and
  patches. Their ids stay taken, so an old link never opens someone else's patch. Its likes come off the patches it
  liked. Rate limited per IP, like sign-in.
- **R10a.** Deleting the account, or removing Apple from it, revokes BlokDust's access at Apple. Deletion never waits for
  Apple: failures are retried daily, a limited number of times. With no token kept, the page says how to do it by hand.
- **R10b.** Deletion empties the stage and this browser's copies of its patches (owner), in the iPad app too.
- **R11.** A patch says `mine` when the signed-in account owns it, and `by` (the owner's handle) when it has one.

**Plugins** (SHARING-0012)
- **R12.** Embeds have no account. The plugins sign in with their own key:
  - Desktop: SIGN IN WITH YOUR BROWSER shows a short code large, a QR code of the
    address, opens the website at it where it can, and waits (v1's spinner, BACK, OPEN BROWSER
    AGAIN). The website asks "Sign in BlokDust on another device?" with what asks and the code, CANCEL · APPROVE
    (signed out: sign in first; the code expires after a few minutes). The plugin then takes its key once, asking
    gently until then.
  - iPad app: SIGN IN WITH APPLE and SIGN IN WITH PASSKEY natively (the site's passkey through Associated Domains;
    Apple's code is exchanged with the app's id and a one-use nonce), answered with a key.
  - A key expires after long disuse; only its hash is kept. It reads the account and its patches, saves (no bot
    check), likes, reports, names the account and signs itself out. Only native Apple or passkey sign-in grants deletion.
    Keys cannot change sign-in methods, approve devices or manage keys.
  - Plugins show stats and SIGN OUT. iPad offers DELETE ACCOUNT (R10), opening web account settings
    for keys without deletion rights.
    The website's SIGN-IN METHODS lists APPS SIGNED IN, each with REMOVE.

**Panel**
- **R13.** Settings has a tab after ABOUT and DOWNLOAD (owner), SIGN IN until someone is signed in, then ACCOUNT,
  drawn only with v1 panel pieces:
  - signed out: "Sign in to keep your patches on every device.", then full-width GOOGLE, APPLE and CONTINUE WITH
    PASSKEY, in that order (owner: one passkey button);
  - naming: a small heading in the tab type with no rule and no explanation (owner: a large heading over a rule reads
    as a text field), a NAME field, the main button and BACK;
  - signed in: STATS in the tab type with no rule (the stage's corner already says who: owner), the page higher than
    the other tabs' (owner), the stats (R15, R16), SIGN-IN METHODS · SIGN OUT, a line counting the sign-in methods,
    and DELETE ACCOUNT (asked first) at the screen's bottom right, out of the way (owner).
  Signing in with a passkey closes Settings.
- **R13a.** Back from Google or Apple there is no start screen: the stage takes input at once. A new account opens
  Settings at the name step; a known one stays on the stage.
- **R14.** Signed in, the stage's top right reads "SIGNED IN AS NAME" (v1's mid type, under the panels); pressing it
  opens Settings › ACCOUNT.
- **R15.** ACCOUNT shows the account's stats, fetched with the account itself (one request):
  - PATCHES, REMIXES (of others' patches), LIKES (on its gallery patches) and PLAYS (its patches
    opened in the app, by anyone): numbers in the Settings sliders' light type over mid-type labels, large ones
    shortened;
  - FAVOURITE BLOCKS: the block types it uses most in its saved patches (in the most patches first, then the most
    uses), each v1's menu icon over its menu name, or a line saying to save a patch; "Most remixed: TITLE, N times"
    when others have remixed one;
  - on a phone the numbers and favourite blocks wrap into rows, the most remixed line under them.
  The stats never read patch JSON (each save keeps its block tally).
- **R16.** A second row: time played, BLOCKS ADDED, PARTICLES and LASER TURNS. For fun, not exact (owner), seen only
  by their owner:
  - counted by the website only: time while the page shows and sound runs; blocks added (what undo would remove);
    every particle the engine emits, however fired; laser turns estimated from each powered Laser's rotation;
  - unsent counts wait in localStorage (shared by tabs) and show on top of the totals; they go with every save and in
    one keepalive request when a signed-in page closes. The server clamps each request to what a day of play could
    make;
  - an operator switch stops the closing request, in case D1's free writes run short; saves still carry the counts.

## Scenarios
- **S1.** Given a patch saved anonymously, when the user creates an account, then the patch is the account's (R1, R9).
- **S2.** Given a passkey synced to a second device, when the user signs in there, opens the patch from OPEN, changes
  it and saves, then the same link gets a new revision (R2, R8, R9).

## Verification
`pnpm test:accounts`, with mocked siteverify, Google and Apple, and Chrome's virtual passkey authenticator (copied to a
second context to stand in for sync).
