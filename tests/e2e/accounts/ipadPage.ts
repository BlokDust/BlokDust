// The iPad app's page, for tests/e2e/accounts.ts.
import type { Page } from 'playwright';
import { base, browser } from './harness.ts';
import type { SentMessage } from '../pageGlobals.ts';

/** The iPad app's page on a fake JUCE backend, signed in when given a key. */
export async function openIpadApp(signedInKey?: string) {
  const context = await browser.newContext({ viewport: { width: 1180, height: 820 } });
  await context.addInitScript(
    ([site, key]) => {
      const listeners: Partial<Record<string, ((payload: unknown) => void)[]>> = {},
        sent: SentMessage[] = [];
      window.__sent = sent;
      window.__bd_pluginSite = site;
      const fire = (id: string, payload: unknown) =>
        setTimeout(() => {
          listeners[id]?.forEach((listener) => {
            listener(payload);
          });
        }, 20);
      window.__JUCE__ = {
        backend: {
          addEventListener: (id: string, listener: (payload: unknown) => void) => {
            (listeners[id] ??= []).push(listener);
          },
          emitEvent: (id: string, payload: unknown) => {
            sent.push({ id, v: payload });
            if (id === 'bd_patchList')
              fire('bd_patchList', { req: (payload as { req: number }).req, items: [] });
            // The system's Apple sheet: Apple's code (the mock reads the user and the nonce from
            // it).
            if (id === 'bd_nativeApple')
              fire('bd_nativeAppleDone', { code: `zed~${(payload as { nonce: string }).nonce}` });
            if (id === 'bd_hello') {
              fire('bd_patch', {
                patch: JSON.stringify({
                  format: 'blokdust.patch',
                  version: 2,
                  seed: 1,
                  blocks: [{ id: 't', type: 'source.tone', x: 0, y: 0, params: {} }],
                }),
                ids: { t: 1 },
                ios: true,
                standalone: true,
              });
              fire('bd_account', {
                key: localStorage.getItem('test.key') ?? key,
                name: 'BlokDust on iPad',
                browser: true,
                native: true,
              });
            }
          },
        },
      };
    },
    [`${base}/`, signedInKey] as const,
  );
  const page = await context.newPage();
  page.on('pageerror', (error) => {
    console.error(`  ipad page error: ${error.message}`);
  });
  await page.goto(`${base}/index.html`);
  await page.waitForFunction(
    () => '__bd_probe' in window && window.__bd_probe.state.started,
    null,
    {
      timeout: 20000,
    },
  );
  await page.waitForTimeout(1200);
  return { context, page };
}

export const blocksOnStage = (page: Page) =>
  page.evaluate(() => window.__bd_probe.scene.host.hasBlocks());
