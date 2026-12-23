// Ending BlokDust's access to an Apple account (SPEC-SHARING-ACCOUNTS R10a).
import { waitUntil } from 'cloudflare:workers';
import type { Env } from '../env.ts';
import { appleConfigured, clientSecret } from './apple.ts';

const REVOKE_URL = 'https://appleid.apple.com/auth/revoke';
const MAX_TRIES = 30;
const PER_RUN = 20;

interface AppleToken {
  token: string;
  client_id: string;
}

const NO_IDENTITY =
  "NOT EXISTS (SELECT 1 FROM identities i WHERE i.provider = 'apple' AND i.subject = apple_tokens.subject)";

export async function keepAppleToken(
  env: Env,
  subject: string,
  clientId: string,
  token: string | undefined,
): Promise<void> {
  if (!token) return;
  await env.DB.prepare(
    'INSERT OR REPLACE INTO apple_tokens (token, client_id, subject, created) VALUES (?, ?, ?, ?)',
  )
    .bind(token, clientId, subject, Date.now())
    .run();
}

/** Run in the batch that removes the user's Apple identity, before it does. */
export const appleTokensOf = (env: Env, userId: string) =>
  env.DB.prepare(
    `SELECT token, client_id FROM apple_tokens WHERE subject IN
      (SELECT subject FROM identities WHERE provider = 'apple' AND user_id = ?)`,
  ).bind(userId);

/** The identity is gone: revoke its tokens. True when there were none, so the person must do it. */
export function endAppleAccess(env: Env, tokens: D1Result): boolean {
  const owed = tokens.results as AppleToken[];
  waitUntil(revokeAll(env, owed.slice(0, PER_RUN)));
  return !owed.length;
}

async function revoke(env: Env, { token, client_id: clientId }: AppleToken): Promise<void> {
  try {
    await env.DB.prepare('UPDATE apple_tokens SET tries = tries + 1, tried = ? WHERE token = ?')
      .bind(Date.now(), token)
      .run();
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

async function revokeAll(env: Env, tokens: AppleToken[]): Promise<void> {
  if (!appleConfigured(env)) return;
  await Promise.all(tokens.map((token) => revoke(env, token)));
}

/** The daily retry, least recently tried first, so tokens that keep failing never block others. */
export async function revokeOwedAppleTokens(env: Env): Promise<void> {
  await env.DB.prepare(`DELETE FROM apple_tokens WHERE tries >= ? AND ${NO_IDENTITY}`)
    .bind(MAX_TRIES)
    .run();
  const { results } = await env.DB.prepare(
    `SELECT token, client_id FROM apple_tokens WHERE ${NO_IDENTITY} ORDER BY tried, created LIMIT ?`,
  )
    .bind(PER_RUN)
    .all<AppleToken>();
  await revokeAll(env, results);
}
