// SPEC-SHARING-MCP on the Worker: the public /mcp endpoint, as a remote client calls it.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  type SharingTests,
  base,
  check,
  mockServices,
  open,
  PATCH,
  remote,
  IFRAME_HOST_VIEW,
  OUT,
} from './harness.ts';
import { encodePatchToken } from '../../../shared/patchToken.ts';
import { openInHost } from '../../../tools/mcp/preview.ts';

interface RpcAnswer {
  result?: {
    structuredContent?: Record<string, unknown>;
    isError?: boolean;
    tools?: { name: string }[];
  };
  error?: { message: string };
}

let nextId = 1;
async function rpc(
  method: string,
  params: unknown,
): Promise<{ status: number; answer: RpcAnswer | null }> {
  const response = await fetch(`${base}/mcp`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream' },
    body: JSON.stringify({ jsonrpc: '2.0', id: nextId++, method, params }),
  });
  const text = await response.text();
  const json = text.startsWith('{') ? text : (/^data: (.*)$/m.exec(text)?.[1] ?? 'null');
  return { status: response.status, answer: JSON.parse(json) as RpcAnswer | null };
}

const callTool = async (name: string, args: unknown) =>
  (await rpc('tools/call', { name, arguments: args })).answer?.result;

export const mcpTests: SharingTests = {
  /** SPEC-SHARING-MCP R1a, R5b, R7: a client with only the URL validates and shows a patch. */
  async mcpEndpoint(browser) {
    const init = await rpc('initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name: 'sharing-test', version: '1' },
    });
    check('mcp: /mcp answers initialize', init.status === 200 && !!init.answer?.result, init);
    const tools =
      (await rpc('tools/list', {})).answer?.result?.tools?.map((tool) => tool.name) ?? [];
    check(
      'mcp: lists its tools',
      tools.includes('validate_patch') && tools.includes('show_patch'),
      tools,
    );
    const checked = await callTool('validate_patch', { patch: PATCH });
    const link = (checked?.structuredContent?.link as string | undefined) ?? '';
    check(
      'mcp: a valid patch comes back with a link on this site',
      link.startsWith(`${base}/?c=p`),
      link,
    );
    const page = await open(browser, link);
    const blocks = await page.evaluate(() => window.__bd_probe.state.blocks.length);
    check('mcp: the link opens the patch', blocks === PATCH.blocks.length, blocks);
    await page.context().close();
  },

  /** SPEC-PATCH-FORMAT-V2 R5b: /embed/p<token> plays a patch carried in the URL. */
  async mcpEmbed(browser) {
    const shown = await callTool('show_patch', { patch: PATCH });
    const embed = (shown?.structuredContent?.embed as string | undefined) ?? '';
    check('mcp: show_patch gives an embed URL', embed.startsWith(`${base}/embed/p`), shown);
    const hostUrl = `${mockServices().url}/host.html?html=${encodeURIComponent(`<iframe src="${embed}" width="640" height="400" allow="autoplay"></iframe>`)}`;
    const ctx = await browser.newContext(IFRAME_HOST_VIEW);
    const page = await ctx.newPage();
    await page.goto(hostUrl);
    const frame = await (await page.waitForSelector('iframe')).contentFrame();
    if (!frame) throw new Error('the embed iframe has no frame');
    await frame.waitForFunction(() => window.__bd_probe, null, { timeout: 30000 });
    await frame.click('#start');
    await frame.waitForFunction(() => window.__bd_probe.state.started, null, { timeout: 20000 });
    await page.waitForTimeout(2500);
    const rms = await frame.evaluate(() => window.__bd_probe.state.rms);
    await page.screenshot({ path: `${OUT}/mcp-embed-playing.png` });
    check('mcp: the URL embed plays sound after one tap', rms > 1e-3, rms);
    const bad = await fetch(`${base}/embed/pnot-a-patch`);
    check('mcp: an embed token that is not a patch → 404', bad.status === 404, bad.status);
    await ctx.close();
  },
  /** SPEC-SHARING-MCP R7: the player in an MCP Apps host is exactly as tall as its embed. */
  async mcpPlayer(browser) {
    const hosted = await openInHost(browser, base, PATCH, 672);
    let spare: number, widened: number, messages: string[];
    try {
      await hosted.page.waitForTimeout(1000);
      spare = await hosted.spareHeight();
      messages = await hosted.messages();
      await hosted.page.screenshot({ path: `${OUT}/mcp-player.png`, fullPage: true });
      await hosted.page.setViewportSize({ width: 960, height: 720 });
      await hosted.page.waitForTimeout(500);
      widened = await hosted.spareHeight();
    } finally {
      await hosted.close();
    }
    check(
      'mcp: the player initializes with its host',
      messages.includes('ui/initialize') && messages.includes('ui/notifications/initialized'),
      messages,
    );
    check('mcp: the player is as tall as its embed', spare === 0, spare);
    check('mcp: the player stays as tall as its embed when it widens', widened === 0, widened);
  },
  /** SPEC-SHARING-MCP R7: a host that blocks pop-ups opens OPEN IN BLOKDUST for the player. */
  async mcpPlayerOpensLink(browser) {
    const hosted = await openInHost(browser, base, PATCH, 672, { windowSized: !!remote });
    let asked: unknown[],
      popups = 0;
    try {
      hosted.page.context().on('page', () => popups++);
      const link = hosted.embed.locator('#open-in-blokdust');
      const href = await link.getAttribute('href');
      await link.click();
      await hosted.page.waitForTimeout(500);
      asked = await hosted.page.evaluate(() =>
        (window as unknown as { hostLog: { method?: string; params?: { url?: string } }[] }).hostLog
          .filter((message) => message.method === 'ui/open-link')
          .map((message) => message.params?.url),
      );
      check(
        'mcp: the player asks its host to open the link',
        asked.length === 1 && asked[0] === href,
        {
          asked,
          href,
        },
      );
      check('mcp: the sandboxed embed opens no window itself', popups === 0, popups);
    } finally {
      await hosted.close();
    }
  },
  /** SPEC-PATCH-FORMAT-V2 R5b, R6: an embed token is a whole patch within the size limit. */
  async mcpEmbedTokenLimits() {
    const status = async (patch: unknown) =>
      (await fetch(`${base}/embed/${await encodePatchToken(patch)}`)).status;
    const noBlocks = await status({ format: 'blokdust.patch', version: 2 });
    check('mcp: an embed token without blocks → 404', noBlocks === 404, noBlocks);
    const big = await status({ ...PATCH, meta: { title: 'big', notes: 'x'.repeat(200 * 1024) } });
    check('mcp: an embed token for a patch bigger than a saved one opens', big === 200, big);
    const huge = await status({ ...PATCH, meta: { title: 'big', notes: 'x'.repeat(2 << 20) } });
    check('mcp: an embed token over the link size limit → 404', huge === 404, huge);
  },
  /** SPEC-SHARING-MCP R1a: deploying makes the site's and the MCP Worker's configs. */
  async mcpDeployConfig() {
    if (remote) return;
    await Promise.resolve();
    const dir = mkdtempSync(join(tmpdir(), 'bd-config-'));
    try {
      for (const env of ['staging', 'production']) {
        const upper = env.toUpperCase();
        const made = spawnSync('node', ['tools/bd.ts', 'server', 'config', '--env', env], {
          encoding: 'utf8',
          env: {
            ...process.env,
            BLOKDUST_CONFIG_DIR: dir,
            CLOUDFLARE_ACCOUNT_ID: 'account',
            [`BLOKDUST_${upper}_DATABASE_ID`]: 'db',
            [`BLOKDUST_${upper}_SUPPORT_DATABASE_ID`]: 'support-db',
            [`BLOKDUST_${upper}_PUBLIC_URL`]: 'https://site.example.invalid',
            [`BLOKDUST_${upper}_TURNSTILE_SITE_KEY`]: 'key',
          },
        });
        check(`mcp: ${env} deploy configs are made`, made.status === 0, made.stderr.slice(-300));
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  },
  /** SPEC-SHARING-MCP R1a: one request is one call of bounded size, so the rate limit bounds the
   * work. */
  async mcpRequestLimits() {
    const post = (body: string) =>
      fetch(`${base}/mcp`, {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json, text/event-stream',
        },
        body,
      });
    const call = (id: number) => ({
      jsonrpc: '2.0',
      id,
      method: 'tools/call',
      params: { name: 'validate_patch', arguments: { patch: PATCH } },
    });
    const batch = await post(JSON.stringify([call(1), call(2)]));
    check('mcp: a batch of calls → 400', batch.status === 400, batch.status);
    const huge = await post(
      JSON.stringify({
        ...call(3),
        params: { ...call(3).params, padding: 'x'.repeat(300 * 1024) },
      }),
    );
    check('mcp: a request body over the limit → 413', huge.status === 413, huge.status);
  },
  /** SPEC-SHARING-MCP R1a: a refused /mcp request still carries CORS, so browsers can read it. */
  async mcpRateLimitCors() {
    let last: Response | null = null;
    for (let tries = 0; tries < 200 && last?.status !== 429; tries++)
      last = await fetch(`${base}/mcp`, { method: 'GET' });
    check('mcp: enough requests are rate-limited', last?.status === 429, last?.status);
    check(
      'mcp: the rate-limit answer allows any origin',
      last?.headers.get('access-control-allow-origin') === '*',
      Object.fromEntries(last?.headers ?? []),
    );
  },
};
