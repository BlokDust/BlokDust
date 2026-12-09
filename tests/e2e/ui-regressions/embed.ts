// ui-regressions: the embed player (/embed/<id>, SPEC-SHARING-BACKEND R11).
import { readFileSync } from 'node:fs';
import { OUT, browser, maxChange, type RegressionTest, url } from './harness.ts';
import type { Patch } from '../../../web/src/patch/loadPatch.ts';
import { encodePatch } from '../../../web/src/patch/share.ts';
import { GUIDE_EXAMPLE } from '../../../mcp/src/guide.ts';

export const embedTests: Record<string, RegressionTest> = {
  async 'embed-keeps-animating'(errors) {
    const golden = JSON.parse(
      readFileSync(new URL('../../golden/laser-strike.json', import.meta.url), 'utf8'),
    ) as { patch: Patch };
    const token = await encodePatch(golden.patch);
    const page = await browser.newPage({ viewport: { width: 800, height: 450 } });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.route(`${url}/index.html`, async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    });
    await page.goto(`${url}/index.html`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    await page.waitForTimeout(1500);
    const change = await maxChange(page, { x: 0, y: 0, width: 800, height: 450 }, 400);
    await page.screenshot({ path: `${OUT}/embed-keeps-animating.png` });
    await page.close();
    return [change > 0, { change }];
  },
  /** SPEC-SHARING-BACKEND R11: stop puts a playing embed back to its first state. */
  async 'embed-stop-returns-to-play'(errors) {
    const token = await encodePatch(GUIDE_EXAMPLE);
    const page = await browser.newPage({ viewport: { width: 672, height: 420 } });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.route(`${url}/index.html`, async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    });
    await page.goto(`${url}/index.html`);
    await page.waitForFunction(() => window.__bd_probe);
    const stop = page.locator('#stop-blokdust');
    const hiddenBeforePlay = !(await stop.isVisible());
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    await stop.waitFor({ state: 'visible', timeout: 5000 }).catch(() => {});
    const shownWhilePlaying = await stop.isVisible();
    await page.screenshot({ path: `${OUT}/embed-stop-playing.png` });
    if (shownWhilePlaying) await stop.click();
    await page.waitForSelector('#start', { state: 'visible', timeout: 10000 }).catch(() => {});
    await page.waitForFunction(() => window.__bd_probe).catch(() => {});
    const waiting = await page.locator('#start').isVisible();
    const started = await page.evaluate(() => window.__bd_probe.state.started);
    const hiddenAfterStop = !(await stop.isVisible());
    await page.screenshot({ path: `${OUT}/embed-stop-stopped.png` });
    await page.close();
    return [
      hiddenBeforePlay && shownWhilePlaying && waiting && !started && hiddenAfterStop,
      { hiddenBeforePlay, shownWhilePlaying, waiting, started, hiddenAfterStop },
    ];
  },
  /** SPEC-SHARING-BACKEND R11: Space on a focused stop button stops, not the power switch. */
  async 'embed-stop-by-keyboard'(errors) {
    const token = await encodePatch(GUIDE_EXAMPLE);
    const page = await browser.newPage({ viewport: { width: 672, height: 420 } });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.route(`${url}/index.html`, async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    });
    await page.goto(`${url}/index.html`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    const stop = page.locator('#stop-blokdust');
    await stop.waitFor({ state: 'visible', timeout: 5000 });
    await stop.focus();
    await page.keyboard.press('Space');
    const waiting = await page
      .locator('#start')
      .waitFor({ state: 'visible', timeout: 5000 })
      .then(() => true)
      .catch(() => false);
    await page.close();
    return [waiting, { waiting }];
  },
  /** SPEC-PATCH-FORMAT-V2 R2a: a patch saved without a view opens with its blocks filling the
   * window, closer than the default zoom when they fit. */
  async 'patch-without-view-fits'(errors) {
    const token = await encodePatch(GUIDE_EXAMPLE);
    const viewport = { width: 672, height: 420 };
    const page = await browser.newPage({ viewport });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.route(`${url}/index.html`, async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    });
    await page.goto(`${url}/index.html`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.waitForTimeout(1000);
    const points = await page.evaluate(() =>
      window.__bd_probe.state.blocks.map((block) => window.__bd_probe.blockPoint(block.id)),
    );
    await page.screenshot({ path: `${OUT}/patch-without-view-fits.png` });
    await page.close();
    const ys = points.map((point) => point?.[1] ?? Number.NaN);
    const xs = points.map((point) => point?.[0] ?? Number.NaN);
    const inside =
      xs.every((x) => x > 0 && x < viewport.width) && ys.every((y) => y > 0 && y < viewport.height);
    const filled = (Math.max(...ys) - Math.min(...ys)) / viewport.height;
    return [inside && filled > 0.55, { inside, filled, points }];
  },
  /** The embed's OPEN IN BLOKDUST link sits in the corner: as far from the bottom as the right. */
  async 'embed-link-in-corner'(errors) {
    const token = await encodePatch(GUIDE_EXAMPLE);
    const viewport = { width: 672, height: 420 };
    const page = await browser.newPage({ viewport });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.route(`${url}/index.html`, async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    });
    await page.goto(`${url}/index.html`);
    await page.waitForSelector('#open-in-blokdust');
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(500);
    const clip = { x: viewport.width - 200, y: viewport.height - 40, width: 200, height: 40 };
    const { PNG } = await import('pngjs');
    const png = PNG.sync.read(await page.screenshot({ clip }));
    let right = -1,
      bottom = -1;
    for (let y = 0; y < png.height; y++)
      for (let x = 0; x < png.width; x++) {
        const i = (y * png.width + x) * 4;
        if (png.data[i] + png.data[i + 1] + png.data[i + 2] > 3 * 140) {
          right = Math.max(right, x);
          bottom = Math.max(bottom, y);
        }
      }
    await page.screenshot({ path: `${OUT}/embed-link-in-corner.png`, clip });
    await page.close();
    const gapRight = png.width - 1 - right,
      gapBottom = png.height - 1 - bottom;
    return [right >= 0 && Math.abs(gapRight - gapBottom) <= 1, { gapRight, gapBottom }];
  },
};
