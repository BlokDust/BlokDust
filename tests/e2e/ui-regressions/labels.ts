// ui-regressions: labels on the stage (UI-0011).
import type { Page } from 'playwright';
import { OUT, blk, browser, open, toCss, type RegressionTest, url } from './harness.ts';
import { patchesClick } from './patchesPanel.ts';
import { encodePatch } from '../../../web/src/patch/share.ts';

const labelled = {
  format: 'blokdust.patch',
  version: 2,
  blocks: [{ id: 'tone', type: 'source.tone', x: 0, y: 0 }],
  labels: [{ id: 'a', text: 'THE TONE', x: 3, y: 1 }],
};

async function dropFile(page: Page, patch: unknown): Promise<void> {
  await page.evaluate((text) => {
    const transfer = new DataTransfer();
    transfer.items.add(new File([text], 'one.blokdust', { type: 'application/json' }));
    window.dispatchEvent(
      new DragEvent('drop', {
        dataTransfer: transfer,
        clientX: 300,
        clientY: 600,
        bubbles: true,
        cancelable: true,
      }),
    );
  }, JSON.stringify(patch));
  await page.waitForTimeout(1200);
}

export const labelsTests: Record<string, RegressionTest> = {
  /** SPEC-PATCH-FORMAT-V2 R2c. Bug: an inserted patch's labels stayed put while its blocks
   * followed the pointer. They follow too, shown selected; undo takes both away. */
  async 'insert-moves-labels'(errors) {
    const page = await open(browser, [blk(1, 'ToneSource', -10, -5)], errors);
    await dropFile(page, labelled);
    await patchesClick(page, 'fileInsert', 100);
    await page.mouse.move(700, 450, { steps: 6 });
    await page.waitForTimeout(300);
    const during = (await page.evaluate(() => window.__bd_probe.labels))[0];
    await page.mouse.click(700, 450);
    await page.waitForTimeout(300);
    const after = await page.evaluate(() => ({
      label: window.__bd_probe.labels[0],
      block: window.__bd_probe.state.patch.blocks.at(-1),
    }));
    await page.screenshot({ path: `${OUT}/insert-moves-labels.png` });
    await page.keyboard.press('ControlOrMeta+z');
    await page.waitForTimeout(300);
    const undone = await page.evaluate(() => ({
      labels: window.__bd_probe.labels.length,
      blocks: window.__bd_probe.state.patch.blocks.length,
    }));
    await page.close();
    const beside =
      after.block !== undefined &&
      after.label.x - (after.block.x ?? 0) === 3 &&
      after.label.y - (after.block.y ?? 0) === 1;
    const ok =
      during.selected &&
      beside &&
      !after.label.selected &&
      undone.labels === 0 &&
      undone.blocks === 1;
    return [ok, { during, after, undone }];
  },
  /** SPEC-PATCH-FORMAT-V2 R2a, R2c. Bug: a patch without a view fitted its blocks only, so
   * labels could open off screen or under the menus. Labels fit too, below the header. */
  async 'fitted-view-shows-labels'(errors) {
    const patch = {
      ...labelled,
      labels: [
        { id: 'top', text: 'A LABEL WELL ABOVE THE TONE, AND QUITE A LONG ONE', x: -2, y: -14 },
        { id: 'two', text: 'FIRST LINE\nSECOND LINE', x: 4, y: 3 },
      ],
    };
    const token = await encodePatch(patch);
    const viewport = { width: 1280, height: 800 };
    const page = await browser.newPage({ viewport, deviceScaleFactor: 1 });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto(`${url}/index.html?c=${token}`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.waitForTimeout(1500);
    const shown = await page.evaluate(() => window.__bd_probe.labels);
    const [, toneY] = await toCss(page, 0, 0);
    await page.screenshot({ path: `${OUT}/fitted-view-shows-labels.png` });
    await page.close();
    const header = 90;
    const inside = shown.every(
      (label) =>
        label.box.x >= 0 &&
        label.box.x + label.box.w <= viewport.width &&
        label.box.y >= header &&
        label.box.y + label.box.h <= viewport.height,
    );
    const two = shown.find((label) => label.id === 'two');
    const twoLines = !!two && two.box.h > 30;
    return [inside && twoLines, { shown, toneY }];
  },
};
