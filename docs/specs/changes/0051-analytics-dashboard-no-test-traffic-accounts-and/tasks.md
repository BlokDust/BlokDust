# CHG-0051 tasks: Analytics dashboard: no test traffic, accounts and patches, tidier tables

- [x] 1. Worker drops events from `bd_no_stats=1` and left-out handles; `session_start` gets `signed_in` (R13).
- [x] 2. Smoke tests set the cookie on browser contexts and API calls.
- [x] 3. Dashboard: accounts and patches from D1 with the handle filter (R14); "count this browser" button.
- [x] 4. Dashboard: top 10 + Show all, charts removed, direct referrers (R11).
- [x] 5. `pnpm test:analytics` passes.
- [x] 6. `sign_in` (Worker) and `download_clicked` events; dashboard: time on page, sign-ins, download presses;
  privacy note updated.
- [ ] 7. Owner: set `BLOKDUST_PRODUCTION_ANALYTICS_EXCLUDE_HANDLES` (done locally), deploy, press "stop counting it" on
  each of the owner's browsers.
