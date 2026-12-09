// SPEC-SHARING-MCP R1a: the public MCP endpoint, its own Worker. Stateless, nothing stored.
import engine from '../../web/public/blokdust.wasm';
import { mcpFetch } from '../../mcp/src/http.ts';
import { MAX_PATCH_BYTES } from '../../shared/patchToken.ts';
import type { Env } from './env.ts';
import { errorResponse, HttpError, limit, publicBase } from './http.ts';

const CORS = {
  'access-control-allow-origin': '*',
  'access-control-allow-methods': 'GET, POST, DELETE, OPTIONS',
  'access-control-allow-headers':
    'content-type, accept, authorization, mcp-session-id, mcp-protocol-version, last-event-id',
  'access-control-expose-headers': 'mcp-session-id, mcp-protocol-version',
};

export interface McpEnv extends Pick<Env, 'PUBLIC_BASE_URL' | 'BASE_PATH'> {
  /** Per IP. */
  MCP_LIMIT?: RateLimit;
  /** Every caller together, so many addresses can't add up to a big bill. */
  MCP_ALL_LIMIT?: RateLimit;
}

const handlers = new Map<string, (request: Request) => Promise<Response>>();

/** One call's patch, even sent as an escaped JSON string, plus its envelope. */
const MAX_BODY_BYTES = 2 * MAX_PATCH_BYTES + 16 * 1024;

/** The body, read no further than the limit. */
async function boundedBody(req: Request): Promise<string> {
  if (Number(req.headers.get('content-length') ?? 0) > MAX_BODY_BYTES)
    throw new HttpError(413, 'request too large');
  const reader: ReadableStreamDefaultReader<Uint8Array> | undefined = req.body?.getReader();
  if (!reader) return '';
  const decoder = new TextDecoder();
  let size = 0;
  let text = '';
  for (let read = await reader.read(); !read.done; read = await reader.read()) {
    size += read.value.byteLength;
    if (size > MAX_BODY_BYTES) {
      await reader.cancel();
      throw new HttpError(413, 'request too large');
    }
    text += decoder.decode(read.value, { stream: true });
  }
  return text + decoder.decode();
}

async function answer(env: McpEnv, req: Request): Promise<Response> {
  if (!env.MCP_LIMIT || !env.MCP_ALL_LIMIT)
    throw new HttpError(503, 'the MCP endpoint has no rate limit configured');
  await limit(env.MCP_LIMIT, req, 'mcp');
  if (!(await env.MCP_ALL_LIMIT.limit({ key: 'mcp' })).success)
    throw new HttpError(503, 'the BlokDust MCP server is busy; try again in a minute');
  let forwarded = req;
  if (req.method === 'POST') {
    const body = await boundedBody(req);
    if (body.trimStart().startsWith('['))
      throw new HttpError(400, 'send one JSON-RPC message per request');
    forwarded = new Request(req, { body });
  }
  const site = publicBase(env, req);
  let handler = handlers.get(site);
  if (!handler) {
    handler = mcpFetch({ engine, site });
    handlers.set(site, handler);
  }
  return handler(forwarded);
}

async function mcp(req: Request, env: McpEnv): Promise<Response> {
  if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: CORS });
  let response: Response;
  try {
    response = await answer(env, req);
  } catch (error) {
    response = errorResponse(error);
  }
  const headers = new Headers(response.headers);
  for (const [name, value] of Object.entries(CORS)) headers.set(name, value);
  return new Response(response.body, { status: response.status, headers });
}

export default { fetch: mcp } satisfies ExportedHandler<McpEnv>;
