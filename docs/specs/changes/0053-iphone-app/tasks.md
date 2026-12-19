# CHG-0053 tasks: iPhone app

Check items off as they land. Each task should be independently verifiable.

- [x] 1. Build: app and both extensions declare iPhone and iPad; iPhone orientations portrait + both landscapes.
- [x] 2. Tools: `ios test` on an iPad and an iPhone Simulator (iPhone one made if missing, screenshots per family);
      `ios device|log --iphone`; app check and archive check `iphoneAndIpad`.
- [x] 3. UI-0017: the iOS app runs on iPhone and iPad.
- [ ] 4. Simulator review of the iPhone screenshots: app portrait + landscape, Settings, Patches, an options panel, the
      tour, the AUv3 in a small host pane.
- [ ] 5. Real iPhone (`pnpm bd plugin ios device --iphone`; owner): speaker, ringer switch, headphones, landscape,
      blocks, zoom, save to Files, share link, saved patch restored all pass (2026-12-18, iPhone 16, iOS 27.2.1).
      Left: a call or alarm interrupting, sign-in.
- [ ] 6. Real iPhone hosts (owner): GarageBand instrument passes (always landscape there; several instances, no
      stutter). Left: BlokDust FX, AUM, Loopy Pro, Cubasis; memory and CPU on an older iPhone.
- [ ] 7. The test host's renders now and then hash wrong (the first golden render, the sample relink; iPad and
      iPhone; a rerun matches): find the race and make the test deterministic.
- [ ] 8. Fix what 4–6 find, each with a failing test first:
  - [x] Opening a patch while off played under POWER OFF: opening turns the power on (web and plugins).
  - [x] A new audio route (Bluetooth off) while off played under POWER OFF: a rebuilt engine keeps the switch.
  - [x] DB METER on a phone: hatching short of the taller row, bar off-centre.
  - [x] "0dB" and the EQ's frequencies were PT Sans, never loaded (a serif on iOS): a subset is bundled.
  - [x] DB METER never moved in any plugin: the processor sends its output level.
  - [x] Plugins have the TOUR row; the standalone apps have Tempo, saved in their patch.
  - [x] The standalone app's first launch offers the tour on an empty stage (the test patch is for tests only).
- [ ] 9. Docs and site name the iOS app instead of the iPad app (accounts spec, guide downloads page, SHARING-0011,
      LICENSING-0003).
- [ ] 10. App Store Connect: iPhone screenshots; owner's go, then `bd plugin ios archive --upload` with iPhone.
