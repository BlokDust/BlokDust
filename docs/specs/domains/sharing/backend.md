---
id: SPEC-SHARING-BACKEND
title: Sharing backend, embeds and sample references
status: active
domain: sharing
adrs: [SHARING-0001, SHARING-0002, SHARING-0004, DATA-0005, SHARING-0008]
updated: 2026-11-26
---
# Sharing backend, embeds and sample references

## Purpose
Saving and sharing patches the way v1 did (short `?c=<id>` links, SAVE over the same link and SAVE AS a new one) on
Cloudflare (SHARING-0001). Shared patches play where they are posted (SHARING-0002), and samples travel as
references, never as audio (DATA-0005).

## Requirements
**Storage and API**
- **R1.** A share id is a short base62 string that MUST NOT start with `p`: `?c=p…` is a self-contained patch
  link (SPEC-PATCH-FORMAT-V2 R5b). Both kinds MUST open.
- **R2.** Each id has revisions; a link opens the latest.
- **R3.** A new link (the first SAVE, or SAVE AS: v1 SAVE_AS) MUST create a new id and return a secret edit token.
  Only the token's SHA-256 is stored. `parent` records the patch it came from (a remix).
- **R4.** SAVE over a link (v1 SAVE) MUST present the edit token and adds a revision under the same id. Deleting needs
  the token too and removes every revision. Without the token it is refused, unless the request is signed in to the
  account that owns the patch (SPEC-SHARING-ACCOUNTS R9).
- **R4b.** *(owner)* A deleted patch's id stays taken and answers *gone*, which differs from *never a patch*. A link that opens no
  patch starts a blank stage, leaves the address bar, keeps this browser's autosave, and v1's message bar says why:
  deleted ("This patch has been deleted."), never a patch or a malformed link ("This link doesn't lead to a patch.
  Check it was copied in full."), or no server ("This patch couldn't be loaded. Check your connection and try
  again."). OPEN and GALLERY's OPEN and INSERT say the same, and a deleted patch's row leaves the list.
- **R5.** Every save (R3, R4) MUST carry a Turnstile token that Cloudflare's siteverify accepts. Without a configured
  secret, saving is refused (it fails closed).
- **R5a.** Saves and Freesound lookups are rate limited per IP (Workers rate limiting), keeping the one shared
  Freesound key within its daily quota.
- **R6.** A patch MUST be a v2 patch within the size limit (SPEC-PATCH-FORMAT-V2 R6); titles and the optional PNG
  thumbnail are size-limited too.
- **R7.** The client keeps edit tokens in localStorage, keyed by id (v1 `App.SessionId`). SAVE goes over a link only
  when this browser holds its token or the account owns it; otherwise it makes a new link. A saved link goes into the
  address bar (v1 AddressBarManager). Unsaved edits to your own link survive a reload. If
  the backend is unavailable, sharing falls back to a `?c=p…` link.

**Freesound**
- **R8.** The Worker proxies Freesound search and sound lookups with the key as a secret. They return only sounds within
  v1's SoundCloud length limit, under CC0, CC-BY or CC-BY-NC, and results are cached. Audio is never
  proxied or stored: the browser fetches previews from Freesound's CDN.

**Pages, previews and embeds**
- **R9.** `/` with `?c=<id>` and `/embed/<id>` MUST serve the app with Open Graph tags (title, description, url, a
  PNG `og:image` saved with that revision), `twitter:card=player` with `twitter:player`, and an oEmbed
  discovery link. Every absolute URL comes from `PUBLIC_BASE_URL` (SHARING-0004).
  - `og:title` is the patch title alone (`og:site_name` already says BlokDust 2); `og:description` says what
    BlokDust is: "Build instruments, create sounds and make self-playing musical worlds by connecting blocks.
    Available on the web, standalone and as VST3, AU and AUv3 plugins."
  - The image is the share card the app draws when saving: the stage cropped around its blocks, with the title (and
    "— by <handle>") bottom left and a dimmed "BLOKDUST" bottom right, in v1's Dosis and the
    theme's text colour. Untitled patches show the mark alone.
- **R9a.** The site's name is **BlokDust 2** (`og:site_name`, oEmbed `provider_name`, page titles), to tell it apart
  from v1's old domain. `/` and `/index.html` without a patch are titled "BlokDust 2 | Build instruments and
  self-playing music" and MUST carry `<link rel="canonical">` to the site root, the R9 description, the guide's
  default card as `og:image` with `twitter:card=summary_large_image`. Without
  JavaScript the page says what BlokDust is and links to the guide, Blocks and Downloads, so search engines reach the
  guide from the home page (SPEC-SHARING-BLOKDUST-GLOSSARY R4).
- **R10.** `/oembed?url=<share or embed URL>` MUST return oEmbed 1.0 `rich` JSON: an iframe to `/embed/<id>`, scaled down to
  fit `maxwidth` and `maxheight`, plus the thumbnail. Other hosts, unknown ids and other formats are refused.
- **R11.** `/embed/<id>` is the player:
  - the stage without v1's menus, and no autosave;
  - one tap starts audio;
  - blocks move and open panels, but none are added or deleted;
  - an "Open in BlokDust" share page link;
  - *(owner)* once playing, pause (or Space) turns the power off under that tap, which turns it back on;
  - it can be framed by any site. The app itself is SAMEORIGIN.

**Sample references** (client, DATA-0005)
- **R12.** Sampler blocks (Sample, Granular, Convolver) keep `track` as a reference key, `freesound:<id>` or
  `file:<name>`. The patch's `refs` map holds the metadata for each key:
  - Freesound: name, user, licence and preview URL;
  - a file: name, byte size, duration and a SHA-256 fingerprint of its start and end.
- **R13.** On load, a `freesound` reference is fetched and decoded from its preview URL, and looked up through R8 if
  that fails.
  - A `file` reference loads from a File System Access handle kept in IndexedDB (Chromium), keyed by fingerprint,
    when permission is still granted. Otherwise the block is "sample missing", shown in its options panel. Choosing a
    file or a Freesound sound fixes it.
  - A file whose fingerprint differs from the reference is accepted, and its reference is updated.
- **R14.** SAVE / SHARE warns when the patch is not portable (it has `file` samples or a Recorder), as v1 warned
  about Recorders.
- **R15.** The sample panel is v1's SoundcloudPanel, ported verbatim and searching Freesound: random first search,
  v1's pages, search box, randomise, close. A "your file" button opens the file picker, and audio files dropped on a
  sampler block load into it. The options panel credits a Freesound sound ("By <user>"), and its reference keeps the
  licence and URL.

- **R16.** While a sampler's audio downloads or decodes, v1's loading animation (AnimationsLayer: a spinning diamond
  in a bubble beside the block) shows. The previous sound keeps playing until the new one is ready. The Convolver uses
  only the start of an impulse response, so it requests just that part of a Freesound preview (an HTTP Range).
  Audio is fetched by the browser and kept in memory only; it never passes through or onto our servers.
- **R17.** A newly loaded sample resets its region as v1's Sample.SetBuffers does, and the region is saved in the patch and sent to the engine, so looping plays what the panel
  shows. Reverse flips the waveform at once and mirrors the start, end and loop points (owner request; v1 kept the
  numbers, which selected different audio). The engine restarts sounding voices on reverse, as v1's
  RetriggerActiveVoices did.

**Quick save** (client)
- **R18.** Cmd/Ctrl+S saves the patch over this device's own link (R7, or the account's): the same id and title, the
  gallery left as it is, no video and no panel. v1's message bar (MessagePanel) then says SAVED; with nothing changed
  it says SAVED without sending anything. A failed save says v1's "Save failed, please try again." and changes nothing
  (never a `?c=p…` link). With no link of its own (never saved, someone else's patch), and in the standalone app,
  Cmd/Ctrl+S opens Patches › SAVE. In a DAW the key is left to the DAW. It never opens the browser's "Save page".
- **R19.** On the stage, top left (where another person's patch shows "TITLE BY @NAME"), your own saved patch shows
  its title. Changed since it was saved, it reads `TITLE  ·  UNSAVED` (UNSAVED dimmed). Under the mouse UNSAVED reads
  SAVE, underlined like the corner's other links; pressing it does R18. While saving it reads SAVING.
- **R20.** Unsaved edits to your own link come back after a reload (R7) and show as UNSAVED. Nothing saves on its own.

## Scenarios
- **S1.** Given a patch, when its creator saves it and someone else opens the link in a fresh
  browser, then they get the same blocks and an identical offline render hash (R2, R3).
- **S2.** Given a saved link, when its creator changes a slider and presses SAVE, then the same link shows the
  change. When they press SAVE AS, they get a new id whose parent is the old one (R3, R4, R7).
- **S3.** Given a share link, when it is pasted into a site that supports oEmbed, then the site embeds `/embed/<id>`,
  which plays after one tap (R9–R11).
- **S4.** Given a patch with a Freesound sample, when it is shared, then the recipient's Sample loads the same sound
  and renders identically. Given a local file instead, the recipient sees "sample missing" (R12–R14).

## v1 reference
v1 `SaveCommandHandler`, `SaveAsCommandHandler`, `SharePanel`, `AddressBarManager`, `SoundcloudPanel` and
`SoundCloudAPI` (its length limit). Deviations: each save is a revision, not an overwrite in place (owner); Freesound
replaces SoundCloud; embeds and oEmbed are new (SHARING-0002).

## Verification
`pnpm test:sharing` (local Worker, test Turnstile key, Freesound and siteverify mocks), `pnpm test:ui-regressions`,
engine tests and `pnpm bd ui diff` cite these IDs. `pnpm bd server smoke --env staging` runs the sharing suite on the
deployed Worker with real Turnstile and Freesound.
