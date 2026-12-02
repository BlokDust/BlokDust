// The dashboard page (SPEC-SHARING-USAGE-ANALYTICS R11): every value set with textContent, since
// clients send them. Long lists show their top 10 until asked for the rest.
export const DASHBOARD = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex"><title>BlokDust analytics</title>
<style nonce="__NONCE__">
:root { --bg: #1a1f21; --panel: #232a2d; --txt: #fff4d6; --dim: #a9a28f; --bar: #e8524f; --line: #39454a; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--txt); font: 14px/1.4 system-ui, -apple-system, sans-serif; }
header { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: space-between; padding: 16px; border-bottom: 1px solid var(--line); }
h1 { margin: 0; font-size: 18px; font-weight: 500; letter-spacing: .08em; }
h2 { margin: 0 0 8px; font-size: 13px; font-weight: 600; letter-spacing: .08em; text-transform: uppercase; color: var(--dim); }
.controls { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; }
main { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 16px; padding: 16px; }
section { background: var(--panel); border-radius: 6px; padding: 14px; min-width: 0; }
section.wide { grid-column: 1 / -1; }
table { width: 100%; border-collapse: collapse; }
th { text-align: right; color: var(--dim); font-weight: 500; font-size: 12px; padding: 3px 4px; }
th:first-child { text-align: left; }
td { padding: 3px 4px; border-bottom: 1px solid var(--line); vertical-align: middle; overflow-wrap: anywhere; }
td.num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; width: 1%; }
td.bar { width: 35%; }
tr.more { display: none; }
table.open tr.more { display: table-row; }
.b { height: 8px; background: var(--bar); border-radius: 2px; min-width: 1px; }
.tiles { display: flex; flex-wrap: wrap; gap: 12px; }
.tile { flex: 1 1 140px; background: var(--bg); border-radius: 4px; padding: 10px; }
.tile .v { font-size: 26px; font-variant-numeric: tabular-nums; }
.tile .l { color: var(--dim); font-size: 12px; }
#status { padding: 0 16px; }
.note, .err { color: var(--dim); font-size: 12px; }
.err { color: var(--bar); }
select, input, button { background: var(--panel); color: var(--txt); border: 1px solid var(--line); border-radius: 4px; padding: 4px 8px; font: inherit; }
input { width: 220px; max-width: 100%; }
button { cursor: pointer; }
button.toggle { margin-top: 8px; color: var(--dim); }
</style></head><body>
<header><h1>BLOKDUST ANALYTICS</h1>
<div class="controls">
<label>Last <select id="days"><option value="1">1 day</option><option value="7" selected>7 days</option><option value="30">30 days</option><option value="90">90 days</option></select></label>
<label>Leave out users <input id="exclude" placeholder="blokdust, lukep" spellcheck="false" autocomplete="off"></label>
<button id="counting" type="button" hidden></button>
</div></header>
<p class="note" id="status">Loading…</p>
<main id="main"></main>
<script nonce="__NONCE__">
const TOP = 10;
const main = document.getElementById('main'), status = document.getElementById('status');
const daysEl = document.getElementById('days'), excludeEl = document.getElementById('exclude'), countingEl = document.getElementById('counting');
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = String(text); return e; };
const num = v => Math.round(Number(v) || 0);
const fmt = v => num(v).toLocaleString();
const dur = v => { const t = num(v); return t < 60 ? t + 's' : t < 3600 ? Math.floor(t / 60) + 'm ' + (t % 60) + 's' : Math.floor(t / 3600) + 'h ' + Math.floor(t % 3600 / 60) + 'm'; };
const pct = (a, b) => b > 0 ? Math.round(100 * a / b) + '%' : '–';
function section(title, wide) { const s = el('section', wide ? 'wide' : ''); s.appendChild(el('h2', '', title)); main.appendChild(s); return s; }
function tiles(title, list) {
  const s = section(title, true), t = el('div', 'tiles');
  for (const [l, v] of list) { const d = el('div', 'tile'); d.appendChild(el('div', 'v', v)); d.appendChild(el('div', 'l', l)); t.appendChild(d); }
  s.appendChild(t);
}
function usable(s, res) {
  if (!res) { s.appendChild(el('p', 'note', 'No data.')); return false; }
  if (res.error) { s.appendChild(el('p', 'err', res.error)); return false; }
  if (!res.rows.length) { s.appendChild(el('p', 'note', 'No data yet.')); return false; }
  return true;
}
function rowsOf(s, t, count) {
  s.appendChild(t);
  if (count <= TOP) return;
  const b = el('button', 'toggle', 'Show all ' + count); b.type = 'button';
  b.addEventListener('click', () => { const open = t.classList.toggle('open'); b.textContent = open ? 'Show top ' + TOP : 'Show all ' + count; });
  s.appendChild(b);
}
function table(title, res, label, value = 'n') {
  const s = section(title);
  if (!usable(s, res)) return;
  const max = Math.max(...res.rows.map(r => Number(r[value]) || 0), 1), t = el('table');
  res.rows.forEach((r, i) => {
    const tr = el('tr', i >= TOP ? 'more' : ''), bar = el('td', 'bar'), b = el('div', 'b');
    b.style.width = (100 * (Number(r[value]) || 0) / max) + '%'; bar.appendChild(b);
    tr.appendChild(el('td', '', label(r) || '(none)')); tr.appendChild(bar); tr.appendChild(el('td', 'num', fmt(r[value])));
    t.appendChild(tr);
  });
  rowsOf(s, t, res.rows.length);
}
function grid(title, res, label, cols, wide) {
  const s = section(title, wide);
  if (!usable(s, res)) return;
  const t = el('table'), head = el('tr');
  head.appendChild(el('th', '', ''));
  for (const [name] of cols) head.appendChild(el('th', '', name));
  t.appendChild(head);
  res.rows.forEach((r, i) => {
    const tr = el('tr', i >= TOP ? 'more' : '');
    tr.appendChild(el('td', '', label(r) || '(none)'));
    for (const [, get] of cols) tr.appendChild(el('td', 'num', get(r)));
    t.appendChild(tr);
  });
  rowsOf(s, t, res.rows.length);
}
function showCounting(counted) {
  countingEl.hidden = false;
  countingEl.dataset.counted = counted ? '1' : '';
  countingEl.textContent = counted ? 'This browser is counted: stop counting it' : 'This browser is not counted: count it';
}
countingEl.addEventListener('click', async () => {
  const counted = !countingEl.dataset.counted;
  const r = await fetch(location.pathname.replace(/[/]$/, '') + '/counting', { method: 'POST', credentials: 'same-origin', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ counted }) });
  if (r.ok) showCounting(counted);
});
const SIGNED = { yes: 'Signed in', no: 'Not signed in', '': '(not recorded yet)' };
const REFERRER = { '': '(direct / none)', 'accounts.google.com': 'accounts.google.com (sign-in return)', 'appleid.apple.com': 'appleid.apple.com (sign-in return)' };
const METHOD = { google: 'Google', apple: 'Apple', passkey: 'Passkey' };
const PLATFORM = { macos: 'macOS', windows: 'Windows', ipad: 'iPad (App Store)' };
const methodsOf = r => [...String(r.providers || '').split(' ').filter(Boolean).map(m => METHOD[m] || m), ...(num(r.passkey) ? ['Passkey'] : [])].join(', ');
function accountSections(a) {
  const x = (a.accounts.rows || [])[0] || {};
  if (a.accounts.error) section('Accounts and patches', true).appendChild(el('p', 'err', a.accounts.error));
  else tiles('Accounts and patches', [
    ['New accounts', fmt(x.newAccounts)], ['All accounts', fmt(x.accounts)],
    ['Patches saved (links)', fmt(x.patchesSaved)], ['… by signed-in users', fmt(x.patchesSignedIn)],
    ['Saved again (updates)', fmt(x.patchUpdates)], ['Remixes', fmt(x.remixes)],
    ['Gallery posts', fmt(x.galleryNew)], ['In the gallery now', fmt(x.galleryTotal)], ['Likes', fmt(x.likes)]]);
  grid('Sign-in methods (accounts)', a.methods, r => METHOD[r.method] || r.method, [['new', r => fmt(r.new)], ['all', r => fmt(r.accounts)]]);
  grid('Users', a.users, r => (r.handle ? '@' + r.handle : '(no name yet)') + ' · ' + methodsOf(r),
    [['saved', r => fmt(r.saved)], ['gallery', r => fmt(r.gallery)], ['saved, all time', r => fmt(r.savedAll)], ['joined', r => new Date(num(r.created)).toISOString().slice(0, 10)]], true);
}
async function load() {
  const days = daysEl.value, params = new URLSearchParams({ days });
  if (excludeEl.dataset.edited) params.set('exclude', excludeEl.value);
  status.textContent = 'Loading…'; main.replaceChildren();
  const r = await fetch(location.pathname.replace(/[/]$/, '') + '/data?' + params, { credentials: 'same-origin' });
  if (!r.ok) { status.textContent = 'Could not load (' + r.status + ').'; return; }
  const d = await r.json();
  showCounting(d.counted);
  if (!excludeEl.dataset.edited) excludeEl.value = (d.exclude || []).join(', ');
  const left = (d.exclude || []).length ? 'Leaving out ' + d.exclude.map(h => '@' + h).join(', ') + ' (accounts and patches; their usage events are dropped as they arrive). ' : '';
  if (!d.configured) {
    status.textContent = left + 'Usage events not configured: set ANALYTICS_DATASET, CF_ACCOUNT_ID and the CF_ANALYTICS_TOKEN secret (pnpm bd server secret).';
    accountSections(d.accounts);
    return;
  }
  const q = d.results, total = e => num((q.totals.rows || []).find(x => x.event === e)?.n);
  status.textContent = left + 'Sample rate ' + d.rate + '. Usage counts are estimates (sampled, unauthenticated); raw data is kept 3 months.';
  const sessions = total('session_start');
  const visitors = (q.visitors.rows || []).reduce((a, x) => a + num(x.visitors), 0);
  const signedIn = num((q.signedIn.rows || []).find(x => x.signed_in === 'yes')?.n);
  const webLength = (q.sessionLength.rows || []).find(x => x.surface === 'web');
  tiles('Overview', [['Sessions', fmt(sessions)], ['Visitors (daily, summed)', fmt(visitors)], ['Signed-in sessions', fmt(signedIn)],
    ['Started audio', pct(total('audio_started'), sessions)], ['Patches created', fmt(total('patch_created'))],
    ['Shared', fmt(total('patch_shared'))], ['Saved (file or link)', fmt(total('patch_saved'))], ['Typical visit (median)', webLength ? dur(webLength.p50) : '–'],
    ['Download clicks', fmt(total('download_clicked'))], ['Plugin installs active', fmt(q.pluginInstalls.rows?.[0]?.installs)]]);
  accountSections(d.accounts);
  grid('Signed in or not (website)', q.signedIn, r => SIGNED[r.signed_in] ?? r.signed_in, [['sessions', r => fmt(r.n)], ['visitors', r => fmt(r.visitors)]]);
  grid('Time on page (open, not necessarily in use)', q.sessionLength, r => r.surface, [['median', r => dur(r.p50)], ['middle half', r => dur(r.p25) + '–' + dur(r.p75)], ['top tenth over', r => dur(r.p90)], ['sessions', r => fmt(r.n)]]);
  table('Sign-ins', q.signIns, r => (METHOD[r.method] || r.method) + ' · ' + (r.account === 'new' ? 'new account' : 'returning'));
  grid('Download clicks (website)', q.downloads, r => PLATFORM[r.platform] || r.platform, [['clicks', r => fmt(r.n)], ['visitors', r => fmt(r.visitors)]]);
  table('Referrers (website)', q.referrers, r => REFERRER[r.referrer] ?? r.referrer);
  table('Countries', q.countries, r => r.country);
  table('Where (web, embed…)', q.surfaces, r => r.surface);
  table('Embedded on', q.embedHosts, r => r.host);
  table('DAWs (installs)', q.daws, r => r.host + ' ' + r.version, 'installs');
  table('Plugin formats', q.pluginFormats, r => [r.format, r.kind, r.os, r.arch].join(' · '), 'installs');
  table('Blocks added', q.blocks, r => r.type);
  table('Samples loaded', q.samples, r => r.source);
  table('Patches opened from', q.opened, r => r.source);
  table('OS · browser', q.browsers, r => r.os + ' · ' + r.browser);
  table('Versions', q.versions, r => r.surface + ' ' + r.version);
  table('Problems', q.problems, r => r.event + (r.detail ? ' · ' + r.detail : '') + (num(r.code) ? ' · ' + num(r.code) : ''));
  table('Frame rate', q.perf, r => r.fps + ' fps');
  table('All events', q.totals, r => r.event);
}
const run = () => load().catch(e => { status.textContent = 'Error: ' + e; });
daysEl.addEventListener('change', run);
excludeEl.addEventListener('change', () => { excludeEl.dataset.edited = '1'; run(); });
run();
</script></body></html>`;
