// ui-regressions: the engine module on the page itself (Sentry BLOKDUST-WEB-6).
import { type Page } from 'playwright';
import { browser, type RegressionTest, url } from './harness.ts';
import { waveDrawn } from './samplerPanel.ts';
import { encodePatch } from '../../../web/src/patch/share.ts';
import type { PatchBlock } from '../../../web/src/patch/loadPatch.ts';

async function panelWithoutSyncWasm(
  block: PatchBlock,
  errors: string[],
  holdInstantiate = false,
): Promise<Page> {
  const token = await encodePatch({
    format: 'blokdust.patch',
    version: 2,
    seed: 1,
    blocks: [block],
  });
  const page = await browser.newPage({
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor: 1,
  });
  page.on('pageerror', (error) => errors.push(error.message));
  await page.addInitScript(() => {
    WebAssembly.Instance = function () {
      throw new RangeError(
        'WebAssembly.Instance is disallowed on the main thread, if the buffer size is larger than 4KB. Use WebAssembly.instantiate.',
      );
    } as unknown as typeof WebAssembly.Instance;
  });
  if (holdInstantiate)
    await page.addInitScript(() => {
      const instantiate = WebAssembly.instantiate.bind(WebAssembly);
      let release = () => {};
      const released = new Promise<void>((resolve) => {
        release = resolve;
      });
      (window as unknown as { __bd_releaseWasm: () => void }).__bd_releaseWasm = release;
      WebAssembly.instantiate = ((...args: Parameters<typeof WebAssembly.instantiate>) =>
        released.then(() => instantiate(...args))) as typeof WebAssembly.instantiate;
    });
  await page.goto(`${url}/index.html?c=${token}`);
  await page.waitForFunction(() => window.__bd_probe);
  await page.click('#start');
  await page.waitForFunction(() => window.__bd_probe.state.snapshots > 10);
  await page.waitForTimeout(1200);
  const id = await page.evaluate((patchId) => window.__bd_probe.idOf(patchId), block.id);
  if (id === undefined) throw new Error(`no block ${block.id} on the stage`);
  const at = await page.evaluate((blockId) => window.__bd_probe.blockPoint(blockId), id);
  if (!at) throw new Error(`no point on block ${block.id}`);
  await page.mouse.click(at[0], at[1]);
  await page.waitForFunction((blockId) => {
    const optionsPanel = window.__bd_probe.scene.OptionsPanel;
    const selected = optionsPanel.SelectedBlock as { Id: number } | null;
    return optionsPanel.Scale === 1 && !optionsPanel.Opening && selected?.Id === blockId;
  }, id);
  await page.waitForTimeout(300);
  return page;
}

const wavePictureDrawn = (page: Page) =>
  page.evaluate(
    () =>
      (
        window.__bd_probe.scene.OptionsPanel.Options.find((row) => row.Setting === 'wavePicture')
          ?.Shown as { drawn?: boolean } | undefined
      )?.drawn ?? false,
  );
const positionAt = (page: Page, frac: number) =>
  page.evaluate((value): [number, number] => {
    const optionsPanel = window.__bd_probe.scene.OptionsPanel,
      pixelRatio = window.__bd_probe.v1App.Metrics.PixelRatio,
      row = optionsPanel.Options.find((option) => option.Setting === 'position');
    if (!row) throw new Error('no Position row');
    return [
      (optionsPanel.Position.x + optionsPanel.Margin + optionsPanel.Range * value) / pixelRatio,
      (optionsPanel.Position.y + row.Position.y + row.Size.height / 2) / pixelRatio,
    ];
  }, frac);

export const wasmTests: Record<string, RegressionTest> = {
  async 'panels-draw-without-sync-wasm'(errors) {
    const wavetable = await panelWithoutSyncWasm(
      { id: 'w', type: 'source.wavetable', x: 0, y: 0, params: { table: 0, position: 0.2 } },
      errors,
    );
    const picture = await wavePictureDrawn(wavetable);
    await wavetable.close();
    const convolver = await panelWithoutSyncWasm(
      { id: 'c', type: 'fx.convolver', x: 0, y: 0, params: {} },
      errors,
    );
    const impulse = await waveDrawn(convolver);
    await convolver.close();
    return [picture && impulse > 0, { picture, impulse }];
  },
  async 'wavetable-drag-survives-wasm-load'(errors) {
    const page = await panelWithoutSyncWasm(
      { id: 'w', type: 'source.wavetable', x: 0, y: 0, params: { table: 0, position: 0.2 } },
      errors,
      true,
    );
    const drawnBefore = await wavePictureDrawn(page);
    const [x45, y] = await positionAt(page, 0.45);
    const [x80] = await positionAt(page, 0.8);
    await page.mouse.move(x45, y);
    await page.mouse.down();
    await page.mouse.move(x45 + 1, y);
    await page.evaluate(() => {
      (window as unknown as { __bd_releaseWasm: () => void }).__bd_releaseWasm();
    });
    await page.waitForFunction(
      () =>
        (
          window.__bd_probe.scene.OptionsPanel.Options.find((row) => row.Setting === 'wavePicture')
            ?.Shown as { drawn?: boolean } | undefined
        )?.drawn ?? false,
    );
    await page.waitForTimeout(100);
    await page.mouse.move(x80, y, { steps: 8 });
    await page.mouse.up();
    await page.waitForTimeout(200);
    const position = Number(
      (await page.evaluate(() => window.__bd_probe.state.patch.blocks[0].params?.position)) ?? NaN,
    );
    await page.close();
    return [!drawnBefore && Math.abs(position - 0.8) < 0.03, { drawnBefore, position }];
  },
};
