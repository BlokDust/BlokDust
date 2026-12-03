// Cloudflare Access's token on /admin/* (SPEC-SHARING-USAGE-ANALYTICS R10): RS256 against the
// team's published keys, issuer, audience and expiry.
import type { Env } from './env.ts';
import { HttpError } from './http.ts';

let certs: { at: number; team: string; keys: (JsonWebKey & { kid?: string })[] } | null = null;
async function accessKeys(
  team: string,
  refresh = false,
): Promise<(JsonWebKey & { kid?: string })[]> {
  if (!refresh && certs?.team === team && Date.now() - certs.at < 3600_000) return certs.keys;
  const response = await fetch(`${team}/cdn-cgi/access/certs`);
  if (!response.ok) throw new HttpError(503, 'access keys unavailable');
  certs = {
    at: Date.now(),
    team,
    keys: (await response.json<{ keys?: (JsonWebKey & { kid?: string })[] }>()).keys ?? [],
  };
  return certs.keys;
}
const b64url = (text: string) =>
  Uint8Array.from(
    atob(text.replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((text.length + 3) % 4)),
    (char) => char.charCodeAt(0),
  );

export async function verifyAccess(env: Env, req: Request): Promise<boolean> {
  const team = (env.ACCESS_TEAM_DOMAIN ?? '').trim().replace(/\/+$/, ''),
    aud = (env.ACCESS_AUD ?? '').trim();
  // https only; plain http only for a loopback address (the local tests' stand-in for Access).
  if (
    !team ||
    !aud ||
    !(team.startsWith('https://') || /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?$/.test(team))
  )
    return false;
  const token = req.headers.get('cf-access-jwt-assertion') ?? '';
  const [headerPart, payloadPart, signature] = token.split('.');
  if (!headerPart || !payloadPart || !signature) return false;
  try {
    const header = JSON.parse(new TextDecoder().decode(b64url(headerPart))) as {
      alg?: string;
      kid?: string;
    };
    const payload = JSON.parse(new TextDecoder().decode(b64url(payloadPart))) as {
      aud?: string | string[];
      iss?: string;
      exp?: number;
      nbf?: number;
    };
    if (header.alg !== 'RS256') return false;
    const now = Date.now() / 1000;
    if (
      payload.iss !== team ||
      typeof payload.exp !== 'number' ||
      payload.exp < now ||
      (payload.nbf ?? 0) > now + 60
    )
      return false;
    if (!(Array.isArray(payload.aud) ? payload.aud : [payload.aud]).includes(aud)) return false;
    let jwk = (await accessKeys(team)).find((k) => k.kid === header.kid);
    // keys rotate
    jwk ??= (await accessKeys(team, true)).find((k) => k.kid === header.kid);
    if (!jwk) return false;
    const key = await crypto.subtle.importKey(
      'jwk',
      jwk,
      { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
      false,
      ['verify'],
    );
    return await crypto.subtle.verify(
      'RSASSA-PKCS1-v1_5',
      key,
      b64url(signature),
      new TextEncoder().encode(`${headerPart}.${payloadPart}`),
    );
  } catch {
    return false;
  }
}
