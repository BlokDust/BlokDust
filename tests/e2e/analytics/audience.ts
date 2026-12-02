// pnpm test:analytics, CHG-0051: SPEC-SHARING-USAGE-ANALYTICS R13 (test traffic not counted),
// R14 (accounts, filter) and R11 (long lists).
import { createHash } from 'node:crypto';
import type { Browser } from 'playwright';
import type { LocalServer } from '../../../tools/server/lib.ts';

interface Data {
  exclude?: string[];
  counted?: boolean;
  accounts?: {
    users?: { rows?: { handle: string }[] };
    methods?: { rows?: { method: string; accounts: number }[] };
  };
}
type Check = (name: string, ok: boolean, detail?: unknown) => void;
const hash = (token: string) => createHash('sha256').update(token).digest('hex');
const FAR = 4_102_444_800_000;
export const LEFT_OUT_HANDLE = 'tester';

const LEFT_OUT_KEY = `bdk_${'k'.repeat(32)}`;
const send = async (base: string, cookie: string, events: unknown[], key = '') => {
  const response = await fetch(`${base}/api/events`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      cookie,
      ...(key ? { authorization: `Bearer ${key}` } : {}),
    },
    body: JSON.stringify({ surface: 'web', v: '2.1.5', events }),
  });
  return (await response.json()) as { accepted?: number; excluded?: boolean };
};

export async function audienceChecks(
  check: Check,
  browser: Browser,
  local: LocalServer,
): Promise<void> {
  const base = local.url;
  let reply = await send(base, 'bd_no_stats=1', [{ e: 'keyboard_played' }]);
  check(
    'R13 a browser marked not counted records nothing',
    reply.accepted === 0 && !!reply.excluded,
    reply,
  );

  await local.sql(
    `INSERT INTO users (id, handle, created) VALUES ('u_left', '${LEFT_OUT_HANDLE}', 0), ('u_kept', 'listener', ${Date.now()});
     INSERT INTO sessions (token_hash, user_id, created, expires) VALUES ('${hash('tok-left')}', 'u_left', 0, ${FAR}), ('${hash('tok-kept')}', 'u_kept', 0, ${FAR});
     INSERT INTO identities (provider, subject, user_id, created) VALUES ('google', 's1', 'u_kept', 0), ('google', 's3', 'u_kept', 0), ('apple', 's2', 'u_left', 0);
     INSERT INTO app_keys (id, key_hash, user_id, name, created, expires) VALUES ('k1', '${hash(LEFT_OUT_KEY)}', 'u_left', 'test', 0, ${FAR});`,
  );
  reply = await send(base, 'bd_session=tok-left', [{ e: 'keyboard_played' }]);
  check('R13 a left-out account records nothing', reply.accepted === 0, reply);
  reply = await send(base, '', [{ e: 'keyboard_played' }], LEFT_OUT_KEY);
  check(
    'R13 a left-out account signed in with a plugin key records nothing',
    reply.accepted === 0,
    reply,
  );
  reply = await send(base, 'bd_session=tok-kept', [{ e: 'session_start' }]);
  check('R13 another signed-in account is counted', reply.accepted === 1, reply);

  // R14: accounts from D1, the left-out handles from the Worker's setting or the filter
  const data = async (query = '', cookie = '') =>
    (await (
      await fetch(`${base}/admin/analytics/data?days=7${query}`, { headers: { cookie } })
    ).json()) as Data;
  let answer = await data();
  const handles = (x: Data) => (x.accounts?.users?.rows ?? []).map((row) => row.handle);
  check(
    'R14 the setting leaves out its handles',
    answer.exclude?.join() === LEFT_OUT_HANDLE && handles(answer).join() === 'listener',
    answer.exclude,
  );
  check(
    'R14 sign-in methods count accounts left in, once each',
    (answer.accounts?.methods?.rows ?? []).map((row) => `${row.method}:${row.accounts}`).join() ===
      'google:1',
    answer.accounts?.methods,
  );
  answer = await data('&exclude=');
  check('R14 an empty filter leaves out nobody', handles(answer).length === 2, handles(answer));
  answer = await data('&exclude=@Listener');
  check(
    'R14 the filter takes @names in any case',
    handles(answer).join() === LEFT_OUT_HANDLE,
    handles(answer),
  );

  const set = await fetch(`${base}/admin/analytics/counting`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ counted: false }),
  });
  check(
    'R13 the dashboard marks this browser not counted',
    set.status === 200 && (set.headers.get('set-cookie') ?? '').startsWith('bd_no_stats=1;'),
    set.headers.get('set-cookie'),
  );
  check(
    'R13 the dashboard says whether this browser counts',
    (await data('', 'bd_no_stats=1')).counted === false,
  );

  // R11: a long list shows its top 10 until asked
  const page = await (await browser.newContext()).newPage();
  await page.goto(`${base}/admin/analytics`);
  await page.waitForSelector('button.toggle', { timeout: 15000 });
  const countries = () =>
    page.evaluate(() => {
      const section = [...document.querySelectorAll('section')].find(
        (x) => x.querySelector('h2')?.textContent === 'Countries',
      );
      return {
        shown: [...(section?.querySelectorAll('tr') ?? [])].filter(
          (row) => getComputedStyle(row).display !== 'none',
        ).length,
        button: section?.querySelector('button')?.textContent ?? '',
      };
    });
  const before = await countries();
  await page.click('section:has(h2:text-is("Countries")) button.toggle');
  const after = await countries();
  check(
    'R11 long lists show 10 rows and a button for the rest',
    before.shown === 10 && before.button === 'Show all 12' && after.shown === 12,
    { before, after },
  );
  const charts = await page.evaluate(() => document.querySelectorAll('.chart').length);
  check('CHG-0051 the daily charts are gone', charts === 0, charts);
  const shown = await page.evaluate(() => document.querySelector('main')?.textContent ?? '');
  check(
    'CHG-0051 time on page, sign-ins and download clicks are shown',
    ['33sTypical visit (median)', '20m 9s', 'Google · new account', 'macOS32'].every((text) =>
      shown.includes(text),
    ),
    shown.slice(0, 600),
  );
  await page.close();
}
