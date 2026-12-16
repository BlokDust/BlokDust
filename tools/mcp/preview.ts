// `bd mcp preview`: show_patch in a minimal MCP Apps host, from a local or deployed /mcp.
import { mkdirSync, readFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { resolve } from 'node:path';
import { type Browser, type FrameLocator, type Page, chromium } from 'playwright';

import { GUIDE_EXAMPLE } from '../../mcp/src/guide.ts';
import { showOverHttp } from '../../mcp/src/remote.ts';
import { startLocal, type LocalServer } from '../server/lib.ts';

interface Options {
  site?: string;
  file?: string;
  width: number;
  out: string;
}

function parse(args: string[]): Options {
  const at = (flag: string) => (args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined);
  return {
    site: at('--site')?.replace(/\/+$/, ''),
    file: at('--file'),
    width: Number(at('--width') ?? 720),
    out: resolve(at('--out') ?? '.cache/mcp-preview'),
  };
}

const HOST_PADDING = 24;
const HOST_HTML = (playerUrl: string, toolResult: unknown, turnWidth?: number) => `<!doctype html>
<html><head><meta charset="utf-8"><title>MCP Apps host</title>
<style>
  body { margin: 0; padding: ${HOST_PADDING}px; background: #f4f1ea; font: 15px/1.5 system-ui, sans-serif; color: #222; }
  .turn { max-width: 100%;${turnWidth ? ` width: ${turnWidth}px;` : ''} }
  .bubble { background: #fff; border-radius: 8px; padding: 12px 16px; margin-bottom: 12px; }
  iframe { display: block; width: 100%; height: 120px; border: 0; border-radius: 8px; }
</style></head>
<body><div class="turn">
<div class="bubble">Here's your patch. Press play to hear it.</div>
<iframe id="app" sandbox="allow-scripts allow-same-origin" src="${playerUrl}"></iframe>
</div>
<script>
const app = document.getElementById('app');
const TOOL_RESULT = ${JSON.stringify(toolResult)};
window.hostLog = [];
const reply = (id, result) => app.contentWindow.postMessage({ jsonrpc: '2.0', id, result }, '*');
window.addEventListener('message', (event) => {
  if (event.source !== app.contentWindow) return;
  const message = event.data;
  window.hostLog.push(message);
  if (message.method === 'ui/initialize')
    reply(message.id, {
      protocolVersion: message.params.protocolVersion,
      hostInfo: { name: 'bd mcp preview', version: '1.0.0' },
      hostCapabilities: { openLinks: {} },
      hostContext: { theme: 'light', displayMode: 'inline' },
    });
  else if (message.method === 'ui/notifications/initialized')
    app.contentWindow.postMessage(
      { jsonrpc: '2.0', method: 'ui/notifications/tool-result', params: TOOL_RESULT }, '*');
  else if (message.method === 'ui/notifications/size-changed')
    app.style.height = message.params.height + 'px';
  else if (message.id !== undefined) reply(message.id, {});
});
</script></body></html>`;

function frameSrc(meta: unknown): string {
  const domains = (meta as { ui?: { csp?: { frameDomains?: string[] } } } | undefined)?.ui?.csp
    ?.frameDomains;
  return domains?.length ? domains.join(' ') : "'none'";
}

async function serve(
  pages: (port: number) => Partial<Record<string, { html: string; csp?: string }>>,
) {
  const server: Server = createServer((req, res) => {
    const page = pages(port)[req.url ?? ''];
    if (!page) return res.writeHead(404).end();
    res.writeHead(200, {
      'content-type': 'text/html; charset=utf-8',
      ...(page.csp ? { 'content-security-policy': page.csp } : {}),
    });
    res.end(page.html);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const port = (server.address() as AddressInfo).port;
  return { port, close: () => new Promise((done) => server.close(done)) };
}

export interface HostedPlayer {
  page: Page;
  embed: FrameLocator;
  frameSrc: string;
  messages(): Promise<string[]>;
  /** Pixels of the player's frame below the embed (0 when the player reports its size right). */
  spareHeight(): Promise<number>;
  close(): Promise<void>;
}

/** show_patch from `site`/mcp, its player in a minimal MCP Apps host page in `browser`. */
export async function openInHost(
  browser: Browser,
  site: string,
  patch: unknown,
  width = 720,
  { windowSized = false }: { windowSized?: boolean } = {},
): Promise<HostedPlayer> {
  const shown = await showOverHttp(`${site}/mcp`, patch);
  const allowed = frameSrc(shown.playerMeta);
  const csp = `default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-src ${allowed}`;
  const host = await serve((port) => ({
    '/host.html': {
      html: HOST_HTML(
        `http://localhost:${port}/player.html`,
        shown.toolResult,
        windowSized ? width - 2 * HOST_PADDING : undefined,
      ),
    },
    '/player.html': { html: shown.playerHtml, csp },
  }));
  const page = await browser.newPage({
    viewport: windowSized ? null : { width, height: 720 },
  });
  const embed = page.frameLocator('#app').frameLocator('#player');
  try {
    await page.goto(`http://127.0.0.1:${host.port}/host.html`);
    await embed.locator('#start').waitFor({ timeout: 30000 });
  } catch (error) {
    await page.close();
    await host.close();
    throw error;
  }
  return {
    page,
    embed,
    frameSrc: allowed,
    messages: async () =>
      (
        await page.evaluate(() => (window as unknown as { hostLog: { method?: string }[] }).hostLog)
      ).map((message) => message.method ?? 'response'),
    spareHeight: async () => {
      const app = await page.locator('#app').evaluate((frame) => frame.clientHeight);
      const inner = await page
        .frameLocator('#app')
        .locator('#player')
        .evaluate((frame) => frame.getBoundingClientRect().height);
      return Math.round(app - inner);
    },
    close: async () => {
      await page.close();
      await host.close();
    },
  };
}

export async function preview(args: string[]) {
  const options = parse(args);
  const patch: unknown = options.file
    ? JSON.parse(readFileSync(resolve(options.file), 'utf8'))
    : GUIDE_EXAMPLE;
  let local: LocalServer | null = null;
  if (!options.site) {
    console.error('starting a local Worker…');
    local = await startLocal({ name: 'mcp-preview', vars: {} });
  }
  const site = options.site ?? local?.url ?? '';
  const browser = await chromium.launch();
  mkdirSync(options.out, { recursive: true });
  try {
    const hosted = await openInHost(browser, site, patch, options.width);
    const consoleErrors: string[] = [];
    hosted.page.on('console', (message) => {
      if (message.type() === 'error') consoleErrors.push(message.text());
    });
    await hosted.page.waitForTimeout(1500);
    const loaded = `${options.out}/player-loaded.png`;
    await hosted.page.screenshot({ path: loaded, fullPage: true });
    await hosted.embed.locator('#start').click();
    await hosted.page.waitForTimeout(4000);
    const playing = `${options.out}/player-playing.png`;
    await hosted.page.screenshot({ path: playing, fullPage: true });
    const result = {
      site,
      screenshots: [loaded, playing],
      messages: await hosted.messages(),
      frameSrc: hosted.frameSrc,
      spareHeight: await hosted.spareHeight(),
      consoleErrors,
    };
    await hosted.close();
    return result;
  } finally {
    await browser.close();
    await local?.stop();
  }
}
