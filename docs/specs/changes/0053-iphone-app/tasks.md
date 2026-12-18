# CHG-0053 tasks: iPhone app

Check items off as they land. Each task should be independently verifiable.

- [x] 1. Build: app and both extensions declare iPhone and iPad; iPhone orientations portrait + both landscapes.
- [x] 2. Tools: `ios test` on an iPad and an iPhone Simulator (iPhone one made if missing, screenshots per family);
      `ios device|log --iphone`; app check and archive check `iphoneAndIpad`.
- [x] 3. UI-0017 replaces UI-0004.
- [ ] 4. Simulator review of the iPhone screenshots: app portrait + landscape, Settings, Patches, an options panel, the
      tour, the AUv3 in a small host pane.
- [ ] 5. Real iPhone (`pnpm bd plugin ios device --iphone`; owner): speaker and headphones, ringer switch, a call or
      alarm interrupting, saved patch restored, Files open/save, sign-in.
- [ ] 6. Real iPhone hosts (owner): GarageBand, AUM, Loopy Pro, Cubasis; instrument and FX, portrait and landscape,
      several instances; memory and CPU on an older iPhone.
- [ ] 7. The test host's first golden render now and then hashes wrong (iPad and iPhone; a rerun matches): find the
      race and make the test deterministic.
- [ ] 8. Fix what 4–6 find, each with a failing test first.
- [ ] 9. Docs and site name the iOS app instead of the iPad app (accounts spec, guide downloads page, SHARING-0011,
      LICENSING-0003).
- [ ] 10. App Store Connect: iPhone screenshots; owner's go, then `bd plugin ios archive --upload` with iPhone.
