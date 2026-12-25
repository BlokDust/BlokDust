// bd wasm: the engine as WebAssembly, and proof that it renders what the native one does.
//   pnpm bd wasm build    build/wasm/engine/blokdust.wasm, copied to web/public/
//   pnpm bd wasm test     every tests/golden fixture in Node must hash as the native render does
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { WASM, buildWasm } from '../lib/cargo.ts';
import { renderWasm, type Fixture, type Rendered } from './render.ts';

function build() {
  buildWasm();
  mkdirSync('web/public', { recursive: true });
  copyFileSync(WASM, 'web/public/blokdust.wasm');
  console.error(`built ${WASM} (${readFileSync(WASM).length} bytes) → web/public/blokdust.wasm`);
}

function test() {
  if (!existsSync(WASM)) build();
  const module = new WebAssembly.Module(readFileSync(WASM));
  const results = readdirSync('tests/golden')
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => {
      const name = basename(file, '.json');
      const fixture = JSON.parse(readFileSync(join('tests/golden', file), 'utf8')) as Fixture;
      const exp = JSON.parse(readFileSync(join('tests/golden/expected', file), 'utf8')) as Rendered;
      const runs = [128, 4096].map((b) => renderWasm(module, fixture, b)); // worklet quantum and a large block
      const ok = runs.every(
        (run) =>
          run.audioHash === exp.audioHash &&
          run.eventHash === exp.eventHash &&
          run.eventCount === exp.eventCount,
      );
      return {
        name,
        ok,
        wasm: runs[0],
        native: { audioHash: exp.audioHash, eventHash: exp.eventHash, eventCount: exp.eventCount },
      };
    });
  for (const result of results.filter((each) => !each.ok))
    console.error(
      `MISMATCH ${result.name}: wasm ${JSON.stringify(result.wasm)} native ${JSON.stringify(result.native)}`,
    );
  console.log(
    JSON.stringify({
      fixtures: results.length,
      identical: results.filter((result) => result.ok).length,
      wasmBytes: readFileSync(WASM).length,
    }),
  );
  if (results.some((result) => !result.ok)) process.exit(1);
}

const cmd = process.argv[2];
if (cmd === 'build') build();
else if (cmd === 'test') test();
else {
  console.error('usage: bd wasm build | test');
  process.exit(2);
}
