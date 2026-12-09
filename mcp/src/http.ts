import { createMcpHandler } from '@modelcontextprotocol/server';

import { createServer, type ServerOptions } from './server.ts';

/** Stateless Streamable HTTP, a fresh server per request. */
export const mcpFetch = (options: ServerOptions) => {
  const handler = createMcpHandler(() => createServer(options));
  return (request: Request) => handler.fetch(request);
};
