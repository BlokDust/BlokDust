import { existsSync, readFileSync } from 'node:fs';

/** The engine as the site serves it (`pnpm bd wasm build` makes it). */
export function engineModule(): WebAssembly.Module {
  const path = new URL('../../web/public/blokdust.wasm', import.meta.url);
  if (!existsSync(path)) throw new Error('engine WASM missing: run `pnpm bd wasm build`');
  return new WebAssembly.Module(readFileSync(path));
}
