// bd parity: the engine against an earlier commit's, bit for bit (usage: tool.json).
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
  console.error(
    'usage: pnpm bd parity check [--ref r] [--seeds n] [--first n] | bench [--ref r]; either [--native-only]',
  );
  process.exit(2);
}
const nativeOnly = args.includes('--native-only');
const reference = buildReference(valueAfter('--ref', 'origin/main'), nativeOnly);
const candidate = buildCandidate(nativeOnly);
const libraries = [reference.libraries.join(','), candidate.libraries.join(',')];
const native = runNative(
  candidate.runner,
  mode === 'check'
    ? [mode, ...libraries, valueAfter('--seeds', '500'), valueAfter('--first', '1')]
    : [mode, ...libraries],
);

function compareWasm() {
  if (nativeOnly) return 'skipped (--native-only)';
  if (!reference.wasm || !candidate.wasm) throw new Error('no WASM to compare');
  if (mode === 'bench') return benchWasm(reference.wasm, candidate.wasm);
  const result = checkWasm(reference.wasm, candidate.wasm);
  if (result.fixtures === 0 || result.different.length > 0) process.exitCode = 1;
  return result;
}

const report = { ref: reference.commit, native, wasm: compareWasm() };
console.log(JSON.stringify(report, null, mode === 'bench' ? 2 : undefined));
