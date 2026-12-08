// `bd mcp preview`: show_patch in a minimal MCP Apps host, from a local or deployed /mcp.
import { mkdirSync, readFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { resolve } from 'node:path';
import { chromium } from 'playwright';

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

const HOST_HTML = (playerUrl: string, toolResult: unknown) => `<!doctype html>
<html><head><meta charset="utf-8"><title>MCP Apps host</title>
<style>
  body { margin: 0; padding: 24px; background: #f4f1ea; font: 15px/1.5 system-ui, sans-serif; color: #222; }
  .turn { max-width: 100%; }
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
  const shown = await showOverHttp(`${site}/mcp`, patch);
  const csp = `default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-src ${frameSrc(shown.playerMeta)}`;
  const pages = (port: number) => ({
    '/host.html': { html: HOST_HTML(`http://localhost:${port}/player.html`, shown.toolResult) },
    '/player.html': { html: shown.playerHtml, csp },
  });
  const host = await serve(pages);
  const browser = await chromium.launch();
  mkdirSync(options.out, { recursive: true });
  try {
    const page = await browser.newPage({ viewport: { width: options.width, height: 720 } });
    const consoleErrors: string[] = [];
    page.on('console', (message) => {
      if (message.type() === 'error') consoleErrors.push(message.text());
    });
    await page.goto(`http://127.0.0.1:${host.port}/host.html`);
    const player = page.frameLocator('#app');
    const embed = player.frameLocator('#player');
    await embed.locator('#start').waitFor({ timeout: 30000 });
    await page.waitForTimeout(1500);
    const loaded = `${options.out}/player-loaded.png`;
    await page.screenshot({ path: loaded, fullPage: true });
    await embed.locator('#start').click();
    await page.waitForTimeout(4000);
    const playing = `${options.out}/player-playing.png`;
    await page.screenshot({ path: playing, fullPage: true });
    const hostLog = await page.evaluate(
      () => (window as unknown as { hostLog: { method?: string }[] }).hostLog,
    );
    return {
      site,
      screenshots: [loaded, playing],
      messages: hostLog.map((message) => message.method ?? 'response'),
      frameSrc: frameSrc(shown.playerMeta),
      consoleErrors,
    };
  } finally {
    await browser.close();
    await host.close();
    await local?.stop();
  }
}
