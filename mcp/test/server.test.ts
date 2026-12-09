import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  Client,
  InMemoryTransport,
  StreamableHTTPClientTransport,
} from '@modelcontextprotocol/client';
import { createMcpHandler } from '@modelcontextprotocol/server';

import { createServer } from '../src/server.ts';
import { CATALOGUE } from '../src/generated/catalogue.gen.ts';
import { GUIDE_EXAMPLE } from '../src/guide.ts';
import { validatePatch } from '../src/validate.ts';
import { engineModule } from './engineModule.ts';

const engine = engineModule();
const SITE = 'https://blokdust.example';
const options = { engine, site: SITE };

async function inMemoryClient() {
  const [clientSide, serverSide] = InMemoryTransport.createLinkedPair();
  await createServer(options).connect(serverSide);
  const client = new Client({ name: 'test', version: '1.0.0' });
  await client.connect(clientSide);
  return client;
}

async function httpClient() {
  const handler = createMcpHandler(() => createServer(options));
  const client = new Client({ name: 'test', version: '1.0.0' });
  await client.connect(
    new StreamableHTTPClientTransport(new URL(`${SITE}/mcp`), {
      fetch: (input, init) => handler.fetch(new Request(input, init)),
    }),
  );
  return client;
}

async function surface(client: Client) {
  const [tools, resources, templates, prompts] = await Promise.all([
    client.listTools(),
    client.listResources(),
    client.listResourceTemplates(),
    client.listPrompts(),
  ]);
  return {
    tools: tools.tools.map((tool) => tool.name).sort(),
    resources: resources.resources.map((resource) => resource.uri).sort(),
    templates: templates.resourceTemplates.map((template) => template.uriTemplate),
    prompts: prompts.prompts.map((prompt) => prompt.name),
  };
}

const text = (result: { contents: unknown[] }) =>
  result.contents.map((content) => (content as { text?: string }).text ?? '').join('');

void test('SPEC-SHARING-MCP R1: stdio-style and HTTP serve the same resources, tools and prompt', async () => {
  const local = await surface(await inMemoryClient());
  assert.deepEqual(local.tools, ['find_blocks', 'layout_patch', 'show_patch', 'validate_patch']);
  assert.deepEqual(local.prompts, ['make_patch']);
  assert.deepEqual(await surface(await httpClient()), local);
});

void test('SPEC-SHARING-MCP R3: the guide and catalogue carry every catchment from the manifests', async () => {
  const client = await inMemoryClient();
  const guide = text(await client.readResource({ uri: 'blokdust://guide' }));
  for (const heading of ['Grid', 'Connections', 'Power', 'Chains', 'LFO', 'Samples', 'Example'])
    assert.match(guide, new RegExp(`## .*${heading}`, 'i'), heading);
  const catalogue = text(await client.readResource({ uri: 'blokdust://blocks' }));
  for (const block of CATALOGUE) assert.ok(catalogue.includes(`| ${block.id} |`), block.id);
  const reverb = text(await client.readResource({ uri: 'blokdust://blocks/fx.reverb' }));
  assert.match(reverb, /catchment.*6/i);
  assert.match(reverb, /roomSize/);
});

void test("SPEC-SHARING-MCP R3: the guide's example is a valid patch with no warnings", async () => {
  const report = await validatePatch(engine, GUIDE_EXAMPLE, { site: SITE });
  assert.deepEqual([report.errors, report.warnings], [[], []]);
});

void test('SPEC-SHARING-MCP R4 R5 R6: tools answer with structured results', async () => {
  const client = await inMemoryClient();
  const found = await client.callTool({ name: 'find_blocks', arguments: { param: 'frequency' } });
  assert.ok((found.structuredContent as { blocks: unknown[] }).blocks.length > 1);
  const checked = await client.callTool({
    name: 'validate_patch',
    arguments: { patch: GUIDE_EXAMPLE },
  });
  assert.equal((checked.structuredContent as { valid: boolean }).valid, true);
  const laid = await client.callTool({
    name: 'layout_patch',
    arguments: {
      blocks: [
        { id: 'power', type: 'power.power' },
        { id: 'tone', type: 'source.tone' },
      ],
      connections: [['power', 'tone']],
    },
  });
  assert.match(String((laid.structuredContent as { link?: string }).link), /\?c=p/);
});

void test('SPEC-SHARING-MCP R7: show_patch plays in an MCP App and always gives the link', async () => {
  const client = await inMemoryClient();
  const tools = await client.listTools();
  const show = tools.tools.find((tool) => tool.name === 'show_patch');
  const uri = (show?._meta?.ui as { resourceUri?: string } | undefined)?.resourceUri ?? '';
  assert.match(uri, /^ui:\/\//);
  const player = await client.readResource({ uri });
  const content = player.contents[0] as {
    mimeType?: string;
    text?: string;
    _meta?: { ui?: { csp?: { frameDomains?: string[] } } };
  };
  assert.equal(content.mimeType, 'text/html;profile=mcp-app');
  assert.deepEqual(content._meta?.ui?.csp?.frameDomains, [SITE]);
  assert.match(content.text ?? '', /ui\/initialize/);
  const shown = await client.callTool({ name: 'show_patch', arguments: { patch: GUIDE_EXAMPLE } });
  const result = shown.structuredContent as { link: string; embed: string };
  assert.ok(result.link.startsWith(`${SITE}/?c=p`));
  assert.ok(result.embed.startsWith(`${SITE}/embed/p`));
  assert.ok(JSON.stringify(shown.content).includes(result.link));
});

void test('SPEC-SHARING-MCP R7: show_patch refuses a patch with errors', async () => {
  const client = await inMemoryClient();
  const shown = await client.callTool({
    name: 'show_patch',
    arguments: {
      patch: {
        format: 'blokdust.patch',
        version: 2,
        blocks: [{ id: 'x', type: 'fx.nope', x: 0, y: 0 }],
      },
    },
  });
  assert.equal(shown.isError, true);
  assert.match(JSON.stringify(shown.content), /unknown block type/);
});

void test('SPEC-SHARING-MCP R8: make_patch leads from the idea through validation to show_patch', async () => {
  const client = await inMemoryClient();
  const prompt = await client.getPrompt({
    name: 'make_patch',
    arguments: { idea: 'dreamy synth with a slow filter' },
  });
  const body = JSON.stringify(prompt.messages);
  assert.match(body, /dreamy synth with a slow filter/);
  const order = [
    'blokdust://guide',
    'find_blocks',
    'layout_patch',
    'validate_patch',
    'show_patch',
  ].map((step) => body.indexOf(step));
  assert.ok(
    order.every((index) => index >= 0),
    JSON.stringify(order),
  );
  assert.deepEqual(
    [...order].sort((a, b) => a - b),
    order,
  );
});
