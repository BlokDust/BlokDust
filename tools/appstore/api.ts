import { sign } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { CONFIG_DIR, requiredSetting, setting } from '../lib/local-config.ts';

export interface Operation {
  method: string;
  url: string;
  offset: number;
  length: number;
  requestHeaders: { name: string; value: string }[];
}
export interface Resource {
  id: string;
  type: string;
  attributes: {
    uploadOperations?: Operation[];
    fileSize?: number;
    state?: string;
    locale?: string;
    versionString?: string;
    referenceName?: string;
    fileName?: string;
    [field: string]: string | number | Operation[] | undefined;
  };
  relationships?: Partial<Record<string, { data?: { id: string } | null }>>;
}
function token(method: string, path: string) {
  const key = readFileSync(
    setting('BLOKDUST_ASC_KEY_PATH', resolve(CONFIG_DIR, 'app_store_connect_key.p8')),
  );
  const now = Math.floor(Date.now() / 1000);
  const input = [
    { alg: 'ES256', kid: requiredSetting('BLOKDUST_ASC_KEY_ID'), typ: 'JWT' },
    {
      iss: requiredSetting('BLOKDUST_ASC_ISSUER_ID'),
      iat: now - 5,
      exp: now + 120,
      aud: 'appstoreconnect-v1',
      ...(method === 'GET' && { scope: [method + ' ' + path] }),
    },
  ]
    .map((part) => Buffer.from(JSON.stringify(part)).toString('base64url'))
    .join('.');
  return (
    input +
    '.' +
    sign('SHA256', Buffer.from(input), { key, dsaEncoding: 'ieee-p1363' }).toString('base64url')
  );
}
const origin = 'https://api.appstoreconnect.apple.com';
async function page(path: string, method: 'GET' | 'POST' | 'PATCH', data?: unknown) {
  const response = await fetch(origin + path, {
    method,
    redirect: 'error',
    signal: AbortSignal.timeout(30000),
    headers: {
      Authorization: 'Bearer ' + token(method, path),
      'Content-Type': 'application/json',
    },
    body: data ? JSON.stringify({ data }) : undefined,
  });
  if (!response.ok) {
    const errors = (await response.json().catch(() => null)) as {
      errors?: { code: string; title: string }[];
    } | null;
    throw Error(
      [
        method,
        path.split('/')[2],
        response.status,
        errors?.errors?.map((error) => error.code + ' ' + error.title),
      ].join(' '),
    );
  }
  const result = (await response.json()) as {
    data: Resource[] | Resource;
    links?: { next?: string };
  };
  return result;
}
export async function api(route: string, method: 'GET' | 'POST' | 'PATCH' = 'GET', data?: unknown) {
  const rows: Resource[] = [];
  const seen = new Set<string>();
  const initial = new URL('/v1/' + route, origin);
  let current = initial;
  for (;;) {
    if (
      current.origin !== origin ||
      current.pathname !== initial.pathname ||
      current.username ||
      current.password ||
      current.hash ||
      seen.has(current.href)
    )
      throw Error('Invalid pagination link');
    seen.add(current.href);
    const result = await page(current.pathname + current.search, method, data);
    rows.push(...(Array.isArray(result.data) ? result.data : [result.data]));
    const next = result.links?.next;
    if (!next) return rows;
    if (method !== 'GET') throw Error('Unexpected pagination on write');
    current = new URL(next, current);
  }
}
export function only(rows: Resource[]) {
  if (rows.length !== 1 || !rows[0]?.id)
    throw Error('Expected one matching resource, got ' + rows.length);
  return rows[0];
}
