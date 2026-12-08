import { existsSync, readFileSync } from 'node:fs';

import { DEFAULT_SITE } from './links.ts';
import type { ServerOptions } from './server.ts';

const ENGINE = new URL('../../web/public/blokdust.wasm', import.meta.url);

/** The server's options in Node: the built engine, and BLOKDUST_SITE or the public site. */
export function nodeOptions(): ServerOptions {
  if (!existsSync(ENGINE)) throw new Error('engine WASM missing: run `pnpm bd wasm build`');
  return {
    engine: new WebAssembly.Module(readFileSync(ENGINE)),
    site: process.env.BLOKDUST_SITE ?? DEFAULT_SITE,
  };
}
