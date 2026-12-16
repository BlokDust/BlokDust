// ui-regressions: the embed player (/embed/<id>, SPEC-SHARING-BACKEND R11).
import { readFileSync } from 'node:fs';
import type { Page } from 'playwright';
import { OUT, browser, maxChange, type RegressionTest, url } from './harness.ts';
import type { Patch } from '../../../web/src/patch/loadPatch.ts';
import { encodePatch } from '../../../web/src/patch/share.ts';
import { GUIDE_EXAMPLE } from '../../../mcp/src/guide.ts';

async function openEmbed(
  errors: string[],
  patch: unknown = GUIDE_EXAMPLE,
  search = '',
): Promise<Page> {
  const token = await encodePatch(patch as Patch);
  const page = await browser.newPage({ viewport: { width: 672, height: 420 }, hasTouch: true });
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route(
    (target) => target.pathname === '/index.html',
    async (route) => {
      const response = await route.fetch();
      const html = (await response.text()).replace(
        '<head>',
        `<head><meta name="blokdust-embed" content="${token}">`,
      );
      await route.fulfill({ response, body: html });
    },
  );
  await page.goto(`${url}/index.html${search}`);
  await page.waitForFunction(() => window.__bd_probe);
  return page;
}

async function pauseState(page: Page) {
  await page.waitForTimeout(600);
  return {
    play: await page.locator('#start').isVisible(),
    pause: await page.locator('#pause-blokdust').isVisible(),
    powered: await page.evaluate(() => window.__bd_probe.state.powered.length > 0),
    samePage: await page.evaluate(
      () => (window as unknown as { samePage?: boolean }).samePage === true,
    ),
  };
}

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
  /** SPEC-SHARING-BACKEND R11: pause turns the power off under PLAY; PLAY turns it back on. */
  async 'embed-pause-is-the-power-switch'(errors) {
    const page = await openEmbed(errors);
    const pause = page.locator('#pause-blokdust');
    const hiddenBeforePlay = !(await pause.isVisible());
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.powered.length > 0);
    await page.evaluate(() => ((window as unknown as { samePage: boolean }).samePage = true));
    await pause.click();
    const paused = await pauseState(page);
    await page.screenshot({ path: `${OUT}/embed-paused.png` });
    await page.click('#start');
    const resumed = await pauseState(page);
    await page.screenshot({ path: `${OUT}/embed-resumed.png` });
    await page.close();
    const ok =
      hiddenBeforePlay &&
      paused.play &&
      !paused.pause &&
      !paused.powered &&
      !resumed.play &&
      resumed.pause &&
      resumed.powered &&
      resumed.samePage;
    return [ok, { hiddenBeforePlay, paused, resumed }];
  },
  /** SPEC-SHARING-BACKEND R11: Space pauses and plays the embed like its buttons. */
  async 'embed-space-pauses-and-plays'(errors) {
    const page = await openEmbed(errors);
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.powered.length > 0);
    await page.locator('#pause-blokdust').focus();
    await page.keyboard.press('Space');
    const paused = await pauseState(page);
    await page.keyboard.press('Space');
    const resumed = await pauseState(page);
    await page.close();
    const ok = paused.play && !paused.powered && !resumed.play && resumed.pause && resumed.powered;
    return [ok, { paused, resumed }];
  },
  async 'embed-open-pauses'(errors) {
    const results: Record<string, Awaited<ReturnType<typeof pauseState>>> = {};
    for (const search of ['', '?open=player']) {
      const page = await openEmbed(errors, GUIDE_EXAMPLE, search);
      page.context().on('page', (popup) => void popup.close());
      await page.click('#start');
      await page.waitForFunction(() => window.__bd_probe.state.powered.length > 0);
      await page.click('#open-in-blokdust');
      results[search || 'page'] = await pauseState(page);
      await page.close();
    }
    const ok = Object.values(results).every(
      (state) => state.play && !state.pause && !state.powered,
    );
    return [ok, results];
  },
  /** SPEC-SHARING-BACKEND R11: in the player a block can be dragged and clicked open, but no key,
   * trash or menu deletes or adds one. */
  async 'embed-blocks-move-and-open'(errors) {
    const page = await openEmbed(errors);
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    const blocks = () => page.evaluate(() => window.__bd_probe.state.patch.blocks);
    const before = await blocks();
    const pointOf = (uid: string) =>
      page.evaluate((id) => {
        const probe = window.__bd_probe;
        const point = probe.blockPoint(probe.idOf(id) ?? -1);
        return { x: point?.[0] ?? 0, y: point?.[1] ?? 0 };
      }, uid);
    const at = await pointOf('pad');
    await page.mouse.move(at.x, at.y);
    await page.mouse.down();
    await page.mouse.move(at.x + 60, at.y + 30, { steps: 6 });
    await page.mouse.up();
    const moved = (await blocks()).find((block) => block.id === 'pad');
    const from = before.find((block) => block.id === 'pad');
    const didMove = !!moved && !!from && (moved.x !== from.x || moved.y !== from.y);
    const now = await pointOf('pad');
    await page.mouse.click(now.x, now.y);
    await page.waitForTimeout(800);
    const opened = await page.evaluate(() => window.__bd_probe.scene.OptionsPanel.Scale > 0);
    await page.screenshot({ path: `${OUT}/embed-blocks-move-and-open.png` });
    await page.keyboard.press('Backspace');
    await page.keyboard.press('Delete');
    await page.mouse.move(now.x, now.y);
    await page.mouse.down();
    await page.mouse.move(20, 400, { steps: 8 });
    await page.mouse.up();
    await page.mouse.click(30, 20);
    await page.mouse.click(640, 20);
    await page.waitForTimeout(400);
    const after = await blocks();
    const menus = await page.evaluate(() => {
      const scene = window.__bd_probe.scene;
      return (
        scene.PatchesPanel.Open ||
        scene.SettingsPanel.Open ||
        scene.SharePanel.Open ||
        scene.Header.MenuOver
      );
    });
    await page.close();
    const ok = didMove && opened && after.length === before.length && !menus;
    return [ok, { didMove, opened, count: [before.length, after.length], menus }];
  },
  /** SPEC-SHARING-BACKEND R11: two fingers on two blocks; lifting both releases both. */
  async 'embed-open-while-starting-pauses'(errors) {
    const page = await openEmbed(errors, GUIDE_EXAMPLE, '?open=player');
    await page.click('#start');
    const startedBeforeOpen = await page.evaluate(() => {
      document.getElementById('open-in-blokdust')?.click();
      return window.__bd_probe.state.started;
    });
    await page.waitForFunction(() => window.__bd_probe.state.started);
    const state = await pauseState(page);
    await page.close();
    const ok = !startedBeforeOpen && state.play && !state.pause && !state.powered;
    return [ok, { startedBeforeOpen, state }];
  },
  async 'embed-open-before-play-stays-unstarted'(errors) {
    const page = await openEmbed(errors, GUIDE_EXAMPLE, '?open=player');
    await page.click('#open-in-blokdust');
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    const state = await pauseState(page);
    await page.close();
    return [!state.play && state.pause && state.powered, state];
  },
  async 'embed-two-presses-both-release'(errors) {
    const page = await openEmbed(errors, {
      format: 'blokdust.patch',
      version: 2,
      blocks: [
        { id: 'left', type: 'source.tone', x: -6, y: 0 },
        { id: 'right', type: 'source.tone', x: 6, y: 0 },
      ],
    });
    await page.click('#start');
    await page.waitForFunction(() => window.__bd_probe.state.started);
    const points = await page.evaluate(() =>
      window.__bd_probe.state.blocks.map((block) => window.__bd_probe.blockPoint(block.id)),
    );
    const [left, right] = points.map((point) => ({ x: point?.[0] ?? 0, y: point?.[1] ?? 0 }));
    const touch = await page.context().newCDPSession(page);
    const fingers = (both: boolean) =>
      both
        ? [
            { ...left, id: 1 },
            { ...right, id: 2 },
          ]
        : [{ ...left, id: 1 }];
    await touch.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: fingers(false),
    });
    await touch.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: fingers(true),
    });
    await page.waitForFunction(() => window.__bd_probe.state.powered.length === 2, null, {
      timeout: 3000,
    });
    await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: fingers(false) });
    await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.waitForTimeout(600);
    const stillPowered = await page.evaluate(() => window.__bd_probe.state.powered.length);
    await page.close();
    return [stillPowered === 0, { stillPowered }];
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
