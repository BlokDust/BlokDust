// The iPad app signs in natively (SHARING-0012), run by tests/e2e/accounts.ts.
import type { Page } from 'playwright';
import {
  OUT,
  check,
  mocks,
  base,
  browser,
  device,
  openApp,
  press,
  openAccount,
  settled,
  corners,
  api,
  googleAccount,
  type AccountTests,
} from './harness.ts';
import type { SentMessage } from '../pageGlobals.ts';
import type { AppSettingsPanel } from '../pageGlobals.ts';
import type { ApiAnswer } from './answers.ts';

/** The iPad app's page on a fake JUCE backend, signed in when given a key. */
async function openIpadApp(signedInKey?: string) {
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
              fire('bd_account', { key, name: 'BlokDust on iPad', browser: true, native: true });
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

const blocksOnStage = (page: Page) => page.evaluate(() => window.__bd_probe.scene.host.hasBlocks());

export const ipadTests: AccountTests = {
  /** SHARING-0012: the iPad app signs in natively with Apple (a server nonce, used once) or a
   * passkey, gets a key; the site serves apple-app-site-association. */
  async 'ipad-native'() {
    const PLUGIN_ORIGIN = 'juce://juce.backend';
    const app = async (path: string, body?: unknown, key?: string, method = 'POST') => {
      const response = await fetch(`${base}/api/${path}`, {
        method,
        headers: {
          origin: PLUGIN_ORIGIN,
          'content-type': 'application/json',
          ...(key ? { authorization: `Bearer ${key}` } : {}),
        },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
      return {
        status: response.status,
        json: (await response.json().catch(() => null)) as ApiAnswer | null,
      };
    };
    const aasa = await fetch(`${base}/.well-known/apple-app-site-association`).then(
      async (response) => ({
        status: response.status,
        type: response.headers.get('content-type'),
        json: (await response.json().catch(() => null)) as ApiAnswer | null,
      }),
    );
    check(
      'SHARING-0012: the site publishes apple-app-site-association for the app (webcredentials)',
      aasa.status === 200 &&
        (aasa.type ?? '').includes('json') &&
        aasa.json?.webcredentials?.apps?.[0] === 'test-team.test.app.id',
      aasa,
    );
    const n1 = await app('app/apple/nonce');
    const a1 = await app('app/apple', {
      id: n1.json?.id,
      code: `ivy~${n1.json?.nonce}`,
      name: 'BlokDust on iPad',
    });
    const named = await app('me/handle', { handle: 'ivy_a' }, a1.json?.key, 'PUT');
    const again = await app('app/apple', {
      id: n1.json?.id,
      code: `ivy~${n1.json?.nonce}`,
      name: 'BlokDust on iPad',
    });
    const n2 = await app('app/apple/nonce');
    const wrong = await app('app/apple', { id: n2.json?.id, code: 'ivy~not-the-nonce', name: 'x' });
    const n3 = await app('app/apple/nonce');
    const a3 = await app('app/apple', {
      id: n3.json?.id,
      code: `ivy~${n3.json?.nonce}`,
      name: 'BlokDust on iPad',
    });
    check(
      'SHARING-0012: Sign in with Apple in the app makes the account and a key; it names itself there; a nonce works once and must match',
      a1.status === 200 &&
        (a1.json?.key ?? '').startsWith('bdk_') &&
        a1.json?.fresh === true &&
        named.status === 200 &&
        again.status === 400 &&
        wrong.status === 401 &&
        a3.status === 200 &&
        a3.json?.fresh === false &&
        a3.json.user?.handle === 'ivy_a',
      {
        a1: a1.status,
        fresh: a1.json?.fresh,
        named: named.status,
        again: again.status,
        wrong: wrong.status,
        a3: a3.json && { ...a3.json, key: undefined },
      },
    );
    // The same Apple account on the website: the same BlokDust account.
    const web = await device();
    await fetch(`${mocks.url}/google/next?user=ivy`);
    await openApp(web);
    await openAccount(web.page);
    await Promise.all([
      web.page.waitForURL(/account=/, { timeout: 20000 }).catch(() => {}),
      press(web.page, 'apple', 0),
    ]);
    await web.page
      .waitForFunction(
        () => '__bd_probe' in window && window.__bd_probe.corners.me === 'ivy_a',
        null,
        {
          timeout: 20000,
        },
      )
      .catch(() => {});
    check(
      "… and the website's Apple sign-in reaches the same account",
      (await corners(web.page)).me === 'ivy_a',
      await corners(web.page),
    );
    // SPEC-SHARING-ACCOUNTS R10, R12: a paired app links to the web account controls.
    await openApp(web, '?account=manage');
    const manage = await web.page.evaluate(() => {
      const panel = window.__bd_probe.scene.SettingsPanel as AppSettingsPanel;
      return (
        panel.Open && panel.accountPage.View === 'main' && !!panel.accountCentre('deleteAccount')
      );
    });
    check('R12: the web link offers deletion without starting it', manage);
    check(
      'R12: a reload does not open account settings again',
      !new URL(web.page.url()).searchParams.has('account'),
      web.page.url(),
    );
    await web.ctx.close();
    // Passkeys: a website account's passkey answers the app's challenge.
    const kit = await device();
    await openApp(kit);
    await openAccount(kit.page);
    await press(kit.page, 'passkey');
    await kit.page.waitForFunction(
      () =>
        (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage.View === 'create',
      null,
      { timeout: 10000 },
    );
    await kit.page.fill('#accountHandleInput', 'kit_p');
    await press(kit.page, 'submit');
    await settled(kit.page);
    const viaPasskey = await kit.page.evaluate(async (b) => {
      const post = (path: string, body: unknown) =>
        fetch(`${b}/api/${path}`, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
        }).then(async (response) => ({
          status: response.status,
          json: (await response.json()) as ApiAnswer,
        }));
      const challenge = await post('app/passkey/options', {});
      const dec = (base64url: string) =>
        Uint8Array.from(
          atob(
            base64url
              .replace(/-/g, '+')
              .replace(/_/g, '/')
              .padEnd(Math.ceil(base64url.length / 4) * 4, '='),
          ),
          (char) => char.charCodeAt(0),
        );
      const enc = (buf: ArrayBuffer) =>
        btoa(String.fromCharCode(...new Uint8Array(buf)))
          .replace(/\+/g, '-')
          .replace(/\//g, '_')
          .replace(/=+$/, '');
      const cred = (await navigator.credentials.get({
        publicKey: {
          challenge: dec(challenge.json.options?.challenge ?? ''),
          rpId: challenge.json.rpId,
          userVerification: 'preferred',
        },
      })) as PublicKeyCredential;
      const assertion = cred.response as AuthenticatorAssertionResponse;
      const response = {
        id: cred.id,
        rawId: enc(cred.rawId),
        type: 'public-key',
        clientExtensionResults: {},
        authenticatorAttachment: 'platform',
        response: {
          clientDataJSON: enc(assertion.clientDataJSON),
          authenticatorData: enc(assertion.authenticatorData),
          signature: enc(assertion.signature),
          userHandle: assertion.userHandle ? enc(assertion.userHandle) : undefined,
        },
      };
      const done = await post('app/passkey', {
        id: challenge.json.id,
        response,
        name: 'BlokDust on iPad',
      });
      const replay = await post('app/passkey', {
        id: challenge.json.id,
        response,
        name: 'BlokDust on iPad',
      });
      return {
        rp: challenge.json.rpId,
        status: done.status,
        key: (done.json.key ?? '').slice(0, 4),
        handle: done.json.user?.handle,
        replay: replay.status,
      };
    }, base);
    check(
      "SHARING-0012: a passkey answers the app's challenge (kept by id, once) and the app gets a key",
      viaPasskey.status === 200 &&
        viaPasskey.key === 'bdk_' &&
        viaPasskey.handle === 'kit_p' &&
        viaPasskey.replay === 400,
      viaPasskey,
    );
    await kit.ctx.close();
  },
  /** SHARING-0012: the iPad app's SIGN IN offers Apple, a passkey and the code; Apple's answer
   * becomes the app's key, and a new account names itself in the app. */
  async 'ipad-app-sign-in'() {
    const { context: pctx, page: pg } = await openIpadApp();
    await openAccount(pg);
    const ways = await pg.evaluate(() =>
      ['apple', 'passkey', 'browser', 'google'].map(
        (name) => !!(window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountCentre(name),
      ),
    );
    await pg.mouse.move(5, 5);
    await pg.waitForTimeout(200);
    await pg.screenshot({ path: `${OUT}/ipad-sign-in.png` });
    // The app's sign-in shares a per-minute limit with the plugins' codes (the tests before used
    // it): refused, wait it out.
    for (let attempt = 0; attempt < 2; attempt++) {
      await press(pg, 'apple', 300);
      await pg
        .waitForFunction(
          () => {
            const account = (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage;
            return account.View === 'name' || (!account.Busy && !!account.Message);
          },
          null,
          { timeout: 15000 },
        )
        .catch(() => {});
      if (
        !(
          await pg.evaluate(
            () => (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage.Message,
          )
        ).includes('too many requests')
      )
        break;
      await new Promise((resolve) => setTimeout(resolve, 61_000));
    }
    const kept = await pg.evaluate(() =>
      (window.__sent ?? [])
        .filter((message) => message.id === 'bd_accountSave')
        .map((message) => message.v as { key?: string } | undefined)
        .pop(),
    );
    await pg.waitForTimeout(800);
    await pg.fill('#accountHandleInput', 'zed_a');
    await press(pg, 'submit');
    await settled(pg);
    const after = await pg.evaluate(
      () => (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage.Account?.handle,
    );
    check(
      'SHARING-0012: the iPad app offers SIGN IN WITH APPLE, SIGN IN WITH PASSKEY and the code; Apple gives it a key and a new account names itself there',
      JSON.stringify(ways) === '[true,true,true,false]' &&
        (kept?.key ?? '').startsWith('bdk_') &&
        after === 'zed_a',
      { ways, kept: kept?.key?.slice(0, 4), after },
    );
    // SPEC-SHARING-ACCOUNTS R10, R12
    await openAccount(pg);
    await pg.mouse.move(5, 5);
    await pg.screenshot({ path: `${OUT}/ipad-account.png` });
    await press(pg, 'deleteAccount');
    await pg.mouse.move(5, 5);
    await pg.screenshot({ path: `${OUT}/ipad-delete.png` });
    await press(pg, 'deleteCancel');
    const view = () =>
      pg.evaluate(() => {
        const page = (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage;
        return [page.View, page.Account?.handle ?? null];
      });
    check('R10: cancelling keeps the account', JSON.stringify(await view()) === '["main","zed_a"]');
    for (const tab of [0, 1, 2, -1]) {
      await press(pg, 'deleteAccount');
      const x = await pg.evaluate(
        (index) =>
          index < 0
            ? 954
            : window.__bd_probe.scene.SettingsPanel.MenuItems[index].Position.x / devicePixelRatio,
        tab,
      );
      await pg.mouse.click(x, 42);
      await pg.waitForTimeout(900);
      check(
        `R10: leaving confirmation via ${tab < 0 ? 'X' : 'tab ' + tab} cancels immediately`,
        JSON.stringify(await view()) === '["main","zed_a"]',
      );
      await openAccount(pg);
    }
    await press(pg, 'deleteAccount');
    await pg.route(
      '**/api/me',
      async (route) => {
        await route.fulfill({ status: 503, json: { error: 'Try again later' } });
      },
      { times: 1 },
    );
    await press(pg, 'deleteOk');
    await settled(pg);
    check(
      'R10: a failed deletion keeps the account and allows retry',
      JSON.stringify(await view()) === '["delete","zed_a"]' &&
        (await pg.evaluate(
          () =>
            (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage.Message ===
            'Try again later',
        )),
    );
    const answers = { held: 0, captured: () => {}, release: () => {}, delivered: () => {} };
    const captured = new Promise<void>((resolve) => {
      answers.captured = resolve;
    });
    const delivered = new Promise<void>((resolve) => {
      answers.delivered = resolve;
    });
    const released = new Promise<void>((resolve) => {
      answers.release = resolve;
    });
    await pg.route('**/api/me?*', async (route) => {
      if (route.request().method() !== 'GET' || answers.held > 0) {
        await route.fallback();
        return;
      }
      answers.held++;
      const response = await route.fetch();
      answers.captured();
      await released;
      await route.fulfill({ response });
      await (await route.request().response())?.finished();
      answers.delivered();
    });
    await press(pg, 'deleteCancel');
    await openAccount(pg);
    await captured;
    await press(pg, 'deleteAccount');
    await press(pg, 'deleteOk');
    await settled(pg);
    answers.release();
    await delivered;
    await pg.waitForTimeout(100);
    check(
      'R10: an answer asked for before the deletion does not bring the account back',
      answers.held === 1 && JSON.stringify(await view()) === '["main",null]',
      { held: answers.held, view: await view() },
    );
    const me = await fetch(`${base}/api/me`, {
      headers: { authorization: `Bearer ${kept?.key ?? ''}` },
    });
    const result = (await me.json()) as ApiAnswer;
    check(
      'R10: confirming deletes the account, revokes the native key and clears the app',
      result.user === null &&
        JSON.stringify(await view()) === '["main",null]' &&
        (await pg.evaluate(
          (key) =>
            window.__sent?.some(
              (message) =>
                message.id === 'bd_accountClear' && (message.v as { key?: string }).key === key,
            ) ?? false,
          kept?.key,
        )),
    );
    check('R10b: deleting in the app empties the stage', !(await blocksOnStage(pg)));
    await pctx.close();
  },
  async 'ipad-website-deletion'() {
    const website = await device();
    await googleAccount(website, 'una', 'una_g');
    const fromApp = async (path: string, body: unknown) =>
      (await (
        await fetch(`${base}/api/${path}`, {
          method: 'POST',
          headers: { origin: 'juce://juce.backend', 'content-type': 'application/json' },
          body: JSON.stringify(body),
        })
      ).json()) as ApiAnswer;
    const code = await fromApp('device/start', { name: 'BlokDust on iPad' });
    await api(website, 'POST', 'device/approve', { code: code.userCode, approve: true });
    const { key } = await fromApp('device/poll', { deviceCode: code.deviceCode });
    const { context, page } = await openIpadApp(key);
    const state = async () => ({
      account: await page.evaluate(
        () =>
          (window.__bd_probe.scene.SettingsPanel as AppSettingsPanel).accountPage.Account?.handle ??
          null,
      ),
      blocks: await blocksOnStage(page),
      keyCleared: await page.evaluate(
        () => window.__sent?.some((message) => message.id === 'bd_accountClear') ?? false,
      ),
    });
    const comeBack = async () => {
      await page.waitForTimeout(1100);
      await page.evaluate(() => {
        window.dispatchEvent(new Event('focus'));
      });
      await page.waitForTimeout(800);
    };
    const kept = { account: 'una_g', blocks: true, keyCleared: false };
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    await comeBack();
    const before = await state();
    check(
      'R10b: coming back without deleting changes nothing',
      JSON.stringify(before) === JSON.stringify(kept),
      before,
    );
    await api(website, 'DELETE', 'me', undefined, { origin: base });
    await page.route('**/api/me', (route) => route.abort(), { times: 1 });
    await comeBack();
    const offline = await state();
    check(
      'R10b: offline, the account stays until the app can ask',
      JSON.stringify(offline) === JSON.stringify(kept),
      offline,
    );
    await comeBack();
    const after = await state();
    check(
      'R10b: back from deleting on the website, the open account page signs out and the stage empties',
      after.account === null && !after.blocks && after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
};
