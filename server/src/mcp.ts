// SPEC-SHARING-MCP R1a: the public MCP endpoint. Stateless, no sign-in, nothing stored.
import engine from '../../web/public/blokdust.wasm';
import { mcpFetch } from '../../mcp/src/http.ts';
import type { Env } from './env.ts';
import { errorResponse, HttpError, limit, publicBase } from './http.ts';

const CORS = {
  'access-control-allow-origin': '*',
  'access-control-allow-methods': 'GET, POST, DELETE, OPTIONS',
  'access-control-allow-headers':
    'content-type, accept, authorization, mcp-session-id, mcp-protocol-version, last-event-id',
  'access-control-expose-headers': 'mcp-session-id, mcp-protocol-version',
};

const handlers = new Map<string, (request: Request) => Promise<Response>>();

async function answer(env: Env, req: Request): Promise<Response> {
  if (!env.MCP_LIMIT) throw new HttpError(503, 'the MCP endpoint has no rate limit configured');
  await limit(env.MCP_LIMIT, req, 'mcp');
  const site = publicBase(env, req);
  let handler = handlers.get(site);
  if (!handler) {
    handler = mcpFetch({ engine, site });
    handlers.set(site, handler);
  }
  return handler(req);
}

export async function mcp(env: Env, req: Request): Promise<Response> {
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
