// Both WASM engines on every golden fixture, as the web page runs them.
import { readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { renderWasm, type Fixture } from '../wasm/render.ts';

const GOLDEN = 'tests/golden';
const BLOCKS = [128, 77];
const RUNS = 5;

const load = (path: string) => new WebAssembly.Module(readFileSync(path));

function fixtures(): { name: string; fixture: Fixture }[] {
  const files = readdirSync(GOLDEN).filter((file) => file.endsWith('.json'));
  return files.sort().map((file) => ({
    name: basename(file, '.json'),
    fixture: JSON.parse(readFileSync(join(GOLDEN, file), 'utf8')) as Fixture,
  }));
}

export function checkWasm(reference: string | undefined, candidate: string | undefined) {
  if (!reference || !candidate) return { fixtures: 0, different: [] };
  const modules = [load(reference), load(candidate)];
  const every = fixtures();
  const different = every.filter(({ fixture }) =>
    BLOCKS.some((block) => {
      const [want, got] = modules.map((module) => renderWasm(module, fixture, block));
      return JSON.stringify(want) !== JSON.stringify(got);
    }),
  );
  return { fixtures: every.length, different: different.map(({ name }) => name) };
}

/** Milliseconds, best of several runs that take turns so the machine treats both alike. */
export function benchWasm(reference: string | undefined, candidate: string | undefined) {
  if (!reference || !candidate) return [];
  const modules = [load(reference), load(candidate)];
  return fixtures().map(({ name, fixture }) => {
    const best = [Infinity, Infinity];
    for (let run = 0; run < RUNS; run++) {
      modules.forEach((module, side) => {
        const start = performance.now();
        renderWasm(module, fixture);
        best[side] = Math.min(best[side] ?? Infinity, performance.now() - start);
      });
    }
    const [before = 0, after = 0] = best.map((ms) => +ms.toFixed(1));
    return { name, reference: before, candidate: after, ratio: +(after / before).toFixed(3) };
  });
}
