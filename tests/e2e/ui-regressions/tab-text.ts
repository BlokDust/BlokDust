import { PNG } from 'pngjs';
import type { Page } from 'playwright';
import { THEMES } from '../../../web/src/generated/palettes.gen.ts';
import { OUT, browser, open, type RegressionTest } from './harness.ts';

const rgb = (colour: string) => (colour.match(/\d+/g) ?? []).slice(0, 3).map(Number);
const distance = (a: number[], b: number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
type Bar = 'settings' | 'header' | 'patches';
interface TabView {
  Position: { x: number; y: number };
  Size: { width: number };
}

async function selectTab(page: Page, bar: Bar, index: number): Promise<Rect> {
  if (bar === 'patches') {
    await page.evaluate((tab) => {
      window.__bd_probe.scene.PatchesPanel.OpenPanel(tab as 0 | 1 | 2);
    }, index);
    await page.waitForTimeout(1200);
    return page.evaluate((tab) => {
      const panel = window.__bd_probe.scene.PatchesPanel as unknown as {
          tabs(): { tabs: { x: number; w: number }[] };
        },
        { x, w } = panel.tabs().tabs[tab],
        unit = window.__bd_probe.v1App.Unit,
        pr = devicePixelRatio;
      return { x: (x - w * 0.5) / pr, y: 0, width: w / pr, height: (60 * unit) / pr };
    }, index);
  }
  if (bar === 'settings') {
    await page.evaluate(() => {
      window.__bd_probe.scene.SettingsPanel.OpenPanel();
    });
    await page.waitForTimeout(1200);
  }
  const tab = await page.evaluate(
    ([which, i]) => {
      const scene = window.__bd_probe.scene,
        owner = (which === 'settings' ? scene.SettingsPanel : scene.Header) as unknown as {
          MenuItems: TabView[];
          Height: number;
          Rows?: number;
        },
        cat = owner.MenuItems[i],
        unit = window.__bd_probe.v1App.Unit,
        pr = devicePixelRatio,
        top = ((owner.Rows ?? 1) - 1) * owner.Height * unit;
      return {
        x: (cat.Position.x - cat.Size.width * 0.5) / pr,
        y: top / pr,
        width: cat.Size.width / pr,
        height: (owner.Height * unit) / pr,
      };
    },
    [bar, index] as const,
  );
  await page.mouse.move(tab.x + tab.width * 0.5, tab.y + tab.height * 0.5);
  await page.mouse.down();
  await page.mouse.up();
  await page.waitForTimeout(1200);
  return tab;
}

export const tabTextTests: Record<string, RegressionTest> = {
  async 'tab-text-readable-on-tab'(errors: string[]) {
    const cases = [
      { bar: 'settings', theme: 11, index: 4, expect: 'panel' },
      { bar: 'settings', theme: 11, index: 3, expect: 'panel' },
      { bar: 'header', theme: 11, index: 3, expect: 'panel' },
      { bar: 'patches', theme: 9, index: 0, expect: 'panel' },
      { bar: 'settings', theme: 10, index: 1, expect: 'panel' },
      { bar: 'settings', theme: 12, index: 2, expect: 'panel' },
      { bar: 'settings', theme: 2, index: 0, expect: 'text' },
    ] as const;
    const seen: Record<string, unknown> = {};
    let ok = true;
    for (const { bar, theme, index, expect } of cases) {
      const page = await open(browser, [], errors);
      await page.evaluate((themeNo) => {
        window.__bd_probe.v1App.ThemeManager.LoadTheme(themeNo);
      }, theme);
      await page.waitForTimeout(1200);
      const tab = await selectTab(page, bar, index);
      const inset = 4,
        clip = {
          x: Math.round(tab.x + inset),
          y: Math.round(tab.y + inset),
          width: Math.round(tab.width - inset * 2),
          height: Math.round(tab.height - inset * 2),
        };
      const png = PNG.sync.read(await page.screenshot({ clip }));
      await page.screenshot({ path: `${OUT}/tab-text-${bar}-theme${theme}-${index}.png` });
      await page.close();
      const { colors, roles } = THEMES[theme];
      const want = rgb(expect === 'panel' ? colors[2] : colors[roles.txt]),
        fill = rgb(colors[roles.menu[index % roles.menu.length]]);
      let glyph = 0,
        fillPixels = 0;
      for (let i = 0; i < png.data.length; i += 4) {
        const px = [png.data[i], png.data[i + 1], png.data[i + 2]];
        const toWant = distance(px, want),
          toFill = distance(px, fill);
        if (toFill > 40 && toWant < toFill) glyph++;
        if (toFill <= 12) fillPixels++;
      }
      const pass = fillPixels > clip.width * clip.height * 0.5 && glyph > 60 && glyph < fillPixels;
      seen[`${bar} ${THEMES[theme].name} ${index}`] = { expect, glyph, fillPixels, pass };
      ok &&= pass;
    }
    return [ok, seen];
  },
  async 'button-text-readable-on-fill'(errors: string[]) {
    const cases = [
      { theme: 10, button: 'download', fill: 'menu3', expect: 'panel' },
      { theme: 10, button: 'download', fill: 'menu1', expect: 'panel' },
      { theme: 2, button: 'download', fill: 'menu1', expect: 'panel' },
      { theme: 12, button: 'download', fill: 'menu3', expect: 'text' },
      { theme: 10, button: 'power', fill: 'red', expect: 'panel' },
    ] as const;
    const seen: Record<string, unknown> = {};
    let ok = true;
    for (const { theme, button, fill: fillName, expect } of cases) {
      const page = await open(browser, [], errors);
      await page.evaluate((themeNo) => {
        window.__bd_probe.v1App.ThemeManager.LoadTheme(themeNo);
      }, theme);
      await page.waitForTimeout(1200);
      const view = await page.evaluate(() => {
        const v1App = window.__bd_probe.v1App,
          pr = devicePixelRatio;
        return { width: v1App.Width / pr, height: v1App.Height / pr, unit: v1App.Unit / pr };
      });
      let region: Rect;
      if (button === 'download') {
        await selectTab(page, 'settings', 3);
        region = { x: 0, y: 150, width: view.width, height: view.height - 150 };
      } else {
        await page.mouse.click(view.width / 2, view.height - 47 * view.unit);
        await page.mouse.move(10, view.height / 2);
        await page.waitForTimeout(1200);
        region = {
          x: 0,
          y: Math.round(view.height - 61 * view.unit),
          width: view.width,
          height: Math.round(15 * view.unit),
        };
      }
      const png = PNG.sync.read(await page.screenshot({ clip: region }));
      await page.screenshot({ path: `${OUT}/button-text-${button}-theme${theme}-${fillName}.png` });
      await page.close();
      const { colors, roles } = THEMES[theme];
      const want = rgb(expect === 'panel' ? colors[2] : colors[roles.txt]),
        fill = rgb(colors[fillName === 'red' ? 13 : roles.menu[fillName === 'menu3' ? 3 : 1]]);
      let x0 = Infinity,
        y0 = Infinity,
        x1 = -1,
        y1 = -1;
      for (let y = 0; y < png.height; y++)
        for (let x = 0; x < png.width; x++) {
          const i = (y * png.width + x) * 4;
          if (distance([png.data[i], png.data[i + 1], png.data[i + 2]], fill) <= 12) {
            x0 = Math.min(x0, x);
            y0 = Math.min(y0, y);
            x1 = Math.max(x1, x);
            y1 = Math.max(y1, y);
          }
        }
      let glyph = 0,
        fillPixels = 0;
      for (let y = y0; y <= y1; y++)
        for (let x = x0; x <= x1; x++) {
          const i = (y * png.width + x) * 4,
            px = [png.data[i], png.data[i + 1], png.data[i + 2]];
          const toWant = distance(px, want),
            toFill = distance(px, fill);
          if (toFill > 40 && toWant < toFill) glyph++;
          if (toFill <= 12) fillPixels++;
        }
      const area = (x1 - x0 + 1) * (y1 - y0 + 1),
        pass = x1 > 0 && fillPixels > area * 0.5 && glyph > 60;
      seen[`${button} ${THEMES[theme].name} ${fillName}`] = { expect, glyph, fillPixels, pass };
      ok &&= pass;
    }
    return [ok, seen];
  },
};
