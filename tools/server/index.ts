// bd server — the sharing backend (SPEC-SHARING-BACKEND): Cloudflare Worker + D1 in server/.
//   pnpm bd server dev [--port 8787] [--real]      local Worker on web/dist (local D1 in .cache/server/dev). Default: test
//                                                   Turnstile keys; --real uses the Freesound key from ~/.config/blokdust
//   pnpm bd server setup --env staging|production  create the D1 database and the Turnstile widget (Cloudflare API via
//                                                   wrangler's login), save their ids outside the checkout, keep the
//                                                   Turnstile secret in ~/.config/blokdust (never in the repo)
//   pnpm bd server secret --env staging|production upload TURNSTILE_SECRET, FREESOUND_TOKEN and (if kept)
//                                                   GOOGLE_CLIENT_SECRET (~/.config/blokdust/google_client_secret)
//                                                   APPLE_PRIVATE_KEY (~/.config/blokdust/apple_private_key.p8)
//                                                   CF_ACCOUNT_ID + CF_ANALYTICS_TOKEN (~/.config/blokdust/analytics_token)
//   pnpm bd server deploy --env staging|production [--no-build]  build web/dist, apply D1 migrations, deploy the MCP Worker then the site
//   pnpm bd server smoke --env staging|production | --url <base>  the sharing e2e suite against a deployed Worker
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { SERVER_DIR, WRANGLER, run, startLocal } from './lib.ts';
import { CONFIG_DIR, requiredSetting, saveSettings } from '../lib/local-config.ts';
import {
  envKey,
  publicUrl as siteUrl,
  workerUrl,
  remoteConfig,
  remoteMcpConfig,
  type EnvName,
} from './config.ts';

const args = process.argv.slice(2);
const cmd = args[0];
const opt = (k: string) => {
  const i = args.indexOf(k);
  return i >= 0 ? args[i + 1] : undefined;
};
const SECRETS = CONFIG_DIR;

function envName(): EnvName {
  const e = opt('--env');
  if (e !== 'staging' && e !== 'production') throw new Error('--env staging|production required');
  return e;
}
const workerName = (envName: EnvName) => (envName === 'staging' ? 'blokdust-staging' : 'blokdust');
const dbName = workerName;
const hostsOf = (envName: EnvName) => [
  ...new Set([new URL(workerUrl(envName)).host, new URL(siteUrl(envName)).host]),
];
const secretFile = (name: string) => join(SECRETS, name);
const readSecret = (name: string) =>
  existsSync(secretFile(name)) ? readFileSync(secretFile(name), 'utf8').trim() : '';

/** The OAuth token wrangler keeps after `wrangler login` (refreshed by running a wrangler command first). */
async function cfToken(): Promise<string> {
  if (process.env.CLOUDFLARE_API_TOKEN) return process.env.CLOUDFLARE_API_TOKEN;
  await run([WRANGLER, 'whoami'], { quiet: true });
  const f = join(homedir(), 'Library/Preferences/.wrangler/config/default.toml');
  const t = existsSync(f)
    ? /oauth_token = "([^"]+)"/.exec(readFileSync(f, 'utf8'))?.[1]
    : undefined;
  if (!t) throw new Error('not logged in: run `npx wrangler login` in server/');
  return t;
}
async function cf<T>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await fetch(
    `https://api.cloudflare.com/client/v4/accounts/${requiredSetting('CLOUDFLARE_ACCOUNT_ID')}${path}`,
    {
      method,
      headers: { authorization: `Bearer ${await cfToken()}`, 'content-type': 'application/json' },
      body: body ? JSON.stringify(body) : undefined,
    },
  );
  const j = (await response.json()) as { success: boolean; result: T; errors: unknown[] };
  if (!j.success) throw new Error(`${method} ${path}: ${JSON.stringify(j.errors)}`);
  return j.result;
}

async function setup(): Promise<void> {
  const e = envName();
  // D1
  const dbs = await cf<{ uuid: string; name: string }[]>('GET', '/d1/database?per_page=100');
  let db = dbs.find((db) => db.name === dbName(e));
  if (!db) {
    db = await cf<{ uuid: string; name: string }>('POST', '/d1/database', { name: dbName(e) });
    console.error(`created D1 ${db.name}`);
  }
  saveSettings({ [envKey(e, 'DATABASE_ID')]: db.uuid });
  let support = dbs.find((db) => db.name === `blokdust-support-${e}`);
  if (!support)
    support = await cf<{ uuid: string; name: string }>('POST', '/d1/database', {
      name: `blokdust-support-${e}`,
    });
  saveSettings({ [envKey(e, 'SUPPORT_DATABASE_ID')]: support.uuid });
  // Turnstile (invisible), bound to the Worker's hostname
  const hosts = hostsOf(e);
  interface Widget {
    sitekey: string;
    name: string;
    secret?: string;
    domains: string[];
    mode: string;
  }
  const widgets = await cf<Widget[]>('GET', '/challenges/widgets?per_page=50');
  let widget: Widget | undefined = widgets.find((x) => x.name === workerName(e));
  if (!widget) {
    widget = await cf<Widget>('POST', '/challenges/widgets', {
      name: workerName(e),
      domains: hosts,
      mode: 'invisible',
    });
    console.error(`created Turnstile widget ${widget.name} for ${hosts.join(', ')}`);
  } else if (hosts.some((host) => !widget!.domains.includes(host))) {
    // Add hosts, keep any already there.
    const domains = [...new Set([...widget.domains, ...hosts])];
    widget = {
      ...(await cf<Widget>('PUT', `/challenges/widgets/${widget.sitekey}`, {
        name: widget.name,
        domains,
        mode: widget.mode,
      })),
      secret: undefined,
    };
    console.error(`Turnstile widget ${widget.name} now allows ${domains.join(', ')}`);
  }
  if (!widget.secret && !readSecret(`turnstile_${e}`)) {
    widget = {
      ...widget,
      ...(await cf<{ sitekey: string; secret: string; name: string }>(
        'POST',
        `/challenges/widgets/${widget.sitekey}/rotate_secret`,
        { invalidate_immediately: true },
      )),
    };
    console.error(`rotated the Turnstile secret for ${widget.name} (no local copy)`);
  }
  if (widget.secret) writeFileSync(secretFile(`turnstile_${e}`), widget.secret, { mode: 0o600 });
  saveSettings({ [envKey(e, 'TURNSTILE_SITE_KEY')]: widget.sitekey });
  console.log(JSON.stringify({ env: e, configured: true }));
}

async function putSecret(envName: EnvName, name: string, value: string): Promise<void> {
  if (!value) throw new Error(`no value for ${name} (run setup, or add ${SECRETS}/…)`);
  const { spawn } = await import('node:child_process');
  await new Promise<void>((res, rej) => {
    const p = spawn(
      WRANGLER,
      ['secret', 'put', name, '--env', envName, '--config', remoteConfig(envName)],
      {
        cwd: SERVER_DIR,
        stdio: ['pipe', 'inherit', 'inherit'],
      },
    );
    p.stdin.end(value);
    p.on('close', (c) => {
      c ? rej(new Error(`wrangler secret put ${name} failed`)) : res();
    });
  });
}

async function secret(): Promise<void> {
  const e = envName();
  await putSecret(e, 'TURNSTILE_SECRET', readSecret(`turnstile_${e}`));
  await putSecret(e, 'FREESOUND_TOKEN', readSecret('freesound_token'));
  const secrets = ['TURNSTILE_SECRET', 'FREESOUND_TOKEN'];
  // Sign in with Google (SPEC-SHARING-ACCOUNTS R2a), when its client secret is kept here.
  const google = readSecret('google_client_secret');
  if (google) {
    await putSecret(e, 'GOOGLE_CLIENT_SECRET', google);
    secrets.push('GOOGLE_CLIENT_SECRET');
  }
  // Sign in with Apple (R2b): the .p8 key from Apple, kept as apple_private_key.p8.
  const apple = readSecret('apple_private_key.p8');
  if (apple) {
    await putSecret(e, 'APPLE_PRIVATE_KEY', apple);
    secrets.push('APPLE_PRIVATE_KEY');
  }
  // The analytics dashboard's queries (SHARING-0010): the account id and an Account Analytics: Read token, when the
  // token file exists (`analytics_token` in the config directory). Optional: without them the dashboard says so.
  const analyticsToken = readSecret('analytics_token');
  if (analyticsToken) {
    await putSecret(e, 'CF_ACCOUNT_ID', requiredSetting('CLOUDFLARE_ACCOUNT_ID'));
    await putSecret(e, 'CF_ANALYTICS_TOKEN', analyticsToken);
    secrets.push('CF_ACCOUNT_ID', 'CF_ANALYTICS_TOKEN');
  }
  console.log(JSON.stringify({ env: e, secrets }));
}

async function deploy(): Promise<void> {
  const e = envName();
  const config = remoteConfig(e);
  if (!args.includes('--no-build')) {
    const b = await run(['pnpm', 'site:build'], { cwd: process.cwd() });
    if (b.code) throw new Error('site build failed');
  }
  // Cloudflare's D1 API sometimes fails a request transiently (seen 2026-11-07): retry before giving up.
  let m = { code: 1, out: '' };
  for (let i = 0; i < 4 && m.code; i++) {
    if (i) {
      console.error(`migrations failed; retrying (${i}/3)`);
      await new Promise((resolve) => setTimeout(resolve, 3000 * i));
    }
    m = await run([
      WRANGLER,
      'd1',
      'migrations',
      'apply',
      dbName(e),
      '--remote',
      '--env',
      e,
      '--config',
      config,
    ]);
  }
  if (m.code) throw new Error('migrations failed');
  const support = await run([
    WRANGLER,
    'd1',
    'migrations',
    'apply',
    `blokdust-support-${e}`,
    '--remote',
    '--env',
    e,
    '--config',
    config,
  ]);
  if (support.code) throw new Error('support migrations failed');
  // The site's MCP binding needs the MCP Worker there first.
  const mcp = await run([WRANGLER, 'deploy', '--env', e, '--config', remoteMcpConfig(e)]);
  if (mcp.code) throw new Error('MCP Worker deploy failed');
  const d = await run([WRANGLER, 'deploy', '--env', e, '--config', config]);
  if (d.code) throw new Error('deploy failed');
  console.log(JSON.stringify({ env: e, deployed: true }));
}

async function dev(): Promise<void> {
  const real = args.includes('--real');
  const vars: Record<string, string> = real
    ? {
        TURNSTILE_SECRET: '1x0000000000000000000000000000000AA',
        FREESOUND_TOKEN: readSecret('freesound_token'),
      }
    : { TURNSTILE_SECRET: '1x0000000000000000000000000000000AA' };
  const localServer = await startLocal({
    name: 'dev',
    vars,
    port: Number(opt('--port') ?? 8787),
    fresh: false,
  });
  console.error(
    `BlokDust Worker on ${localServer.url} (Ctrl-C to stop)${real ? '' : ' — Freesound off; add --real to use the key'}`,
  );
  await new Promise<void>((resolve) =>
    process.on('SIGINT', () => {
      resolve();
    }),
  );
  await localServer.stop();
}

async function smoke(): Promise<void> {
  const url = opt('--url') ?? siteUrl(envName());
  const r = await run(['node', 'tests/e2e/sharing.ts', '--remote', url], { cwd: process.cwd() });
  process.exitCode = r.code;
}

const commands: Record<string, () => Promise<void>> = {
  dev,
  setup,
  secret,
  deploy,
  smoke,
  config: async () => {
    remoteConfig(envName());
    remoteMcpConfig(envName());
    console.log(JSON.stringify({ configured: true }));
  },
};
if (!commands[cmd]) {
  console.error('usage: pnpm bd server dev|setup|secret|deploy|smoke|config');
  process.exit(2);
}
commands[cmd]().catch((err) => {
  console.error(err instanceof Error ? err.message : err);
  process.exit(1);
});
