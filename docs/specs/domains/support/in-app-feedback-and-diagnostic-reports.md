---
id: SPEC-SUPPORT-IN-APP-FEEDBACK-AND-DIAGNOSTIC-REPORTS
title: In-app feedback and diagnostic reports
status: active
domain: support
adrs: [SUPPORT-0001, DATA-0005]
updated: 2026-12-03
---
# In-app feedback and diagnostic reports

## Purpose
Let users send feedback, questions and bugs from the web app or plugin without leaving their patch, into a private
queue that staff review (SUPPORT-0001).

## Requirements
- **R1.** *(owner)* The General panel's second tab is FEEDBACK (CONNECT read like connecting blocks or an account),
  beside SETTINGS, ABOUT and (web) DOWNLOAD, drawn with v1's panel pieces: no second modal or page takeover.
  - At the top, choices drawn as the gallery's sorts (a word, underlined when chosen): SUGGESTION (first) · BUG ·
    REPORT A PATCH, each with its line under the row.
  - SUGGESTION and BUG: message, EMAIL (optional, one compact line, the message's text size), the SHARE PATCH AND
    DIAGNOSTICS switch (on by default; v1's OptionSwitch) and SEND. The report's kind is the choice.
  - REPORT A PATCH: the gallery patch on the stage that isn't yours, by name and maker ("Report TITLE by @NAME.", with
    no examples of what to report), a WHY (optional) field and REPORT, which reports it to the gallery
    (SPEC-SHARING-GALLERY R9); signed out, SIGN IN; with no such patch, a line saying to open it first and no fields.
  - Success says only "Message sent" (a report: "Thank you. The patch was reported."), in v1's message bar, never a
    line under the form or the API's reference. No disclosure paragraph or automatic-reporting checkbox.
  - The page slides in and out under the tabs, as the other tabs' pages do.
- **R2.** Every report includes the version, build and message. With the switch on, it also includes the sanitised
  current patch (unsaved changes included), available system details and recent diagnostics; off, client and server
  both omit all three. The switch never enables background error reporting. Attachments are rebuilt from known block
  definitions, keeping effect connection order under new block ids, and exclude audio, refs metadata, paths, custom
  identifiers, free-form string or object params, credentials, edit tokens and other saved patches. Freesound ids may
  remain; other tracks are redacted. Browser storage is never enumerated.
- **R3.** Diagnostics are a small, recent, memory-only ring of unexpected JavaScript errors, unhandled rejections and
  console errors (not ordinary logs, audio glitches or missing samples). Strings are bounded and redact URLs, local
  paths, sample file names, email addresses and recognised credentials; logged objects are never serialised. No
  redactor can promise to remove personal data from free-form errors, so collection stays narrow.
- **R4.** The form sends only when the user sends. The attachment switch is not consent for automatic reports, and a
  stored automatic-reporting preference never enables reporting without its own visible consent control. The server
  accepts automatic reports only with explicit consent sent.
- **R5.** Offline, sending says "You need to be connected to the internet to send this support query."; other
  failures say to retry. The message stays in the page on failure. Sending times out, ignores duplicate clicks and
  can be retried by hand. Nothing is queued, and a failed automatic send is silent and never reports itself.
- **R6.** `POST /api/support` writes only to the dedicated support database. Requests and attached patches are
  size-limited, validated (schema, build strings, message, email), unknown fields ignored, SQL parameterised and the
  honeypot rejected. A rate-limit binding, required, limits each source IP. No IP or user id is kept. The endpoint
  exposes no reads, listing or staff actions. Credential-free CORS lets plugin WebViews send, preflight and errors
  included.
- **R7.** A daily cleanup removes system details, diagnostics and attached patches after 90 days, and report text,
  email and triage history after 365 days (the live database; the provider's backups keep their own retention). Each
  report records a review deadline.
- **R8.** Submissions are immutable, apart from triage fields and append-only triage events (status, category,
  severity, priority, spam confidence, duplicate link, assignment, review time, version, surface, error fingerprint).
  AI suggestions stay distinguishable from human decisions; nothing is classified, discarded or answered
  automatically. Report text is untrusted and shown as plain text. Replies are by hand from a support mailbox.

## Scenarios
- **S1.** Open General › FEEDBACK and send a suggestion with an email: a private report and sanitised patch are saved,
  "Message sent" appears, and shared patch storage is unchanged (R1, R2, R6, R8).
- **S2.** Disconnect and press SEND: the message stays, reconnecting sends nothing, and retrying by hand works (R5). A
  server failure also keeps the message.
- **S3.** Turn the switch off and send: no patch, diagnostics or system details are stored. Errors then send no
  background report (R2–R4).
- **S4.** Run the cleanup on expired details and then on an expired report: details expire on their own, and deleting
  the report deletes its triage history (R7).

## v1 reference
None: feedback is new in v2; it is drawn with SettingsPanel, OptionSwitch and the Connect GUIDE button's style.

## Verification
`pnpm test:support` (real Worker and its own local D1: guards, pointer actions, failures, capture, attachments, phone
layout, the real cleanup) and `pnpm test:support:plugin`.
