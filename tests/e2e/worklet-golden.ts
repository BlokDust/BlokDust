// pnpm test:worklet (after wasm + web builds): golden fixtures through the real AudioWorklet match
// native bit for bit; the web plays MIDI on ticks, so MIDI off the tick grid is skipped.
import { readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { chromium } from 'playwright';
import { midiOnTicks, type FixtureMidi } from '../../web/src/input/fixtureMidi.ts';
import { serveDist } from './serve.ts';

const { url, server } = await serveDist();
const browser = await chromium.launch();
const results: { name: string; ok: boolean; browser?: string; native: string; error?: string }[] =
  [];
const skipped: string[] = [];
try {
  const page = await browser.newPage();
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(`${url}/golden.html`);
  await page.waitForFunction(() => document.title.includes('(ready)'));
  for (const file of readdirSync('tests/golden')
    .filter((name) => name.endsWith('.json'))
    .sort()) {
    const fixture = JSON.parse(readFileSync(join('tests/golden', file), 'utf8')) as {
      render?: { sampleRate?: number };
      midi?: FixtureMidi;
    };
    if (fixture.midi && !midiOnTicks(fixture.midi, fixture.render?.sampleRate ?? 48000)) {
      skipped.push(basename(file, '.json'));
      continue;
    }
    const expected = JSON.parse(readFileSync(join('tests/golden/expected', file), 'utf8')) as {
      audioHash: string;
    };
    const native = expected.audioHash;
    try {
      const rendered = await page.evaluate((fx) => {
        if (!window.renderGolden) throw new Error('golden.html has no renderGolden');
        return window.renderGolden(fx);
      }, fixture);
      results.push({
        name: basename(file, '.json'),
        ok: rendered.audioHash === native,
        browser: rendered.audioHash,
        native,
      });
    } catch (error) {
      results.push({ name: basename(file, '.json'), ok: false, native, error: String(error) });
    }
  }
  if (errors.length)
    results.push({ name: 'page', ok: false, native: '', error: errors.join('; ') });
} finally {
  await browser.close();
  server.close();
}
for (const result of results.filter((each) => !each.ok))
  console.error(`MISMATCH ${JSON.stringify(result)}`);
console.log(
  JSON.stringify({
    fixtures: results.length,
    identical: results.filter((result) => result.ok).length,
    skipped,
  }),
);
if (results.some((result) => !result.ok)) process.exit(1);
