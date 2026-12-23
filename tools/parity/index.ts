// bd parity: the engine against an earlier commit's, bit for bit.
//   pnpm bd parity check [--ref origin/main] [--seeds 500] [--first 1]
//   pnpm bd parity bench [--ref origin/main]
import { spawnSync } from 'node:child_process';
import { buildCandidate, buildReference } from './builds.ts';
import { benchWasm, checkWasm } from './wasm.ts';

const args = process.argv.slice(2);
const valueAfter = (flag: string, fallback: string) => {
  const index = args.indexOf(flag);
  return index === -1 ? fallback : (args[index + 1] ?? fallback);
};

function runNative(runner: string, values: string[]): unknown {
  const result = spawnSync(runner, values, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    maxBuffer: 1 << 28,
  });
  if (result.status !== 0) process.exit(1);
  return JSON.parse(result.stdout) as unknown;
}

const mode = args[0];
if (mode !== 'check' && mode !== 'bench') {
  console.error('usage: pnpm bd parity check [--ref r] [--seeds n] [--first n] | bench [--ref r]');
  process.exit(2);
}
const reference = buildReference(valueAfter('--ref', 'origin/main'));
const candidate = buildCandidate();
const libraries = [reference.libraries.join(','), candidate.libraries.join(',')];
const native = runNative(
  candidate.runner,
  mode === 'check'
    ? [mode, ...libraries, valueAfter('--seeds', '500'), valueAfter('--first', '1')]
    : [mode, ...libraries],
);
const { wasm } = reference;
if (mode === 'bench') {
  const pages = benchWasm(wasm, candidate.wasm);
  console.log(JSON.stringify({ ref: reference.commit, native, wasm: pages }, null, 2));
} else {
  const { fixtures, different } = checkWasm(wasm, candidate.wasm);
  console.log(JSON.stringify({ ref: reference.commit, native, wasm: { fixtures, different } }));
  if (different.length > 0) process.exit(1);
}
