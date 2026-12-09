// SPEC-PROCESS-PRIVATE-OPERATIONAL-CONFIGURATION R4: remote config is generated outside the checkout.
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { parse, printParseErrorCode, type ParseError } from 'jsonc-parser';
import { CONFIG_DIR, requiredSetting, setting } from '../lib/local-config.ts';

export type EnvName = 'staging' | 'production';
export const envKey = (env: EnvName, suffix: string) => `BLOKDUST_${env.toUpperCase()}_${suffix}`;
export const publicUrl = (env: EnvName) => requiredSetting(envKey(env, 'PUBLIC_URL'));
export const workerUrl = (env: EnvName) =>
  `https://${env === 'staging' ? 'blokdust-staging' : 'blokdust'}.${requiredSetting('BLOKDUST_WORKERS_SUBDOMAIN')}.workers.dev`;

interface WorkerConfig {
  $schema?: string;
  main: string;
  account_id?: string;
  assets?: { directory: string };
  d1_databases?: { database_id: string; migrations_dir: string }[];
  vars: Record<string, string>;
  env: Record<string, WorkerConfig>;
}

const template = (file: string) => {
  const errors: ParseError[] = [];
  const config = parse(readFileSync(resolve('server', file), 'utf8'), errors, {
    allowTrailingComma: true,
  }) as WorkerConfig;
  if (errors.length)
    throw new Error(
      `server/${file}: ${errors.map((error) => `${printParseErrorCode(error.error)} at ${error.offset}`).join(', ')}`,
    );
  delete config.$schema;
  config.main = resolve('server', config.main);
  config.account_id = requiredSetting('CLOUDFLARE_ACCOUNT_ID');
  return config;
};

function written(config: WorkerConfig, name: string): string {
  const hash = createHash('sha256').update(resolve('server')).digest('hex').slice(0, 16);
  const dir = resolve(CONFIG_DIR, 'generated', hash);
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  const path = resolve(dir, name);
  // Esbuild discovers the entrypoint's tsconfig; Wrangler rebases an explicit tsconfig against its config directory.
  writeFileSync(path, JSON.stringify(config, null, 2) + '\n', { mode: 0o600 });
  chmodSync(path, 0o600);
  return path;
}

/** The MCP Worker's (SPEC-SHARING-MCP R1a): its links use the site's public URL. */
export function remoteMcpConfig(env: EnvName): string {
  const config = template('mcp.wrangler.jsonc');
  const target = config.env[env];
  target.vars.PUBLIC_BASE_URL = publicUrl(env);
  config.env = { [env]: target };
  return written(config, `mcp.wrangler.${env}.json`);
}

export function remoteConfig(env: EnvName): string {
  const config = template('wrangler.jsonc');
  const server = resolve('server');
  for (const c of [config, ...Object.values(config.env)]) {
    if (c.assets) c.assets.directory = resolve(server, c.assets.directory);
    for (const db of c.d1_databases ?? []) db.migrations_dir = resolve(server, db.migrations_dir);
  }
  const target = config.env[env];
  const [db, support] = target.d1_databases ?? [];
  db.database_id = requiredSetting(envKey(env, 'DATABASE_ID'));
  support.database_id = requiredSetting(envKey(env, 'SUPPORT_DATABASE_ID'));
  target.vars.PUBLIC_BASE_URL = publicUrl(env);
  target.vars.TURNSTILE_SITE_KEY = requiredSetting(envKey(env, 'TURNSTILE_SITE_KEY'));
  // Sign in with Google (SPEC-SHARING-ACCOUNTS R2a): optional; the client secret is a Worker secret (`bd server secret`).
  const google = setting('BLOKDUST_GOOGLE_CLIENT_ID').trim();
  if (google) target.vars.GOOGLE_CLIENT_ID = google;
  // Sign in with Apple (R2b): optional; the Services ID, team id and key id are vars, the .p8 key a Worker secret.
  for (const k of ['CLIENT_ID', 'TEAM_ID', 'KEY_ID']) {
    const v = setting(`BLOKDUST_APPLE_${k}`).trim();
    if (v) target.vars[`APPLE_${k}`] = v;
  }
  // The iPad app (SHARING-0011): Sign in with Apple in the app, and the site's apple-app-site-association. Its id is
  // the app's bundle id (plugin/CMakeLists.txt); BLOKDUST_APPLE_APP_ID overrides it.
  if (target.vars.APPLE_TEAM_ID)
    target.vars.APPLE_APP_ID = setting('BLOKDUST_APPLE_APP_ID', 'com.funputs.blokdust').trim();
  // Usage analytics (SHARING-0010): optional, per environment, from local config. Access protects /admin/*; Sentry's
  // DSN is public (it's in the page) but stays out of the repo with the rest; ANALYTICS_RATE overrides the committed
  // default (production's is "0", off). The dashboard's account id and query token are secrets (`bd server secret`).
  for (const [name, key] of [
    ['ACCESS_TEAM_DOMAIN', 'ACCESS_TEAM_DOMAIN'],
    ['ACCESS_AUD', 'ACCESS_AUD'],
    ['SENTRY_DSN', 'SENTRY_DSN'],
    ['ANALYTICS_RATE', 'ANALYTICS_RATE'],
    ['ANALYTICS_EXCLUDE_HANDLES', 'ANALYTICS_EXCLUDE_HANDLES'],
  ] as const) {
    const v = setting(envKey(env, key));
    if (v) target.vars[name] = v;
  }
  // The dashboard without Access is for local tests only (SPEC-SHARING-USAGE-ANALYTICS R10).
  delete target.vars.ADMIN_LOCAL;
  // Avoid validating unrelated remote placeholders in the other environment.
  config.env = { [env]: target };
  return written(config, `wrangler.${env}.json`);
}
