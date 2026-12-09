// SPEC-SHARING-MCP on the Worker: the public /mcp endpoint, as a remote client calls it.
import { type SharingTests, base, check, mockServices, open, PATCH, VIEW, OUT } from './harness.ts';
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
    const ctx = await browser.newContext(VIEW);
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
    await hosted.page.waitForTimeout(1000);
    const spare = await hosted.spareHeight();
    const messages = await hosted.messages();
    await hosted.page.screenshot({ path: `${OUT}/mcp-player.png`, fullPage: true });
    await hosted.close();
    check(
      'mcp: the player initializes with its host',
      messages.includes('ui/initialize') && messages.includes('ui/notifications/initialized'),
      messages,
    );
    check('mcp: the player is as tall as its embed', spare === 0, spare);
  },
};
