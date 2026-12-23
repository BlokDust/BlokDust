// Ending BlokDust's access to an Apple account (SPEC-SHARING-ACCOUNTS R10a).
import type { Env } from '../env.ts';
import { appleConfigured, clientSecret } from './apple.ts';

const REVOKE_URL = 'https://appleid.apple.com/auth/revoke';
const RETRY_FOR_MS = 30 * 24 * 60 * 60 * 1000;
const PER_RUN = 20;

interface OwedToken {
  token: string;
  client_id: string;
}

export async function keepAppleToken(
  env: Env,
  userId: string,
  clientId: string,
  token: string | undefined,
): Promise<void> {
  if (!token) return;
  await env.DB.prepare(
    'INSERT OR REPLACE INTO apple_tokens (token, client_id, user_id, created) VALUES (?, ?, ?, ?)',
  )
    .bind(token, clientId, userId, Date.now())
    .run();
}

export const oweAppleTokens = (env: Env, userId: string) =>
  env.DB.prepare(
    'UPDATE apple_tokens SET user_id = NULL, owed = ? WHERE user_id = ? RETURNING token, client_id',
  ).bind(Date.now(), userId);

async function revoke(env: Env, { token, client_id: clientId }: OwedToken): Promise<void> {
  try {
    const response = await fetch(env.APPLE_REVOKE_URL || REVOKE_URL, {
      method: 'POST',
      body: new URLSearchParams({
        client_id: clientId,
        client_secret: await clientSecret(env, clientId),
        token,
        token_type_hint: 'refresh_token',
      }),
      signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) throw new Error(`Apple answered ${response.status}`);
    await env.DB.prepare('DELETE FROM apple_tokens WHERE token = ?').bind(token).run();
  } catch (failure) {
    console.error('apple revoke', failure);
  }
}

export async function revokeAppleTokens(env: Env, tokens: OwedToken[]): Promise<void> {
  if (!appleConfigured(env)) return;
  await Promise.all(tokens.slice(0, PER_RUN).map((owed) => revoke(env, owed)));
}

/** The daily retry, for when Apple could not be reached. */
export async function revokeOwedAppleTokens(env: Env): Promise<void> {
  await env.DB.prepare('DELETE FROM apple_tokens WHERE owed < ?')
    .bind(Date.now() - RETRY_FOR_MS)
    .run();
  const { results } = await env.DB.prepare(
    'SELECT token, client_id FROM apple_tokens WHERE owed IS NOT NULL ORDER BY owed LIMIT ?',
  )
    .bind(PER_RUN)
    .all<OwedToken>();
  await revokeAppleTokens(env, results);
}
