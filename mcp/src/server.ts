// One server definition for every transport.
import { McpServer, ResourceTemplate } from '@modelcontextprotocol/server';
import * as z from 'zod/v4';

import { blockById, findBlocks } from './catalogue.ts';
import { blockMarkdown, catalogueMarkdown, guideMarkdown } from './guide.ts';
import { layoutPatch } from './layout.ts';
import { embedLink } from './links.ts';
import { PLAYER_URI, playerHtml } from './player.ts';
import { validatePatch } from './validate.ts';

export interface ServerOptions {
  engine: WebAssembly.Module;
  /** The site links and the player point at. */
  site: string;
}

const MCP_APP_MIME = 'text/html;profile=mcp-app';
const READ_ONLY = { readOnlyHint: true, openWorldHint: false } as const;

const KINDS = [
  'audio-source',
  'pre-effect',
  'post-effect',
  'modulator',
  'power-source',
  'power-effect',
  'logic',
  'controller',
  'listener',
  'gate',
  'path',
  'void',
] as const;

const patchInput = z
  .union([z.record(z.string(), z.unknown()), z.string()])
  .describe('The patch JSON (an object, or a string holding it)');
const pairs = z.array(z.tuple([z.string(), z.string()]));

const readPatch = (patch: Record<string, unknown> | string): unknown => {
  if (typeof patch !== 'string') return patch;
  try {
    return JSON.parse(patch);
  } catch {
    return patch;
  }
};

const answer = (data: object, isError = false) => ({
  content: [{ type: 'text' as const, text: JSON.stringify(data) }],
  structuredContent: data as Record<string, unknown>,
  ...(isError ? { isError } : {}),
});

const INSTRUCTIONS = `BlokDust makes music from blocks that connect by being close together on a grid.
Read blokdust://guide before making a patch: it explains the grid, connections, power and effect order.
Make patches with find_blocks, layout_patch and validate_patch, then show_patch to play one in the chat.`;

function registerResources(server: McpServer, options: ServerOptions) {
  server.registerResource(
    'guide',
    'blokdust://guide',
    {
      title: 'How to make a BlokDust patch',
      description:
        'The patch format, the grid, how close blocks must be to connect, power, effect order, LFOs',
      mimeType: 'text/markdown',
    },
    (uri) => ({
      contents: [{ uri: uri.href, mimeType: 'text/markdown', text: guideMarkdown(options.engine) }],
    }),
  );
  server.registerResource(
    'blocks',
    'blokdust://blocks',
    {
      title: 'Every BlokDust block',
      description:
        'Each block with its kind, catchment (how far it reaches to connect) and what it does',
      mimeType: 'text/markdown',
    },
    (uri) => ({
      contents: [{ uri: uri.href, mimeType: 'text/markdown', text: catalogueMarkdown() }],
    }),
  );
  server.registerResource(
    'block',
    new ResourceTemplate('blokdust://blocks/{id}', { list: undefined }),
    {
      title: 'One BlokDust block',
      description: "A block's params with defaults, ranges, units and descriptions",
      mimeType: 'text/markdown',
    },
    (uri, variables) => {
      const block = blockById(String(variables.id));
      if (!block) throw new Error(`no block ${String(variables.id)}`);
      return {
        contents: [{ uri: uri.href, mimeType: 'text/markdown', text: blockMarkdown(block) }],
      };
    },
  );
  server.registerResource(
    'player',
    PLAYER_URI,
    { title: 'BlokDust player', description: 'Plays a patch in the chat', mimeType: MCP_APP_MIME },
    (uri) => ({
      contents: [
        {
          uri: uri.href,
          mimeType: MCP_APP_MIME,
          text: playerHtml(options.site),
          _meta: { ui: { csp: { frameDomains: [options.site] }, prefersBorder: false } },
        },
      ],
    }),
  );
}

function registerTools(server: McpServer, options: ServerOptions) {
  server.registerTool(
    'find_blocks',
    {
      title: 'Find blocks',
      description:
        'Find BlokDust blocks in one call. Every filter given must match: text (in id, name, description), kind, category, param (in a param key, label or description, e.g. "frequency"), ids. detail "full" adds every param with default, range, unit and description.',
      inputSchema: z.object({
        text: z.string().optional(),
        kind: z.enum(KINDS).optional(),
        category: z.enum(['source', 'effect', 'power', 'interaction']).optional(),
        param: z.string().optional(),
        ids: z.array(z.string()).optional(),
        detail: z.enum(['summary', 'full']).optional(),
      }),
      annotations: READ_ONLY,
    },
    (filter) => answer(findBlocks(filter)),
  );
  server.registerTool(
    'validate_patch',
    {
      title: 'Validate a patch',
      description:
        "Check a patch in the real BlokDust engine. Returns errors (fix these), warnings (silent sources, emitters that never fire, overlaps), the connections the engine made with each pair's distance and catchment, and, given `intended` pairs, which are missing or unexpected and why. A patch without errors comes back with its share link.",
      inputSchema: z.object({
        patch: patchInput,
        intended: pairs.optional().describe('Pairs of block ids that should connect'),
      }),
      annotations: READ_ONLY,
    },
    async ({ patch, intended }) =>
      answer(
        await validatePatch(options.engine, readPatch(patch), { site: options.site, intended }),
      ),
  );
  server.registerTool(
    'layout_patch',
    {
      title: 'Lay out a patch',
      description:
        'Place blocks on the grid so the engine connects exactly the pairs given, in that order (the order sets effect order). `hits` aims Emitters or Lasers at blocks. Returns the patch, what connected, what could not, and the share link. Params are optional per block.',
      inputSchema: z.object({
        blocks: z.array(
          z.object({
            id: z.string(),
            type: z.string().describe('A block id such as "source.tone"'),
            params: z.record(z.string(), z.unknown()).optional(),
          }),
        ),
        connections: pairs.describe('Pairs of block ids that should connect, oldest first'),
        hits: pairs
          .optional()
          .describe(
            '[emitter or laser id, target id] pairs to aim; each aims at one block, the last given',
          ),
        tempo: z.number().optional(),
        title: z.string().optional(),
        labels: z
          .array(
            z.object({
              text: z.string().describe('Short words, one line, shown in capitals'),
              near: z.string().describe('The block the label sits beside'),
              side: z.enum(['above', 'below', 'left', 'right']).optional(),
            }),
          )
          .optional()
          .describe('Words on the stage that explain the patch, each beside a block'),
      }),
      annotations: READ_ONLY,
    },
    async (request) => {
      try {
        return answer(await layoutPatch(options.engine, request, { site: options.site }));
      } catch (error) {
        return answer({ error: (error as Error).message }, true);
      }
    },
  );
  server.registerTool(
    'show_patch',
    {
      title: 'Play a patch',
      description:
        'Play a valid patch in the chat and return its share link (give the link to the user too). Refuses a patch with errors: run validate_patch first.',
      inputSchema: z.object({ patch: patchInput }),
      annotations: READ_ONLY,
      _meta: { ui: { resourceUri: PLAYER_URI }, 'ui/resourceUri': PLAYER_URI },
    },
    async ({ patch }) => {
      const input = readPatch(patch);
      const report = await validatePatch(options.engine, input, { site: options.site });
      if (!report.link) return answer({ errors: report.errors }, true);
      const embed = await embedLink(options.site, input);
      return {
        content: [{ type: 'text' as const, text: `Open it in BlokDust: ${report.link}` }],
        structuredContent: { link: report.link, embed, warnings: report.warnings },
      };
    },
  );
}

function registerPrompt(server: McpServer) {
  server.registerPrompt(
    'make_patch',
    {
      title: 'Make a patch',
      description: 'Turn an idea into a BlokDust patch that plays in the chat',
      argsSchema: z.object({
        idea: z
          .string()
          .describe('What it should sound like, e.g. "dreamy synth with a slow filter"'),
      }),
    },
    ({ idea }) => ({
      messages: [
        {
          role: 'user',
          content: {
            type: 'text',
            text: `Make a BlokDust patch: "${idea}".

1. Read the resource blokdust://guide first: blocks connect only by distance, effects never connect to each other,
   and sources are silent until something powers them.
2. Choose blocks with find_blocks (filter by text, kind or param; detail "full" for their params). Set params from the
   idea, in the units each description gives.
3. Call layout_patch with the blocks, the pairs that should connect (a source's effects in the order the sound passes
   through them) and any hits for Emitters or Lasers.
4. Call validate_patch on the patch. Fix every error and any warning you didn't intend, then validate again.
5. Call show_patch to play it, and tell the user what you made and give them the link.`,
          },
        },
      ],
    }),
  );
}

export function createServer(options: ServerOptions): McpServer {
  const server = new McpServer(
    { name: 'blokdust', version: '1.0.0' },
    { instructions: INSTRUCTIONS },
  );
  registerResources(server, options);
  registerTools(server, options);
  registerPrompt(server);
  return server;
}
