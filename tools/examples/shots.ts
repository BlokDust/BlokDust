// Screenshots of the examples in the built app, each in a palette unlike the last one taken, so
// that shared images differ from each other.
import { existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { extname, join, resolve } from 'node:path';
import { chromium } from 'playwright';
import { encodePatchToken } from '../../shared/patchToken.ts';
import { THEMES } from '../../web/src/generated/palettes.gen.ts';
import type { Example } from './list.ts';
import { readPatch } from './list.ts';

const DIST = resolve('web/dist');
export const SHOTS = resolve('glossary/public/guide-media/examples');
const VIEWPORT = { width: 1280, height: 800 };
/** Long enough for the patch to load and its first particles to fly. */
const SETTLE_MS = 5000;
const TYPES: Record<string, string> = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
  '.png': 'image/png',
};

/** A theme other than `avoid`, picked at random. */
export function freshTheme(avoid: number[]): number {
  const choices = THEMES.map((_, index) => index).filter((index) => !avoid.includes(index));
  return choices[Math.floor(Math.random() * choices.length)] ?? 0;
}

export async function takeShots(
  list: Example[],
  themes: Record<string, number>,
): Promise<string[]> {
  if (!existsSync(join(DIST, 'index.html')))
    throw new Error('web/dist missing: run `pnpm web:build`');
  mkdirSync(SHOTS, { recursive: true });
  const server = createServer((req, res) => {
    let file = join(DIST, decodeURIComponent((req.url ?? '/').split('?')[0]));
    if (!file.startsWith(DIST) || !existsSync(file) || statSync(file).isDirectory())
      file = join(DIST, 'index.html');
    res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
    res.end(readFileSync(file));
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const { port } = server.address() as AddressInfo;
  const browser = await chromium.launch({
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  });
  const written: string[] = [];
  let last = -1;
  try {
    for (const example of list) {
      const theme = freshTheme([last, themes[example.slug] ?? -1]);
      const page = await browser.newPage({ viewport: VIEWPORT });
      const token = await encodePatchToken(readPatch(example.slug));
      await page.goto(`http://127.0.0.1:${port}/?c=${token}&theme=${theme}`);
      await page.waitForTimeout(SETTLE_MS);
      const out = join(SHOTS, `${example.slug}.jpg`);
      await page.screenshot({ path: out, type: 'jpeg', quality: 82 });
      await page.close();
      themes[example.slug] = theme;
      last = theme;
      written.push(out);
    }
  } finally {
    await browser.close();
    server.close();
  }
  return written;
}
