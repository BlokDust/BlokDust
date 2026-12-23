// ui-regressions: the Sample's Freesound search, a scrolling list whose rows play a preview.
import type { Page } from 'playwright';
import {
  OUT,
  blk,
  browser,
  cdn,
  comp,
  maxOver,
  open,
  toCss,
  url,
  type RegressionTest,
} from './harness.ts';

type Heard = [number, number, number];
interface PanelProbe {
  heard: Heard;
  previewing: unknown;
}
/** A text drawn on the canvas: its box in device px. */
interface Drawn {
  text: string;
  x0: number;
  x1: number;
  y0: number;
  y1: number;
}
interface SearchBlock {
  SearchString: string;
  SearchResults: { Sound: { id: number } }[];
  SearchMore: boolean;
  Searching: boolean;
}

/** Stub the search: `pages` pages of `perPage` sounds; then search "pads" on the first block. */
async function searchPads(page: Page, perPage: number, pages: number) {
  await page.evaluate(
    ([perPage, pages]) => {
      const probe = window.__bd_probe,
        scene = probe.scene;
      (window as unknown as { __pages: number[] }).__pages = [];
      scene.host.searchSamples = (_query: string, _max: number, pageNo = 1) => {
        (window as unknown as { __pages: number[] }).__pages.push(pageNo);
        return Promise.resolve({
          results: Array.from({ length: perPage }, (_, i) => {
            const id = pageNo * 1000 + i;
            return {
              provider: 'freesound' as const,
              id,
              name: `Pad ${id}`,
              username: 'someone',
              duration: 3,
              license: 'CC0' as const,
              licenseUrl: 'http://creativecommons.org/publicdomain/zero/1.0/',
              preview: `https://cdn.freesound.org/previews/${id}.mp3`,
              url: `https://freesound.org/s/${id}/`,
            };
          }),
          more: pageNo < pages,
        });
      };
      scene.OptionsPanel.SelectedBlock = probe.v1App.Blocks[0];
      const panel = scene.SoundcloudPanel;
      (scene.OptionsPanel.SelectedBlock as unknown as SearchBlock).SearchString = 'pads';
      panel.OpenPanel();
      panel.SearchInput.value = 'pads';
      panel.Submit();
    },
    [perPage, pages] as const,
  );
  await page.waitForTimeout(1000);
}
const css = (page: Page, row: number) =>
  page.evaluate((row) => {
    const pr = window.__bd_probe.v1App.Metrics.PixelRatio || 1,
      at = window.__bd_probe.scene.SoundcloudPanel.rowPoints(row);
    return { y: at.y / pr, preview: at.preview / pr, load: at.load / pr };
  }, row);
const heard = (page: Page) =>
  page.evaluate(() => (window.__bd_probe.scene.SoundcloudPanel as unknown as PanelProbe).heard);
const waitHeard = (page: Page, state: number) =>
  page
    .waitForFunction(
      (state) =>
        (window.__bd_probe.scene.SoundcloudPanel as unknown as PanelProbe).heard[0] === state,
      state,
      { timeout: 8000 },
    )
    .then(() => true)
    .catch(() => false);

/** Whether the list as drawn already matches a fresh redraw (nothing left stale on screen). */
async function listUpToDate(page: Page) {
  const clip = await page.evaluate(() => {
    const pr = window.__bd_probe.v1App.Metrics.PixelRatio || 1,
      first = window.__bd_probe.scene.SoundcloudPanel.rowPoints(0);
    return { x: 300, y: first.y / pr - 30, width: 680, height: 200 };
  });
  const drawn = await page.screenshot({ clip });
  await page.evaluate(() => {
    window.__bd_probe.redraw();
  });
  await page.waitForTimeout(100);
  const fresh = await page.screenshot({ clip });
  return drawn.equals(fresh);
}

export const sampleSearchTests: Record<string, RegressionTest> = {
  /** A row previews its sound (a Range request), again stops it; close stops it; its ∨ loads it;
   * scrolling to the end loads more (SPEC-SHARING-BACKEND R15, R15a). */
  async 'sample-search-previews'(errors) {
    cdn.seconds = 3;
    cdn.requests = [];
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await searchPads(page, 30, 2);
    const row0 = await css(page, 0);
    await page.mouse.move(row0.preview, row0.y);
    for (let i = 0; i < 40; i++) await page.mouse.wheel(0, 300);
    await page.waitForTimeout(800);
    const scrolled = await page.evaluate(() => {
      const block = window.__bd_probe.scene.OptionsPanel.SelectedBlock as unknown as SearchBlock;
      return {
        pages: (window as unknown as { __pages: number[] }).__pages,
        results: block.SearchResults.length,
        more: block.SearchMore,
      };
    });
    await page.evaluate(() => {
      const block = window.__bd_probe.scene.OptionsPanel.SelectedBlock as unknown as {
        ResultsScroll: number;
      };
      block.ResultsScroll = 0;
    });
    await page.waitForTimeout(200);
    await page.mouse.click(row0.preview, row0.y);
    const played = await waitHeard(page, 2);
    const loud = await maxOver(page, 'rms', 400);
    await page.screenshot({ path: `${OUT}/sample-search-previews.png` });
    const range =
      cdn.requests.find((request) => request.url.includes('/previews/1000.mp3'))?.range ?? '';
    await page.mouse.click(row0.preview, row0.y);
    const stopped = await waitHeard(page, 0);
    await page.waitForTimeout(300);
    const quiet = await maxOver(page, 'rms', 300);

    const row1 = await css(page, 1);
    await page.mouse.click(row1.preview, row1.y);
    const second = await waitHeard(page, 2);
    await page.evaluate(() => {
      window.__bd_probe.scene.SoundcloudPanel.ClosePanel();
    });
    const closeStops = await waitHeard(page, 0);
    await page.waitForTimeout(1000);
    await page.evaluate(() => {
      window.__bd_probe.scene.SoundcloudPanel.OpenPanel();
    });
    await page.waitForTimeout(1200);
    await page.evaluate(() => {
      const block = window.__bd_probe.scene.OptionsPanel.SelectedBlock as unknown as {
        ResultsScroll: number;
      };
      block.ResultsScroll = 0;
    });
    await page.waitForTimeout(200);
    const load0 = await css(page, 0);
    await page.mouse.move(load0.load, load0.y);
    await page.mouse.click(load0.load, load0.y);
    await page
      .waitForFunction(
        () => window.__bd_probe.samples.some((x) => x.loaded && x.track === 'freesound:1000'),
        null,
        { timeout: 10000 },
      )
      .catch(() => {});
    await page.waitForTimeout(1000);
    const loaded = await page.evaluate(() => ({
      track: window.__bd_probe.samples[0]?.track,
      open: window.__bd_probe.scene.SoundcloudPanel.Open,
    }));
    const after = await heard(page);
    await page.close();
    const result = {
      played,
      loud,
      range,
      stopped,
      quiet,
      second,
      closeStops,
      scrolled,
      loaded,
      after,
    };
    return [
      played &&
        loud > 1e-3 &&
        /^bytes=0-\d+$/.test(range) &&
        stopped &&
        quiet < 1e-4 &&
        second &&
        closeStops &&
        scrolled.pages.join() === '1,2' &&
        scrolled.results === 60 &&
        !scrolled.more &&
        loaded.track === 'freesound:1000' &&
        !loaded.open &&
        after[0] === 0,
      result,
    ];
  },
  /** A preview is outside the patch: the Recorder never records it (SPEC-SHARING-BACKEND R15a). */
  async 'sample-preview-not-recorded'(errors) {
    cdn.seconds = 3;
    const page = await open(browser, [blk(1, 'Sample', -6, 0), blk(2, 'Recorder', 6, 4)], errors);
    const [bx, by] = await toCss(page, 6, 4),
      [, gy1] = await toCss(page, 6, 5),
      grid = gy1 - by;
    const button: [number, number] = [bx, by - 3 * grid];
    await page.evaluate(() =>
      window.__bd_probe.scene.host.previewSound({
        id: 77,
        name: 'Pad',
        username: 'someone',
        duration: 3,
        license: 'CC0',
        licenseUrl: '',
        preview: 'https://cdn.freesound.org/previews/77.mp3',
        url: 'https://freesound.org/s/77/',
      }),
    );
    await waitHeard(page, 2);
    await page.mouse.click(...button);
    const previewing = await maxOver(page, 'rms', 1000);
    await page.mouse.click(...button);
    await page.evaluate(() => {
      window.__bd_probe.scene.host.stopPreview();
    });
    await page.waitForTimeout(800);
    const [hx, hy] = await toCss(page, 6, 4.5);
    await page.mouse.move(hx, hy);
    await page.mouse.down();
    const playback = await maxOver(page, 'rms', 800);
    await page.mouse.up();
    await page.close();
    return [previewing > 1e-3 && playback < 1e-4, { previewing, playback }];
  },
  /** On a phone the list fills the screen and nothing is drawn over UPLOAD FILE (the page
   * number sat on it; SPEC-SHARING-BACKEND R15). */
  async 'sample-search-phone'(errors) {
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
      isMobile: true,
      hasTouch: true,
    });
    const page = await context.newPage();
    try {
      page.on('pageerror', (error) => errors.push(error.message));
      await page.goto(`${url}/index.html?v1=${comp([blk(1, 'Sample', 0, 0)])}`);
      await page.waitForFunction(() => window.__bd_probe);
      await page.click('#start');
      await page.waitForTimeout(1500);
      await page.evaluate(() => {
        const drawn: Drawn[] = ((window as unknown as { __drawn: Drawn[] }).__drawn = []);
        const proto = CanvasRenderingContext2D.prototype,
          fill = Object.getOwnPropertyDescriptor(proto, 'fillText')?.value as typeof proto.fillText;
        proto.fillText = function (text: string, x: number, y: number, max?: number) {
          const metrics = this.measureText(text),
            matrix = this.getTransform(),
            left = x - metrics.actualBoundingBoxLeft,
            right = x + metrics.actualBoundingBoxRight;
          drawn.push({
            text,
            x0: matrix.a * left + matrix.e,
            x1: matrix.a * right + matrix.e,
            y0: matrix.d * (y - metrics.actualBoundingBoxAscent) + matrix.f,
            y1: matrix.d * (y + metrics.actualBoundingBoxDescent) + matrix.f,
          });
          fill.call(this, text, x, y, max);
        };
      });
      await searchPads(page, 30, 2);
      await page.waitForTimeout(800);
      await page.evaluate(() => {
        (window as unknown as { __drawn: unknown[] }).__drawn.length = 0;
        window.__bd_probe.scene.draw();
      });
      await page.screenshot({ path: `${OUT}/sample-search-phone.png` });
      const result = await page.evaluate(() => {
        const drawn = (window as unknown as { __drawn: Drawn[] }).__drawn,
          height = window.__bd_probe.v1App.Height;
        const upload = drawn.findLast((text) => text.text === 'UPLOAD FILE');
        const over = upload
          ? [
              ...new Set(
                drawn
                  .filter(
                    (text) =>
                      text.text !== 'UPLOAD FILE' &&
                      text.x0 < upload.x1 &&
                      text.x1 > upload.x0 &&
                      text.y0 < upload.y1 &&
                      text.y1 > upload.y0,
                  )
                  .map((text) => text.text),
              ),
            ]
          : ['no UPLOAD FILE'];
        const rows = new Set(
          drawn
            .filter((text) => text.text.startsWith('By ') && text.y1 <= (upload?.y0 ?? height))
            .map((text) => `${text.text}@${Math.round(text.y0)}`),
        ).size;
        return { over, rows };
      });
      return [result.over.length === 0 && result.rows >= 15, result];
    } finally {
      await context.close();
    }
  },
  /** A wheel scroll draws the moved list, with nothing else moving (SPEC-SHARING-BACKEND R15). */
  async 'sample-search-wheel-redraws'(errors) {
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await searchPads(page, 30, 1);
    await page.waitForTimeout(1500);
    const scroll = () =>
      page.evaluate(
        () =>
          (
            window.__bd_probe.scene.OptionsPanel.SelectedBlock as unknown as {
              ResultsScroll: number;
            }
          ).ResultsScroll,
      );
    const before = await scroll();
    const draws = await page.evaluate(async () => {
      const scene = window.__bd_probe.scene,
        draw = scene.draw.bind(scene);
      let count = 0;
      scene.draw = () => {
        count++;
        draw();
      };
      document.querySelector('#stage canvas:last-of-type')?.dispatchEvent(
        new WheelEvent('wheel', {
          deltaY: 200,
          clientX: 640,
          clientY: 400,
          bubbles: true,
          cancelable: true,
        }),
      );
      await new Promise((resolve) => setTimeout(resolve, 300));
      scene.draw = draw;
      return count;
    });
    const moved = (await scroll()) > before;
    await page.close();
    return [moved && draws > 0, { moved, draws }];
  },
  /** A preview that ends clears its row's progress (SPEC-SHARING-BACKEND R15a). */
  async 'sample-preview-end-clears-row'(errors) {
    cdn.seconds = 1;
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await searchPads(page, 30, 1);
    const row0 = await css(page, 0);
    await page.mouse.click(row0.preview, row0.y);
    const played = await waitHeard(page, 2);
    await page.mouse.move(1260, 40);
    const ended = await waitHeard(page, 0);
    await page.waitForTimeout(600);
    const upToDate = await listUpToDate(page);
    await page.close();
    cdn.seconds = 3;
    return [played && ended && upToDate, { played, ended, upToDate }];
  },
  /** A preview the engine has no memory for clears its row (SPEC-SHARING-BACKEND R15a). */
  async 'sample-preview-no-memory-clears-row'(errors) {
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await page.evaluate(() => {
      const port = MessagePort.prototype;
      // eslint-disable-next-line @typescript-eslint/unbound-method -- called with its port below
      const post = port.postMessage as (this: MessagePort, ...args: unknown[]) => void;
      port.postMessage = function (this: MessagePort, message: unknown, ...rest: unknown[]) {
        const command = message as { type?: string };
        post.call(
          this,
          command.type === 'preview' ? { ...command, capacity: 1_000_000_000 } : message,
          ...rest,
        );
      };
    });
    await searchPads(page, 30, 1);
    const row0 = await css(page, 0);
    await page.mouse.click(row0.preview, row0.y);
    const result = await page
      .waitForFunction(
        () => {
          const panel = window.__bd_probe.scene.SoundcloudPanel as unknown as PanelProbe;
          return panel.heard[2] > 0 && !panel.previewing ? panel.heard : null;
        },
        null,
        { timeout: 5000 },
      )
      .then((handle) => handle.jsonValue())
      .catch(() => null);
    await page.close();
    return [result?.[0] === 0, result];
  },
  /** A server that ignores Range and sends no audio is cut off at the bytes asked for, and the row
   * clears (AUDIO-0005). */
  async 'sample-preview-download-capped'(errors) {
    cdn.body = Buffer.alloc(3_000_000, 1);
    cdn.requests = [];
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await searchPads(page, 30, 1);
    await page.evaluate(() => {
      const sizes: number[] = ((window as unknown as { __decoded: number[] }).__decoded = []);
      const context = OfflineAudioContext.prototype;
      // eslint-disable-next-line @typescript-eslint/unbound-method -- called with its context below
      const decode = context.decodeAudioData;
      context.decodeAudioData = function (this: OfflineAudioContext, data: ArrayBuffer) {
        sizes.push(data.byteLength);
        return decode.call(this, data);
      };
    });
    const row0 = await css(page, 0);
    await page.mouse.click(row0.preview, row0.y);
    const cleared = await page
      .waitForFunction(
        () => {
          const panel = window.__bd_probe.scene.SoundcloudPanel as unknown as PanelProbe;
          return (
            (window as unknown as { __decoded: number[] }).__decoded.length > 0 && !panel.previewing
          );
        },
        null,
        { timeout: 8000 },
      )
      .then(() => true)
      .catch(() => false);
    const largest = await page.evaluate(() =>
      Math.max(...(window as unknown as { __decoded: number[] }).__decoded),
    );
    await page.close();
    cdn.body = null;
    const range =
      cdn.requests.find((request) => request.url.includes('/previews/1000.mp3'))?.range ?? '';
    const asked = Number(range.split('-')[1]) + 1;
    return [cleared && largest === asked, { cleared, largest, asked }];
  },
  /** A preview comes only from Freesound's CDN, never by a redirect; a refused row clears
   * (SPEC-SHARING-BACKEND R15a). */
  async 'sample-preview-refuses-other-hosts'(errors) {
    const page = await open(browser, [blk(1, 'Sample', 0, 0)], errors);
    await searchPads(page, 30, 1);
    await page.evaluate(() => {
      const probe = window as unknown as { __fetched: [string, string | undefined][] };
      probe.__fetched = [];
      const original = window.fetch.bind(window);
      window.fetch = (input, init) => {
        if (typeof input === 'string') probe.__fetched.push([input, init?.redirect]);
        return original(input, init);
      };
      const block = window.__bd_probe.scene.OptionsPanel.SelectedBlock as unknown as {
        SearchResults: { Sound: { preview: string } }[];
      };
      block.SearchResults[0].Sound.preview = 'https://elsewhere.invalid/previews/1000.mp3';
    });
    const row0 = await css(page, 0),
      row1 = await css(page, 1);
    await page.mouse.click(row0.preview, row0.y);
    await page.waitForTimeout(1000);
    const cleared = await page.evaluate(
      () => !(window.__bd_probe.scene.SoundcloudPanel as unknown as PanelProbe).previewing,
    );
    await page.mouse.click(row1.preview, row1.y);
    const played = await waitHeard(page, 2);
    const fetched = await page.evaluate(
      () => (window as unknown as { __fetched: [string, string | undefined][] }).__fetched,
    );
    await page.close();
    return [
      cleared &&
        played &&
        JSON.stringify(fetched.filter(([address]) => address.includes('/previews/'))) ===
          JSON.stringify([['https://cdn.freesound.org/previews/1001.mp3', 'error']]),
      { cleared, played, fetched },
    ];
  },
};
