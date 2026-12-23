// The Rust engine's builds, for every tool that needs one.
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

export const WASM = 'build/wasm/engine/blokdust.wasm';

const WASM_TARGET = 'wasm32-unknown-unknown';

/** Runs cargo in the engine of the checkout at `root`. */
export function cargo(values: string[], root = '.'): void {
  const result = spawnSync('cargo', values, {
    cwd: `${root}/engine`,
    env: { ...process.env, CARGO_TARGET_DIR: resolve(root, 'build/cargo') },
    stdio: ['ignore', 2, 2],
  });
  if (result.error) throw new Error('cargo not found: install Rust from https://rustup.rs');
  if (result.status !== 0) throw new Error(`failed: cargo ${values.join(' ')}`);
}

export function buildWasm(root = '.'): string {
  cargo(
    ['build', '--locked', '--profile', 'wasm', '--target', WASM_TARGET, '-p', 'blokdust-wasm'],
    root,
  );
  const wasm = `${root}/${WASM}`;
  mkdirSync(dirname(wasm), { recursive: true });
  copyFileSync(`${root}/build/cargo/${WASM_TARGET}/wasm/blokdust_wasm.wasm`, wasm);
  return wasm;
}

/** The offline renderer, built with `config`: `release`, or `dev` for a debug build. */
export function buildRenderer(config = 'release'): string {
  cargo(['build', '--quiet', '--locked', '--profile', config, '-p', 'blokdust-render']);
  const suffix = process.platform === 'win32' ? '.exe' : '';
  return `build/cargo/${config === 'dev' ? 'debug' : config}/blokdust_render${suffix}`;
}
