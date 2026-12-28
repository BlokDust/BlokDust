// Deleting the iPad app's account on the website, run by tests/e2e/accounts.ts.
import type { Page, Request } from 'playwright';
import {
  check,
  base,
  device,
  press,
  openAccount,
  settled,
  api,
  googleAccount,
  type AccountTests,
  type Device,
} from './harness.ts';
import { blocksOnStage, openIpadApp } from './ipadPage.ts';
import type { AppSettingsPanel } from '../pageGlobals.ts';
import type { ApiAnswer } from './answers.ts';

async function fromApp(path: string, body: unknown): Promise<ApiAnswer> {
  const response = await fetch(`${base}/api/${path}`, {
    method: 'POST',
    headers: { origin: 'juce://juce.backend', 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
  return (await response.json()) as ApiAnswer;
}

async function approvedKey(website: Device): Promise<string | undefined> {
  const code = await fromApp('device/start', { name: 'BlokDust on iPad' });
  await api(website, 'POST', 'device/approve', { code: code.userCode, approve: true });
  return (await fromApp('device/poll', { deviceCode: code.deviceCode })).key;
}

const appState = async (page: Page) => ({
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

/** The app asks whether its account is still there, and acts on the answer. */
async function askedAfter(page: Page, action: () => Promise<unknown>): Promise<void> {
  const isQuestion = (request: Request) => request.url().includes('/api/me?was=');
  const answered = Promise.race([
    page.waitForEvent('requestfinished', { predicate: isQuestion, timeout: 10000 }),
    page.waitForEvent('requestfailed', { predicate: isQuestion, timeout: 10000 }),
  ]);
  await Promise.all([answered, action()]);
  await page.waitForTimeout(500);
}

/** Focus returns to the app, later than onFocusReturn's one-second guard. */
async function comeBack(page: Page): Promise<void> {
  await page.waitForTimeout(1100);
  await askedAfter(page, () =>
    page.evaluate(() => {
      window.dispatchEvent(new Event('focus'));
    }),
  );
}

/** Last, so its sign-ins don't use up the per-minute limit the tests before it share. */
export const ipadDeletionTests: AccountTests = {
  async 'ipad-website-deletion'() {
    const website = await device();
    await googleAccount(website, 'una', 'una_g');
    const { context, page } = await openIpadApp(await approvedKey(website));
    const kept = { account: 'una_g', blocks: true, keyCleared: false };
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    await comeBack(page);
    const before = await appState(page);
    check(
      'R10b: coming back without deleting changes nothing',
      JSON.stringify(before) === JSON.stringify(kept),
      before,
    );
    await api(website, 'DELETE', 'me', undefined, { origin: base });
    await page.route('**/api/me?was=*', (route) => route.abort(), { times: 1 });
    await comeBack(page);
    const offline = await appState(page);
    check(
      'R10b: offline, the account stays until the app can ask',
      JSON.stringify(offline) === JSON.stringify(kept),
      offline,
    );
    await comeBack(page);
    const after = await appState(page);
    check(
      'R10b: back from deleting on the website, the open account page signs out and the stage empties',
      after.account === null && !after.blocks && after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
  async 'ipad-website-sign-out'() {
    const website = await device();
    await googleAccount(website, 'vic', 'vic_g');
    const { context, page } = await openIpadApp(await approvedKey(website));
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    const apps = (await api(website, 'GET', 'me/apps')).json?.apps ?? [];
    for (const { id } of apps) await api(website, 'DELETE', 'me/apps', { id });
    await comeBack(page);
    const after = await appState(page);
    check(
      'R10b: removing the app on the website instead signs it out and keeps the stage',
      apps.length === 1 && after.account === null && after.blocks && after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
  async 'ipad-website-deletion-relaunch'() {
    const website = await device();
    await googleAccount(website, 'wes', 'wes_g');
    const { context, page } = await openIpadApp(await approvedKey(website));
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    await api(website, 'DELETE', 'me', undefined, { origin: base });
    await askedAfter(page, () => page.reload());
    const after = await appState(page);
    check(
      'R10b: closed while its account is deleted on the website, the app empties its stage when it opens again',
      after.account === null && !after.blocks && after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
  async 'ipad-website-deletion-other-key'() {
    const website = await device();
    await googleAccount(website, 'yan', 'yan_g');
    const { context, page } = await openIpadApp(await approvedKey(website));
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    await api(website, 'DELETE', 'me', undefined, { origin: base });
    await page.evaluate(() => {
      localStorage.setItem('test.key', 'bdk_another_accounts_expired_key');
    });
    await page.reload();
    await page.waitForFunction(() => '__bd_probe' in window && window.__bd_probe.state.started);
    await page.waitForTimeout(2000);
    const after = await appState(page);
    check(
      "R10b: one account's deletion leaves the stage alone once the app holds another's key",
      after.blocks && !after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
  async 'ipad-unreadable-answer'() {
    const website = await device();
    await googleAccount(website, 'xan', 'xan_g');
    const { context, page } = await openIpadApp(await approvedKey(website));
    await openAccount(page);
    await press(page, 'deleteAccount');
    await press(page, 'deleteOk');
    await settled(page);
    await page.route('**/api/me?was=*', (route) =>
      route.fulfill({ status: 200, contentType: 'text/html', body: '<p>Sign in to the wifi</p>' }),
    );
    await comeBack(page);
    const after = await appState(page);
    check(
      'R10b: an answer that is not the account service changes nothing',
      after.account === 'xan_g' && after.blocks && !after.keyCleared,
      after,
    );
    await context.close();
    await website.ctx.close();
  },
};
