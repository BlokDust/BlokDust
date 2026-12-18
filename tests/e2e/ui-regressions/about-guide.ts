// ui-regressions: Settings › ABOUT links into the guide.
import type { Page } from 'playwright';
import { OUT, browser, open, type RegressionTest } from './harness.ts';
import type { SettingsFooter } from './v1Views.ts';

const LABEL = 'Learn BlokDust in the guide:';
const LINKS = [
  ['GET STARTED', 'https://blokdust.funputs.com/guide/get-started/'],
  ['BLOCKS', 'https://blokdust.funputs.com/blocks/'],
  ['EXAMPLES', 'https://blokdust.funputs.com/examples/'],
  ['FAQ', 'https://blokdust.funputs.com/guide/faq/'],
];

/** Record every text drawn (CSS px) and every window opened. */
const record = (page: Page) =>
  page.evaluate(() => {
    const seen: { t: string; x: number; y: number; font?: string }[] = (window.__texts3 = []);
    const proto = CanvasRenderingContext2D.prototype,
      drawText = Object.getOwnPropertyDescriptor(proto, 'fillText')?.value as typeof proto.fillText;
    proto.fillText = function (text: string, x: number, y: number, ...rest: [number?]) {
      const pr = window.__bd_probe.v1App.Metrics.PixelRatio;
      seen.push({ t: text, x: x / pr, y: y / pr, font: this.font });
      drawText.call(this, text, x, y, ...rest);
    };
    const opened: string[] = (window.__opened = []);
    window.open = (target?: string | URL) => {
      opened.push(String(target));
      return null;
    };
  });

/** Settings open on ABOUT, tweens settled. */
async function openAbout(page: Page): Promise<void> {
  await page.evaluate(() => {
    window.__bd_probe.scene.SettingsPanel.OpenPanel();
  });
  await page.waitForTimeout(1200);
  const about = await page.evaluate(() => {
    const panel = window.__bd_probe.scene.SettingsPanel,
      pr = window.__bd_probe.v1App.Metrics.PixelRatio;
    return [
      panel.MenuItems[2].Position.x / pr,
      (panel.OffsetY + 30 * window.__bd_probe.v1App.Unit) / pr,
    ];
  });
  await page.mouse.click(about[0], about[1]);
  await page.waitForTimeout(1200);
}

const texts = (page: Page) => page.evaluate(() => window.__texts3 ?? []);

export const aboutGuideTests: Record<string, RegressionTest> = {
  /** SPEC-SHARING-BLOKDUST-GLOSSARY R6: one left-aligned row, equally spaced between the tabs and
   * the about text; links underline on hover and open; the people's websites still open. */
  async 'about-guide-links'(errors: string[]) {
    const sizes = [
      { width: 1000, height: 528 },
      { width: 1000, height: 290 },
      { width: 1280, height: 800 },
      { width: 390, height: 844 },
    ];
    const results: Record<string, unknown>[] = [];
    let ok = true;
    for (const size of sizes) {
      const page = await open(browser, [], errors);
      await page.setViewportSize(size);
      await page.waitForTimeout(800);
      await record(page);
      await openAbout(page);
      await page.mouse.move(2, size.height - 2);
      await page.waitForTimeout(300);
      const links = await page.evaluate(() =>
        (window.__bd_probe.scene.SettingsPanel as unknown as SettingsFooter).guideLinks(),
      );
      const aboutFont = await page.evaluate(() => {
        const ctx = document.createElement('canvas').getContext('2d');
        if (!ctx) return '';
        ctx.font = window.__bd_probe.v1App.Metrics.TxtLarge;
        return ctx.font;
      });
      const tabLine = await page.evaluate(() => {
        const panel = window.__bd_probe.scene.SettingsPanel,
          app = window.__bd_probe.v1App;
        return (panel.OffsetY + 60 * app.Unit) / app.Metrics.PixelRatio;
      });
      const drawn = await texts(page);
      const label = drawn.findLast((text) => text.t === LABEL),
        about = drawn.findLast((text) => text.t.startsWith('BlokDust is a collaboration')),
        website = drawn.findLast((text) => text.t === 'funputs.com');
      await page.screenshot({ path: `${OUT}/about-guide-${size.width}x${size.height}.png` });

      const hovers: boolean[] = [];
      const opened: string[] = [];
      for (const link of links ?? []) {
        const under = {
          x: Math.round(link.x - link.w / 2),
          y: Math.round(link.y + 2),
          width: Math.max(1, Math.round(link.w)),
          height: 10,
        };
        await page.mouse.move(2, size.height - 2);
        await page.waitForTimeout(150);
        const idle = await page.screenshot({ clip: under });
        await page.mouse.move(link.x, link.y);
        await page.waitForTimeout(150);
        const hover = await page.screenshot({ clip: under });
        hovers.push(!idle.equals(hover));
        await page.mouse.click(link.x, link.y);
        await page.waitForTimeout(150);
        opened.push(...(await page.evaluate(() => window.__opened?.splice(0) ?? [])));
      }
      let websiteOpens: string[] = [];
      if (website && website.y < size.height - 10) {
        await page.mouse.click(website.x + 10, website.y - 5);
        await page.waitForTimeout(150);
        websiteOpens = await page.evaluate(() => window.__opened?.splice(0) ?? []);
      }
      await page.close();

      const row = links ?? [];
      const pass =
        row.length === LINKS.length &&
        row.every(
          (link, i) =>
            link.label === LINKS[i][0] &&
            link.url === LINKS[i][1] &&
            link.x - link.w / 2 >= 0 &&
            link.x + link.w / 2 <= size.width,
        ) &&
        !!label &&
        !!about &&
        // left-aligned with the about text, links on the label's line
        Math.abs(label.x - about.x) < 1 &&
        // v1's about type for both
        about.font === aboutFont &&
        label.font === aboutFont &&
        row.every((link) => link.x - link.w / 2 > label.x) &&
        // the same space above the row as below it (both measured to capital tops)
        Math.abs(label.y - tabLine - (about.y - label.y)) < 2 &&
        hovers.every(Boolean) &&
        JSON.stringify(opened) === JSON.stringify(LINKS.map((link) => link[1])) &&
        (!website || website.y > about.y) &&
        (websiteOpens.length === 0 || websiteOpens[0] === 'http://funputs.com') &&
        (website === undefined || website.y >= size.height - 10 || websiteOpens.length === 1);
      ok &&= pass;
      results.push({
        size: `${size.width}x${size.height}`,
        pass,
        links,
        label,
        aboutY: about?.y,
        tabLine,
        hovers,
        opened,
        websiteOpens,
      });
    }
    return [ok, results];
  },
};
