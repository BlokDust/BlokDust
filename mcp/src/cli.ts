// The BlokDust MCP server (SPEC-SHARING-MCP) from the command line: `pnpm bd mcp`.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { Client, InMemoryTransport } from '@modelcontextprotocol/client';

import { nodeOptions } from './node.ts';
import { createServer } from './server.ts';

const PATCH_TOOLS = new Set(['validate_patch', 'show_patch']);

function fail(message: string): never {
  console.error(message);
  process.exit(2);
}

function argumentsFor(tool: string, args: string[]): Record<string, unknown> {
  const at = (flag: string) => (args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined);
  const file = at('--file');
  const json = at('--json');
  const given: unknown = file
    ? JSON.parse(readFileSync(resolve(file), 'utf8'))
    : json
      ? JSON.parse(json)
      : {};
  const wrapped = typeof given === 'object' && given !== null && 'patch' in given;
  if (!PATCH_TOOLS.has(tool) || !file || wrapped) return given as Record<string, unknown>;
  return { patch: given };
}

async function inspect(args: string[]) {
  const [clientSide, serverSide] = InMemoryTransport.createLinkedPair();
  await createServer(nodeOptions()).connect(serverSide);
  const client = new Client({ name: 'bd mcp', version: '1.0.0' });
  await client.connect(clientSide);
  const [what, name = '', ...rest] = args;
  if (what === 'list') {
    const [tools, resources, prompts] = await Promise.all([
      client.listTools(),
      client.listResources(),
      client.listPrompts(),
    ]);
    return {
      tools: tools.tools.map((tool) => tool.name),
      resources: resources.resources.map((resource) => resource.uri),
      prompts: prompts.prompts.map((prompt) => prompt.name),
    };
  }
  if (what === 'resource') return client.readResource({ uri: name });
  if (what === 'prompt') return client.getPrompt({ name, arguments: { idea: rest.join(' ') } });
  if (!what)
    fail(
      'usage: bd mcp inspect <tool> [--file f.json | --json {...}] | resource <uri> | prompt <name> <idea> | list',
    );
  const result = await client.callTool({
    name: what,
    arguments: argumentsFor(what, [name, ...rest]),
  });
  if (result.isError) process.exitCode = 1;
  return result.structuredContent ?? result;
}

export async function main([command, ...args]: string[]): Promise<void> {
  if (command === 'stdio') await import('./stdio.ts');
  else if (command === 'inspect') console.log(JSON.stringify(await inspect(args), null, 2));
  else if (command === 'config')
    console.log(
      JSON.stringify(
        {
          mcpServers: {
            blokdust: { command: process.execPath, args: [resolve('mcp/src/stdio.ts')] },
          },
        },
        null,
        2,
      ),
    );
  else fail('usage: bd mcp stdio | inspect … | config');
}
