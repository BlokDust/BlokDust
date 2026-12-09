import { serveStdio } from '@modelcontextprotocol/server/stdio';

import { nodeOptions } from './node.ts';
import { createServer } from './server.ts';

const options = nodeOptions();
serveStdio(() => createServer(options));
