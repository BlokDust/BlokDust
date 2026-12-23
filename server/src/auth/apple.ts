// Sign in with Apple (SPEC-SHARING-ACCOUNTS R2b): OIDC, no scopes (a plain GET redirect keeps the
// Lax state cookie), an ES256 JWT secret; the token from Apple over TLS (OIDC Core 3.1.3.7).
import { decodeIdToken, generateState } from 'arctic';
import { setting, type Env } from '../env.ts';
import { HttpError, publicBase } from '../http.ts';
import { cookie, readCookie } from './session.ts';
import { finishSignIn, safeReturn } from './oauth.ts';
import { keepAppleToken } from './appleTokens.ts';

const AUTH_URL = 'https://appleid.apple.com/auth/authorize';
const TOKEN_URL = 'https://appleid.apple.com/auth/token';
const ISSUER = 'https://appleid.apple.com';

export const appleConfigured = (env: Env) =>
  !!(env.APPLE_CLIENT_ID && env.APPLE_TEAM_ID && env.APPLE_KEY_ID && env.APPLE_PRIVATE_KEY);
const redirectUri = (env: Env, req: Request) => `${publicBase(env, req)}/api/auth/apple/callback`;

/** The .p8 key from Apple (PEM, PKCS#8) as DER bytes. */
function pkcs8(pem: string): Uint8Array {
  const b64 = pem.replace(/-----[^-]+-----/g, '').replace(/\s+/g, '');
  return Uint8Array.from(atob(b64), (char) => char.charCodeAt(0));
}
const b64url = (b: Uint8Array | string) =>
  btoa(typeof b === 'string' ? b : String.fromCharCode(...b))
    .replace(/=+$/, '')
    .replace(/\+/g, '-')
    .replace(/\//g, '_');
/** Apple's client secret: an ES256 JWT from the team, about the Services ID, for five minutes. */
export async function clientSecret(
  env: Env,
  clientId = setting(env.APPLE_CLIENT_ID, 'APPLE_CLIENT_ID'),
): Promise<string> {
  const key = await crypto.subtle.importKey(
    'pkcs8',
    pkcs8(setting(env.APPLE_PRIVATE_KEY, 'APPLE_PRIVATE_KEY')),
    { name: 'ECDSA', namedCurve: 'P-256' },
    false,
    ['sign'],
  );
  const now = Math.floor(Date.now() / 1000);
  const msg = `${b64url(JSON.stringify({ alg: 'ES256', kid: env.APPLE_KEY_ID }))}.${b64url(JSON.stringify({ iss: env.APPLE_TEAM_ID, iat: now, exp: now + 300, aud: ISSUER, sub: clientId }))}`;
  const sig = new Uint8Array(
    await crypto.subtle.sign(
      { name: 'ECDSA', hash: 'SHA-256' },
      key,
      new TextEncoder().encode(msg),
    ),
  );
  return `${msg}.${b64url(sig)}`;
}

/** GET /api/auth/apple/start?return=/… */
export function appleStart(env: Env, req: Request, url: URL): Response {
  const state = generateState(),
    back = safeReturn(url.searchParams.get('return'));
  if (!appleConfigured(env)) throw new HttpError(503, 'Apple sign-in is not configured');
  const to = new URL(env.APPLE_AUTH_URL || AUTH_URL);
  for (const [k, value] of Object.entries({
    response_type: 'code',
    response_mode: 'query',
    client_id: setting(env.APPLE_CLIENT_ID, 'APPLE_CLIENT_ID'),
    redirect_uri: redirectUri(env, req),
    state,
  }))
    to.searchParams.set(k, value);
  const headers = new Headers({ location: to.toString(), 'cache-control': 'no-store' });
  headers.append(
    'set-cookie',
    cookie(req, 'bd_oauth', `${state}.apple.${encodeURIComponent(back)}`, 600),
  );
  return new Response(null, { status: 302, headers });
}

/** GET /api/auth/apple/callback?code&state */
export async function appleCallback(env: Env, req: Request, url: URL): Promise<Response> {
  const [state, kind, back] = (readCookie(req, 'bd_oauth') ?? '').split('.');
  const code = url.searchParams.get('code');
  if (!state || kind !== 'apple' || !code || url.searchParams.get('state') !== state)
    throw new HttpError(400, 'sign-in expired or was not started here; try again');
  if (!appleConfigured(env)) throw new HttpError(503, 'Apple sign-in is not configured');
  let refreshToken: string | undefined;
  let claims: { iss?: string; aud?: string | string[]; sub?: string; exp?: number };
  try {
    const body = new URLSearchParams({
      grant_type: 'authorization_code',
      code,
      redirect_uri: redirectUri(env, req),
      client_id: setting(env.APPLE_CLIENT_ID, 'APPLE_CLIENT_ID'),
      client_secret: await clientSecret(env),
    });
    const response = await fetch(env.APPLE_TOKEN_URL || TOKEN_URL, {
      method: 'POST',
      body,
      headers: { 'content-type': 'application/x-www-form-urlencoded', accept: 'application/json' },
    });
    const j = await response.json<{ id_token?: string; refresh_token?: string }>();
    if (!response.ok || !j.id_token) throw new Error('no id token');
    claims = decodeIdToken(j.id_token);
    refreshToken = j.refresh_token;
  } catch {
    throw new HttpError(401, 'Apple did not confirm the sign-in');
  }
  const aud = Array.isArray(claims.aud) ? claims.aud : [claims.aud];
  if (
    !claims.sub ||
    claims.iss !== (env.APPLE_ISSUER || ISSUER) ||
    !aud.includes(env.APPLE_CLIENT_ID) ||
    !claims.exp ||
    claims.exp * 1000 < Date.now()
  )
    throw new HttpError(401, 'Apple sign-in could not be verified');
  const clientId = setting(env.APPLE_CLIENT_ID, 'APPLE_CLIENT_ID');
  const answer = await finishSignIn(env, req, 'apple', claims.sub, back);
  await keepAppleToken(env, claims.sub, clientId, refreshToken);
  return answer;
}
