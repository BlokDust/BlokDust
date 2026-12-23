// Ending BlokDust's access to an Apple account (SPEC-SHARING-ACCOUNTS R10a).
import {
  OUT,
  base,
  check,
  device,
  mocks,
  openAccount,
  openApp,
  pp,
  press,
  settled,
  type AccountTests,
} from './harness.ts';
import type { ApiAnswer } from './answers.ts';

const revoked = (user: string) =>
  mocks.appleRevokes.filter(({ token }) => token.startsWith(`refresh-${user}-`));
async function until(done: () => boolean): Promise<void> {
  for (let i = 0; i < 50 && !done(); i++) await new Promise((resolve) => setTimeout(resolve, 100));
}
const retryDaily = () => fetch(`${base}/__scheduled?cron=17+3+*+*+*`);

async function appSignIn(user: string): Promise<string> {
  const post = async (path: string, body: unknown) =>
    (await (
      await fetch(`${base}/api/app/${path}`, { method: 'POST', body: JSON.stringify(body) })
    ).json()) as ApiAnswer;
  const { id, nonce } = await post('apple/nonce', {});
  return (
    (await post('apple', { id, code: `${user}~${nonce}`, name: 'BlokDust on iPad' })).key ?? ''
  );
}

/** The website's sign-in, without a page: follows the redirects with a cookie jar. */
async function webSignIn(
  provider: 'google' | 'apple',
  user: string,
  jar: Map<string, string>,
): Promise<void> {
  await fetch(`${mocks.url}/google/next?user=${user}`);
  let to = `${base}/api/auth/${provider}/start`;
  for (let i = 0; i < 3; i++) {
    const response = await fetch(to, { redirect: 'manual', headers: { cookie: cookies(jar) } });
    for (const line of response.headers.getSetCookie()) {
      const [name, ...value] = line.split(';')[0].split('=');
      jar.set(name, value.join('='));
    }
    to = response.headers.get('location') ?? '';
  }
}
const cookies = (jar: Map<string, string>) =>
  [...jar].map(([name, value]) => `${name}=${value}`).join('; ');

const deleteWith = async (key: string) => {
  const response = await fetch(`${base}/api/me`, {
    method: 'DELETE',
    headers: { authorization: `Bearer ${key}` },
  });
  return { status: response.status, json: (await response.json()) as ApiAnswer };
};

export const appleRevokeTests: AccountTests = {
  async 'apple-revoke'() {
    const key = await appSignIn('rita');
    await webSignIn('apple', 'rita', new Map());
    const answer = await deleteWith(key);
    await until(() => revoked('rita').length >= 2);
    check(
      'R10a: deleting the account revokes its Apple tokens, each with the id it was issued to',
      answer.status === 200 &&
        answer.json.removeFromApple === false &&
        revoked('rita')
          .map(({ client }) => client)
          .sort()
          .join(',') === 'test-apple-client,test.app.id',
      { answer, revoked: revoked('rita') },
    );
  },

  async 'apple-revoke-retry'() {
    const key = await appSignIn('sven');
    mocks.appleDown(true);
    const answer = await deleteWith(key);
    await until(() => revoked('sven').length >= 1);
    mocks.appleDown(false);
    const gone = await fetch(`${base}/api/me`, { headers: { authorization: `Bearer ${key}` } });
    check(
      'R10a: with Apple out of reach the account is still deleted',
      answer.status === 200 && ((await gone.json()) as ApiAnswer).user === null,
      answer,
    );
    await retryDaily();
    await until(() => revoked('sven').length >= 2);
    await retryDaily();
    await new Promise((resolve) => setTimeout(resolve, 500));
    check(
      'R10a: the daily job revokes what is owed, once',
      revoked('sven')
        .map(({ down }) => down)
        .join(',') === 'true,false',
      revoked('sven'),
    );
  },

  async 'apple-revoke-unlink'() {
    const jar = new Map<string, string>();
    await webSignIn('apple', 'tara', jar);
    await webSignIn('google', 'tara', jar);
    const response = await fetch(`${base}/api/me/methods`, {
      method: 'DELETE',
      headers: { cookie: cookies(jar), origin: base },
      body: JSON.stringify({ kind: 'apple' }),
    });
    await until(() => revoked('tara').length >= 1);
    check(
      'R10a: removing Apple from SIGN-IN METHODS revokes its token',
      response.status === 200 && revoked('tara').length === 1,
      { status: response.status, revoked: revoked('tara') },
    );
  },

  async 'apple-revoke-by-hand'() {
    const uma = await device();
    await fetch(`${mocks.url}/google/next?user=uma-tokenless`);
    await openApp(uma);
    await openAccount(uma.page);
    await Promise.all([
      uma.page.waitForURL(/account=/, { timeout: 20000 }),
      press(uma.page, 'apple', 0),
    ]);
    await uma.page.evaluate(async () => {
      await fetch('api/me/handle', {
        method: 'PUT',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ handle: 'uma_a' }),
      });
    });
    await openApp(uma, '?account=manage');
    await openAccount(uma.page);
    await press(uma.page, 'deleteAccount');
    await press(uma.page, 'deleteOk');
    await settled(uma.page);
    const after = await pp(uma.page);
    await uma.page.screenshot({ path: `${OUT}/apple-by-hand.png` });
    check(
      'R10a: with no token kept, the account goes and the page says how to remove BlokDust at Apple',
      after.account === null && after.message.includes('choose Sign in with Apple'),
      after,
    );
    await uma.ctx.close();
  },
};
