// SPEC-SHARING-MCP R7: what an MCP Apps host gets from a served /mcp for show_patch.
import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';

import { PLAYER_URI } from './player.ts';

export interface ShownPatch {
  playerHtml: string;
  playerMeta: unknown;
  toolResult: unknown;
}

export async function showOverHttp(endpoint: string, patch: unknown): Promise<ShownPatch> {
  const client = new Client({ name: 'bd mcp preview', version: '1.0.0' });
  await client.connect(new StreamableHTTPClientTransport(new URL(endpoint)));
  try {
    const tools = await client.listTools();
    const show = tools.tools.find((tool) => tool.name === 'show_patch');
    const uri = (show?._meta?.ui as { resourceUri?: string } | undefined)?.resourceUri;
    if (uri !== PLAYER_URI) throw new Error(`show_patch names no player (${String(uri)})`);
    const resource = await client.readResource({ uri });
    const content = resource.contents.at(0);
    if (!content || !('text' in content)) throw new Error('the player resource has no HTML');
    const toolResult = await client.callTool({ name: 'show_patch', arguments: { patch } });
    return { playerHtml: content.text, playerMeta: content._meta, toolResult };
  } finally {
    await client.close();
  }
}
