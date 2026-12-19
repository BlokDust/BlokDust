// ui-regressions: Settings' DB METER: its row on a phone and its label's font.
import { blk, browser, comp, open, type RegressionTest, url } from './harness.ts';

export const settingsMeterTests: Record<string, RegressionTest> = {
  /** DB METER fills a phone's taller row (owner, iPhone): hatching the row's height less a unit
   * each edge, bar and peak in its middle. */
  async 'settings-meter-fills-row'(errors: string[]) {
    const measure = async (width: number, height: number, mobile: boolean) => {
      const context = await browser.newContext({
        viewport: { width, height },
        deviceScaleFactor: 1,
        isMobile: mobile,
        hasTouch: mobile,
      });
      const page = await context.newPage();
      page.on('pageerror', (error) => errors.push(error.message));
      await page.goto(`${url}/index.html?v1=${comp([blk(1, 'ToneSource', 0, 0)])}`);
      await page.waitForFunction(() => window.__bd_probe);
      await page.click('#start');
      await page.waitForTimeout(1500);
      const drawn = await page.evaluate(() => {
        const panel = window.__bd_probe.scene.SettingsPanel as unknown as {
          Options: { Name: string; Draw: (...args: unknown[]) => void }[];
          OpenPanel: () => void;
        };
        panel.OpenPanel();
        const unit = window.__bd_probe.v1App.Unit,
          row = window.__bd_probe.v1App.SettingsRow * unit,
          index = panel.Options.findIndex((option) => option.Name === 'DB Meter'),
          meter = panel.Options[index] as unknown as {
            Draw: (...args: unknown[]) => void;
            DiagonalFill: (...args: number[]) => void;
          };
        const hatch: number[][] = [],
          rects: number[][] = [];
        const ctx = document.createElement('canvas').getContext('2d');
        if (!ctx) throw new Error('no 2D canvas');
        const fillRect = ctx.fillRect.bind(ctx);
        ctx.fillRect = (x: number, y: number, width: number, height: number) => {
          rects.push([x, y, width, height]);
          fillRect(x, y, width, height);
        };
        const diagonal = meter.DiagonalFill.bind(meter);
        meter.DiagonalFill = (...args: number[]) => {
          hatch.push(args.slice(1, 5));
          diagonal(...args);
        };
        meter.Draw(ctx, unit, index, panel, 0);
        return { unit, row, hatch: hatch[0], rects };
      });
      await context.close();
      const { unit, row, hatch, rects } = drawn,
        near = (a: number, b: number) => Math.abs(a - b) < 0.01,
        bars = rects.filter((rect) => near(rect[3], 30 * unit));
      return {
        row,
        hatchTop: hatch[1],
        hatchHeight: hatch[3],
        fills: near(hatch[1], unit) && near(hatch[3], row - 2 * unit),
        centred: bars.length === 2 && bars.every((rect) => near(rect[1], (row - 30 * unit) / 2)),
      };
    };
    const phone = await measure(402, 874, true),
      desktop = await measure(1280, 800, false);
    return [phone.fills && phone.centred && desktop.fills && desktop.centred, { phone, desktop }];
  },
  /** DB METER's "0dB" is drawn in a font the page loads (an unloaded one is a serif on iOS). */
  async 'meter-label-font-loaded'(errors: string[]) {
    const page = await open(browser, [], errors);
    const drawn = await page.evaluate(() => {
      const panel = window.__bd_probe.scene.SettingsPanel as unknown as {
        Options: { Name: string; Draw: (...args: unknown[]) => void }[];
        OpenPanel: () => void;
      };
      panel.OpenPanel();
      const index = panel.Options.findIndex((option) => option.Name === 'DB Meter');
      const ctx = document.createElement('canvas').getContext('2d');
      if (!ctx) throw new Error('no 2D canvas');
      const fonts: Record<string, string> = {};
      const fillText = ctx.fillText.bind(ctx);
      ctx.fillText = (text: string, x: number, y: number) => {
        fonts[text] = ctx.font;
        fillText(text, x, y);
      };
      panel.Options[index].Draw(ctx, window.__bd_probe.v1App.Unit, index, panel, 0);
      const font = fonts['0dB'] ?? '';
      const family = font.replace(/^.*?\d+(\.\d+)?px\s+/, '').replace(/"/g, '');
      const loaded = [...document.fonts].some(
        (face) => face.family.replace(/"/g, '') === family && face.status === 'loaded',
      );
      return { font, family, loaded };
    });
    await page.close();
    return [drawn.loaded, drawn];
  },
};
