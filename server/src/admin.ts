// Analytics dashboard (SPEC-SHARING-USAGE-ANALYTICS R10, R11, R13, R14) behind Cloudflare Access;
// the Worker checks Access's token too. Unconfigured: 404, except local tests (ADMIN_LOCAL=1).
import type { Env } from './env.ts';
import { HttpError, json } from './http.ts';
import { runQueries, sqlUrl } from './analyticsQueries.ts';
import { accountStats } from './accountStats.ts';
import { handleList, hasNoStatsCookie, noStatsCookie } from './audience.ts';
import { verifyAccess } from './adminAccess.ts';
import { DASHBOARD } from './adminPage.ts';

const allowed = async (env: Env, req: Request) =>
  env.ADMIN_LOCAL === '1' || (await verifyAccess(env, req));
const configured = (env: Env) =>
  env.ADMIN_LOCAL === '1' || (!!env.ACCESS_TEAM_DOMAIN && !!env.ACCESS_AUD);
const NO_STORE = { 'cache-control': 'no-store', 'x-robots-tag': 'noindex' };

async function data(env: Env, req: Request): Promise<Response> {
  const params = new URL(req.url).searchParams;
  const days = Math.max(1, Math.min(90, Math.floor(Number(params.get('days') ?? 7) || 7)));
  const leftOut = handleList(params.get('exclude') ?? env.ANALYTICS_EXCLUDE_HANDLES);
  const common = {
    days,
    exclude: leftOut,
    counted: !hasNoStatsCookie(req),
    accounts: await accountStats(env, days, leftOut),
  };
  const account = (env.CF_ACCOUNT_ID ?? '').trim(),
    token = (env.CF_ANALYTICS_TOKEN ?? '').trim(),
    dataset = (env.ANALYTICS_DATASET ?? '').trim();
  if (!token || !dataset || (!account && !env.ANALYTICS_SQL_URL))
    return json({ configured: false, ...common }, 200, NO_STORE);
  const results = await runQueries(
    { url: env.ANALYTICS_SQL_URL || sqlUrl(account), token },
    dataset,
    days,
  );
  return json(
    { configured: true, rate: env.ANALYTICS_RATE ?? '0', ...common, results },
    200,
    NO_STORE,
  );
}

/** R13: this browser's events counted or not (the bd_no_stats cookie). */
async function counting(req: Request): Promise<Response> {
  const sent = (await req.json().catch(() => null)) as { counted?: unknown } | null;
  if (typeof sent?.counted !== 'boolean') throw new HttpError(400, 'counted: true or false');
  return json({ counted: sent.counted }, 200, {
    ...NO_STORE,
    'set-cookie': noStatsCookie(req, !sent.counted),
  });
}

function page(): Response {
  const nonce = btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(16))));
  return new Response(DASHBOARD.replaceAll('__NONCE__', nonce), {
    headers: {
      'content-type': 'text/html; charset=utf-8',
      ...NO_STORE,
      'x-frame-options': 'DENY',
      'referrer-policy': 'no-referrer',
      // R11: only our own script and data; nothing user-sent can run.
      'content-security-policy': `default-src 'none'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`,
    },
  });
}

/** /admin/analytics, its data, and POST /admin/analytics/counting. */
export async function admin(env: Env, req: Request, path: string): Promise<Response> {
  if (!configured(env)) return new Response('Not found', { status: 404 });
  if (!(await allowed(env, req))) return new Response('Forbidden', { status: 403 });
  if (path === '/admin/analytics/counting') {
    if (req.method !== 'POST') throw new HttpError(405, 'method not allowed');
    return counting(req);
  }
  if (req.method !== 'GET') throw new HttpError(405, 'method not allowed');
  if (path === '/admin/analytics/data') return data(env, req);
  if (path === '/admin/analytics' || path === '/admin/analytics/') return page();
  return new Response('Not found', { status: 404 });
}
