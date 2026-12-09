import type { Env } from './env.ts';

export class HttpError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

export function json(body: unknown, status = 200, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', ...headers },
  });
}

export function errorResponse(failure: unknown): Response {
  if (failure instanceof HttpError) return json({ error: failure.message }, failure.status);
  console.error(failure);
  return json({ error: 'internal error' }, 500);
}

/** A path prefix without a trailing slash: "" or e.g. "/blokdust". */
export function prefix(path: string | undefined): string {
  const b = (path ?? '').trim().replace(/\/+$/, '');
  return b && !b.startsWith('/') ? `/${b}` : b;
}

/** Base path without a trailing slash: "" or "/blokdust". */
export const basePath = (env: Pick<Env, 'BASE_PATH'>) => prefix(env.BASE_PATH);

/** The web build's place in the asset store: "" or e.g. "/blokdust" (no trailing slash). */
export const assetBase = (env: Env) => prefix(env.ASSET_BASE);

/** The public URL prefix for links (SHARING-0004): PUBLIC_BASE_URL, else origin + base path. */
export function publicBase(env: Pick<Env, 'PUBLIC_BASE_URL' | 'BASE_PATH'>, req: Request): string {
  const configured = (env.PUBLIC_BASE_URL ?? '').trim().replace(/\/+$/, '');
  return configured || new URL(req.url).origin + basePath(env);
}

export const escapeHtml = (text: string) =>
  text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');

export function b64urlBytes(byteCount: number): string {
  const b = crypto.getRandomValues(new Uint8Array(byteCount));
  return btoa(String.fromCharCode(...b))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
}

export async function sha256Hex(text: string): Promise<string> {
  const bytes = new Uint8Array(
    await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)),
  );
  return [...bytes].map((x) => x.toString(16).padStart(2, '0')).join('');
}

/** Constant-time string compare (equal-length hex digests). */
export function sameDigest(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let difference = 0;
  for (let i = 0; i < a.length; i++) difference |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return difference === 0;
}

/** 429 when this client (by IP) is over a per-minute limit; no binding, no limit. */
export async function limit(
  binding: RateLimit | undefined,
  req: Request,
  what: string,
): Promise<void> {
  if (!binding) return;
  const key = `${what}:${req.headers.get('cf-connecting-ip') ?? 'local'}`;
  const { success } = await binding.limit({ key });
  if (!success) throw new HttpError(429, 'too many requests; try again in a minute');
}
