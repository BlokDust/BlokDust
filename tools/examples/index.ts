// bd examples: check, screenshot, publish or pull the example patches in examples/.
import { readFileSync } from 'node:fs';
import { checkExample } from './check.ts';
import { chosen, published, readPatch, savePublished } from './list.ts';
import { pull, publish } from './publish.ts';
import { takeShots } from './shots.ts';

const args = process.argv.slice(2);
const cmd = args[0];
const envAt = args.indexOf('--env');
const env = envAt >= 0 ? args[envAt + 1] : undefined;
const names = args
  .slice(1)
  .filter((arg, index, all) => !arg.startsWith('--') && all[index - 1] !== '--env');
const SITE = 'https://blokdust.funputs.com';

async function check() {
  const module = new WebAssembly.Module(readFileSync('web/public/blokdust.wasm'));
  let failed = 0;
  const results = [];
  for (const example of chosen(names)) {
    const result = await checkExample(module, readPatch(example.slug), {
      seconds: example.seconds ?? 10,
      keys: example.keys,
      site: SITE,
    });
    if (result.errors.length) failed++;
    results.push({
      slug: example.slug,
      errors: result.errors,
      warnings: result.warnings,
      levels: result.levels,
      peak: result.peak,
    });
    console.error(
      `${result.errors.length ? 'FAIL' : 'ok  '} ${example.slug}${result.errors.map((error) => `\n     ${error}`).join('')}`,
    );
  }
  console.log(JSON.stringify({ checked: results.length, failed, results }, null, 2));
  if (failed) process.exit(1);
}

async function main() {
  if (cmd === 'check') return check();
  if (cmd === 'shots') {
    const state = published();
    const written = await takeShots(chosen(names), state.themes);
    savePublished(state);
    console.log(JSON.stringify({ written }, null, 2));
    return;
  }
  if (cmd === 'publish' || cmd === 'pull') {
    if (env !== 'staging' && env !== 'production')
      throw new Error('--env staging|production required');
    if (cmd === 'pull' && !names.length) throw new Error('name the examples to pull');
    const done =
      cmd === 'publish'
        ? await publish({ env }, chosen(names))
        : await pull({ env }, chosen(names));
    console.log(JSON.stringify({ [cmd]: done }, null, 2));
    return;
  }
  throw new Error(
    'usage: pnpm bd examples check|shots|publish|pull [--env staging|production] [slug…]',
  );
}
main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
});
