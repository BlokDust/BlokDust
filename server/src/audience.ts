// Whose events a request carries (SPEC-SHARING-USAGE-ANALYTICS R13): test browsers and the owner's
// test accounts are not counted, and a session start says whether someone was signed in.
import type { Env } from './env.ts';
import { sha256Hex } from './http.ts';
import { appKeyOf, readCookie } from './auth/session.ts';

export const NO_STATS_COOKIE = 'bd_no_stats';
const HANDLE_RE = /^[a-z0-9_]{1,32}$/;
const MAX_HANDLES = 50;

/** Handles from "blokdust, @lukep luke": lower case, without "@", only well-formed ones. */
export function handleList(text: string | null | undefined): string[] {
  const handles = (text ?? '')
    .split(/[\s,]+/)
    .map((name) => name.replace(/^@/, '').toLowerCase())
    .filter((name) => HANDLE_RE.test(name));
  return [...new Set(handles)].slice(0, MAX_HANDLES);
}

export const hasNoStatsCookie = (req: Request): boolean =>
  (req.headers.get('cookie') ?? '')
    .split(';')
    .some((part) => part.trim() === `${NO_STATS_COOKIE}=1`);

export function noStatsCookie(req: Request, on: boolean): string {
  const secure = new URL(req.url).protocol === 'https:' ? '; Secure' : '';
  const maxAge = on ? 400 * 86_400 : 0;
  return `${NO_STATS_COOKIE}=${on ? '1' : ''}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${maxAge}${secure}`;
}

export interface Audience {
  counted: boolean;
  signedIn: boolean;
}

/** R13: a sign-in by one of the owner's test accounts is not counted. */
export async function isLeftOutAccount(env: Env, userId: string): Promise<boolean> {
  const leftOut = handleList(env.ANALYTICS_EXCLUDE_HANDLES);
  if (!leftOut.length) return false;
  const row = await env.DB.prepare('SELECT handle FROM users WHERE id = ?')
    .bind(userId)
    .first<{ handle: string | null }>();
  return leftOut.includes((row?.handle ?? '').toLowerCase());
}

const HANDLE_FOR_SESSION =
  'SELECT u.handle FROM sessions s JOIN users u ON u.id = s.user_id WHERE s.token_hash = ? AND s.expires > ?';
const HANDLE_FOR_KEY =
  'SELECT u.handle FROM app_keys k JOIN users u ON u.id = k.user_id WHERE k.key_hash = ? AND k.expires > ?';

export async function audienceOf(env: Env, req: Request): Promise<Audience> {
  if (hasNoStatsCookie(req)) return { counted: false, signedIn: false };
  const key = appKeyOf(req),
    token = key ?? readCookie(req, 'bd_session');
  if (!token || (!key && token.length > 64)) return { counted: true, signedIn: false };
  try {
    const row = await env.DB.prepare(key ? HANDLE_FOR_KEY : HANDLE_FOR_SESSION)
      .bind(await sha256Hex(token), Date.now())
      .first<{ handle: string | null }>();
    if (!row) return { counted: true, signedIn: false };
    const handle = (row.handle ?? '').toLowerCase();
    const excluded = !!handle && handleList(env.ANALYTICS_EXCLUDE_HANDLES).includes(handle);
    return { counted: !excluded, signedIn: true };
  } catch (failure) {
    console.error('analytics audience', failure);
    return { counted: false, signedIn: false };
  }
}
