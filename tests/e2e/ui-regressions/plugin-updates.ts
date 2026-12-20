// ui-regressions: the desktop plugins' update notice.
import { readFileSync } from 'node:fs';
import { type BrowserContext } from 'playwright';
import { type RegressionTest } from './harness.ts';
import { openPlugin, plugPatch } from './pluginPage.ts';

const VERSION = (JSON.parse(readFileSync('package.json', 'utf8')) as { version: string }).version;
const [major, minor, patch] = VERSION.split('.').map(Number);
const PATCH = plugPatch([{ id: 't', type: 'source.tone', x: 0, y: 0 }]);
const MAC =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WINDOWS =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Edg/120.0';

/** The plugin page with the Worker's release list answering `latest`; how often it asked. */
async function offered(
  latest: Record<string, unknown>,
  errors: string[],
  { agent = MAC, extra = {} }: { agent?: string; extra?: Record<string, unknown> } = {},
) {
  let asked = 0;
  const setup = async (context: BrowserContext) => {
    await context.addInitScript((ua) => {
      Object.defineProperty(navigator, 'userAgent', { get: () => ua });
    }, agent);
    await context.route('**/api/releases/latest', async (request) => {
      asked++;
      await request.fulfill({
        contentType: 'application/json',
        headers: { 'access-control-allow-origin': '*' },
        body: JSON.stringify(latest),
      });
    });
  };
  const { pg, close } = await openPlugin(PATCH, errors, undefined, false, extra, setup);
  const first = await pg.evaluate(() => window.__bd_probe.update);
  await pg.evaluate(() => window.dispatchEvent(new Event('focus')));
  await pg.waitForTimeout(300);
  await close();
  return { update: first, asked };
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
};
