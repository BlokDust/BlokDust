// ui-regressions: the desktop plugins' update notice.
import { readFileSync } from 'node:fs';
import { type BrowserContext, type Page } from 'playwright';
import { OUT, type RegressionTest } from './harness.ts';
import { openPlugin, plugPatch } from './pluginPage.ts';

const VERSION = (JSON.parse(readFileSync('package.json', 'utf8')) as { version: string }).version;
const [major, minor, patch] = VERSION.split('.').map(Number);
const PATCH = plugPatch([{ id: 't', type: 'source.tone', x: 0, y: 0 }]);
const MAC =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WINDOWS =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Edg/120.0';

/** The plugin page with the Worker's release list answering `latest`, and how often it asked. */
async function openWith(
  latest: Record<string, unknown>,
  errors: string[],
  {
    agent = MAC,
    extra = {},
    held = false,
  }: { agent?: string; extra?: Record<string, unknown>; held?: boolean } = {},
) {
  const count = { asked: 0 };
  let answer = () => {};
  const answered = held
    ? new Promise<void>((resolve) => {
        answer = resolve;
      })
    : Promise.resolve();
  const setup = async (context: BrowserContext) => {
    await context.addInitScript((ua) => {
      Object.defineProperty(navigator, 'userAgent', { get: () => ua });
    }, agent);
    await context.route('**/api/releases/latest', async (request) => {
      count.asked++;
      await answered;
      await request.fulfill({
        contentType: 'application/json',
        headers: { 'access-control-allow-origin': '*' },
        body: JSON.stringify(latest),
      });
    });
  };
  const opened = await openPlugin(PATCH, errors, undefined, false, extra, setup);
  // Signed out, as the processor says on open: the page then rests instead of redrawing each frame.
  await opened.pg.evaluate(() => window.__fire?.('bd_account', { name: 'BlokDust' }));
  return { ...opened, count, answer };
}

/** What the page offers, and how often it asked after a focus return. */
async function offered(
  latest: Record<string, unknown>,
  errors: string[],
  options: { agent?: string; extra?: Record<string, unknown> } = {},
) {
  const { pg, close, count } = await openWith(latest, errors, options);
  const update = await pg.evaluate(() => window.__bd_probe.update);
  await pg.evaluate(() => window.dispatchEvent(new Event('focus')));
  await pg.waitForTimeout(300);
  await close();
  return { update, asked: count.asked };
}

/** Settings open on ABOUT, tweens settled. */
async function openAbout(pg: Page): Promise<void> {
  const icon = await pg.evaluate(() => {
    const header = window.__bd_probe.scene.Header as unknown as {
        Height: number;
        DropDownHeight: number;
      },
      app = window.__bd_probe.v1App,
      unit = app.Unit / app.Metrics.PixelRatio;
    return {
      x: window.innerWidth - (header.DropDownHeight / 4) * unit,
      y: (header.Height / 2) * unit,
    };
  });
  await pg.mouse.move(icon.x, icon.y);
  await pg.mouse.click(icon.x, icon.y);
  await pg.waitForTimeout(1200);
  const about = await pg.evaluate(() => {
    const panel = window.__bd_probe.scene.SettingsPanel,
      app = window.__bd_probe.v1App;
    return [
      panel.MenuItems[2].Position.x / app.Metrics.PixelRatio,
      (panel.OffsetY + 30 * app.Unit) / app.Metrics.PixelRatio,
    ];
  });
  await pg.mouse.click(about[0], about[1]);
  await pg.waitForTimeout(1200);
}

type RecordingWindow = Window & { __drawn?: () => DrawnText[] };
interface DrawnText {
  text: string;
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** The texts the app's own redraws put on the canvas once `act` has run, in CSS px. */
async function drawnTexts(pg: Page, act: () => unknown): Promise<DrawnText[]> {
  await pg.evaluate(() => {
    const drawn: DrawnText[] = [],
      pixelRatio = window.__bd_probe.v1App.Metrics.PixelRatio,
      proto = CanvasRenderingContext2D.prototype,
      original = Object.getOwnPropertyDescriptor(proto, 'fillText');
    if (!original) throw new Error('no fillText');
    const fill = original.value as typeof proto.fillText;
    proto.fillText = function (text: string, x: number, y: number, max?: number) {
      const box = this.measureText(text);
      drawn.push({
        text,
        left: (x - box.actualBoundingBoxLeft) / pixelRatio,
        right: (x + box.actualBoundingBoxRight) / pixelRatio,
        top: (y - box.actualBoundingBoxAscent) / pixelRatio,
        bottom: (y + box.actualBoundingBoxDescent) / pixelRatio,
      });
      fill.call(this, text, x, y, ...((max === undefined ? [] : [max]) as [number?]));
    };
    (window as RecordingWindow).__drawn = () => {
      Object.defineProperty(proto, 'fillText', original);
      return drawn;
    };
  });
  await act();
  await pg.waitForTimeout(500);
  return pg.evaluate(() => (window as RecordingWindow).__drawn?.() ?? []);
}

const installer = (version: string, file: string) =>
  `https://downloads.funputs.com/releases/blokdust/${version}/BlokDust-${version}-${file}`;

export const pluginUpdatesTests: Record<string, RegressionTest> = {
  /** SPEC-PLUGIN-UPDATE-NOTICE R2, R3: asked once on open, not again within the day; only
   * newer versions offered, with this computer's installer; iOS never asks. */
  async 'plugin-update-notice'(errors: string[]) {
    const newer = `${major}.${minor}.${patch + 1}`;
    const mac = await offered({ version: newer }, errors);
    const windows = await offered({ version: newer }, errors, { agent: WINDOWS });
    const same = await offered({ version: VERSION }, errors);
    const older = await offered({ version: `${major}.${minor}.${Math.max(0, patch - 1)}` }, errors);
    const notAVersion = await offered({ version: `${major + 1}.0.0/../x` }, errors);
    const ios = await offered({ version: newer }, errors, { extra: { ios: true } });
    const pass =
      mac.update?.version === newer &&
      mac.update.url === installer(newer, 'Mac.pkg') &&
      mac.asked === 1 &&
      windows.update?.url === installer(newer, 'Windows.zip') &&
      same.update === null &&
      older.update === null &&
      notAVersion.update === null &&
      ios.asked === 0;
    return [pass, { mac, windows, same, older, notAVersion, ios }];
  },
  /** SPEC-PLUGIN-UPDATE-NOTICE R3: Settings › About shows "Update available: <version> ·
   * Download" above the build line at the owner's sizes; Download opens this OS's installer. */
  async 'plugin-update-about'(errors: string[]) {
    const newer = `${major}.${minor}.${patch + 1}`;
    const sizes = [
      { width: 1000, height: 528 },
      { width: 1280, height: 800 },
      { width: 1000, height: 290 },
    ];
    const seen: Record<string, unknown>[] = [];
    let ok = true;
    for (const agent of [MAC, WINDOWS])
      for (const size of sizes) {
        const { pg, close, answer } = await openWith({ version: newer }, errors, {
          agent,
          held: true,
        });
        await pg.setViewportSize(size);
        await pg.waitForTimeout(600);
        await openAbout(pg);
        const resting = await drawnTexts(pg, () => {});
        const drawn = await drawnTexts(pg, answer);
        const notice = drawn.find((text) => text.text.startsWith('Update available'));
        const build = drawn.find((text) => text.text.startsWith('Current Build'));
        if (agent === MAC)
          await pg.screenshot({
            path: `${OUT}/plugin-update-about-${size.width}x${size.height}.png`,
          });
        let opened: unknown[] = [];
        if (notice) {
          await pg.mouse.click(notice.right - 10, (notice.top + notice.bottom) / 2);
          await pg.waitForTimeout(200);
          opened = await pg.evaluate(() =>
            (window.__sent ?? []).filter((sent) => sent.id === 'bd_openUrl').map((sent) => sent.v),
          );
        }
        await close();
        const file = agent === MAC ? 'Mac.pkg' : 'Windows.zip';
        const pass =
          !resting.length &&
          notice?.text === `Update available: ${newer} · Download` &&
          notice.left > 0 &&
          notice.right < size.width &&
          notice.top > 0 &&
          !!build &&
          notice.bottom <= build.top &&
          build.bottom < size.height &&
          JSON.stringify(opened) === JSON.stringify([{ url: installer(newer, file) }]);
        ok &&= pass;
        seen.push({ size, file, resting: resting.length, notice, build, opened, pass });
      }
    const { pg, close } = await openWith({ version: VERSION }, errors);
    await openAbout(pg);
    const upToDate = await drawnTexts(pg, () => pg.mouse.move(400, 300));
    await close();
    const none =
      upToDate.some((text) => text.text.startsWith('Current Build')) &&
      !upToDate.some((text) => text.text.startsWith('Update available'));
    return [ok && none, { seen, none }];
  },
};
