// The gallery's D1 database through wrangler, and the site's own @blokdust account.
import { writeFileSync } from 'node:fs';
import { randomBytes } from 'node:crypto';
import { resolve } from 'node:path';
import { WRANGLER, run } from '../server/lib.ts';
import { remoteConfig } from '../server/config.ts';

export interface Target {
  env?: string;
  local?: string;
}

function target(where: Target): string[] {
  if (where.local)
    return ['blokdust-dev', '--local', '--persist-to', resolve('.cache/server', where.local)];
  if (where.env !== 'staging' && where.env !== 'production')
    throw new Error('--env staging|production or --local <state> required');
  return [
    where.env === 'staging' ? 'blokdust-staging' : 'blokdust',
    '--remote',
    '--env',
    where.env,
    '--config',
    remoteConfig(where.env),
  ];
}

export async function sql<T>(where: Target, command: string): Promise<T[]> {
  // Long statements (whole patches) go through a file: a command line has a length limit.
  const file = resolve('.cache', `gallery-${process.pid}.sql`);
  if (command.length > 4000) writeFileSync(file, command);
  const result = await run(
    [
      WRANGLER,
      'd1',
      'execute',
      ...target(where),
      '--json',
      ...(command.length > 4000 ? ['--file', file] : ['--command', command]),
    ],
    { quiet: true },
  );
  if (result.code) throw new Error(`d1 execute failed:\n${result.out}`);
  let answers: { results?: T[] }[] = [];
  // The JSON starts on its own line: wrangler's warnings before it hold brackets too.
  try {
    answers = JSON.parse(result.out.slice(result.out.search(/^\[/m))) as { results?: T[] }[];
  } catch {
    /* a --file import answers without rows */
  }
  // Several statements: the last one's rows (the SELECT comes last).
  return (
    answers
      .map((answer) => answer.results ?? [])
      .filter((rows) => rows.length)
      .pop() ?? []
  );
}

export const quote = (value: string) => `'${value.replace(/'/g, "''")}'`;
const ID_CHARS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
/** A share id as the Worker makes them (server/src/patches.ts newId). */
export function newId(): string {
  const nonSharedBuffer = randomBytes(10);
  let id = '';
  for (let i = 0; i < 10; i++) {
    const char = ID_CHARS[nonSharedBuffer[i] % 62];
    id += i === 0 && char === 'p' ? 'P' : char;
  }
  return id;
}
export const OFFICIAL = 'blokdust';
export async function officialId(where: Target, make: boolean): Promise<string | null> {
  const users = await sql<{ id: string }>(
    where,
    `SELECT id FROM users WHERE handle = ${quote(OFFICIAL)}`,
  );
  if (users[0]) return users[0].id;
  if (!make) return null;
  const id = `u_${randomBytes(12).toString('hex')}`;
  await sql(
    where,
    `INSERT INTO users (id, handle, created) VALUES (${quote(id)}, ${quote(OFFICIAL)}, ${Date.now()})`,
  );
  return id;
}

/** The block types a patch uses, as the gallery stores them for search. */
export const blockTypes = (patch: { blocks?: { type?: string }[] }) =>
  [...new Set((patch.blocks ?? []).map((block) => block.type ?? '').filter(Boolean))]
    .sort()
    .join(' ');
