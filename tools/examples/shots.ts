// Pictures of the examples from the built app, playing, without menus or labels: a wide banner
// and a square tile, each in a palette unlike the last one taken, so that shared images differ.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { extname, join, resolve } from 'node:path';
import { chromium } from 'playwright';
import { encodePatchToken } from '../../shared/patchToken.ts';
import { THEMES } from '../../web/src/generated/palettes.gen.ts';
import type { Example } from './list.ts';
import { readPatch } from './list.ts';

interface ProbeWindow {
  __bd_probe: { thumbnail: (width: number, height: number, focus?: string[]) => string };
}

const DIST = resolve('web/dist');
export const SHOTS = resolve('glossary/public/guide-media/examples');
const VIEWPORT = { width: 1600, height: 1000 };
const BANNER = { width: 1800, height: 450 };
const TILE = { width: 600, height: 600 };
/** Long enough for the patch to start and its particles to fly. */
const SETTLE_MS = 4000;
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

/** Widths of banner window tried, in grid cells; a narrower one shows its blocks larger. */
const BANNER_WIDTHS = [16, 20, 24, 28, 32, 36, 40];
/** How much a block counts against a wider window. */
const WIDTH_COST = 0.12;

/** The blocks of the 4:1 band that holds the most of them, for a banner that crops none. */
export function bannerFocus(blocks: { id: string; x?: number; y?: number }[]): string[] {
  const points = blocks.map((block) => ({ id: block.id, x: block.x ?? 0, y: block.y ?? 0 }));
  let best: { score: number; ids: string[] } = { score: -Infinity, ids: [] };
  for (const width of BANNER_WIDTHS)
    for (const left of points)
      for (const top of points) {
        const height = width / 4,
          ids = points
            .filter(
              (point) =>
                point.x >= left.x &&
                point.x <= left.x + width &&
                point.y >= top.y &&
                point.y <= top.y + height,
            )
            .map((point) => point.id),
          score = ids.length - width * WIDTH_COST;
        if (score > best.score) best = { score, ids };
      }
  return best.ids;
}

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
      const page = await browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: 2 });
      const { view: _view, labels: _labels, ...blocksOnly } = readPatch(example.slug);
      const token = await encodePatchToken(blocksOnly);
      await page.goto(`http://127.0.0.1:${port}/?c=${token}&theme=${theme}`);
      await page.waitForFunction(() => (window as Partial<ProbeWindow>).__bd_probe);
      await page.click('#start');
      await page.waitForTimeout(SETTLE_MS);
      const banner = example.hero ?? bannerFocus(blocksOnly.blocks);
      for (const [name, size, focus] of [
        [`${example.slug}.jpg`, BANNER, banner],
        [`${example.slug}-tile.jpg`, TILE, undefined],
      ] as const) {
        const dataUrl = await page.evaluate(
          ({ width, height, focus }) =>
            (window as unknown as ProbeWindow).__bd_probe.thumbnail(width, height, focus),
          { ...size, focus },
        );
        const out = join(SHOTS, name);
        writeFileSync(out, Buffer.from(dataUrl.split(',')[1], 'base64'));
        written.push(out);
      }
      await page.close();
      themes[example.slug] = theme;
      last = theme;
    }
  } finally {
    await browser.close();
    server.close();
  }
  return written;
}
