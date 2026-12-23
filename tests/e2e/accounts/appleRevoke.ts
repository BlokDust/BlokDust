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
  server,
  settled,
  type AccountTests,
  type Device,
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

const removeApple = async (jar: Map<string, string>) => {
  const response = await fetch(`${base}/api/me/methods`, {
    method: 'DELETE',
    headers: { cookie: cookies(jar), origin: base },
    body: JSON.stringify({ kind: 'apple' }),
  });
  return { status: response.status, json: (await response.json()) as ApiAnswer };
};
const deleteWith = async (key: string) => {
  const response = await fetch(`${base}/api/me`, {
    method: 'DELETE',
    headers: { authorization: `Bearer ${key}` },
  });
  return { status: response.status, json: (await response.json()) as ApiAnswer };
};

/** A device signed in through the page with an Apple account whose token was never kept. */
async function olderAppleAccount(user: string): Promise<Device> {
  const made = await device();
  await fetch(`${mocks.url}/google/next?user=${user}-tokenless`);
  await openApp(made);
  await openAccount(made.page);
  await Promise.all([
    made.page.waitForURL(/account=/, { timeout: 20000 }),
    press(made.page, 'apple', 0),
  ]);
  await made.page.evaluate(async (handle) => {
    await fetch('api/me/handle', {
      method: 'PUT',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ handle }),
    });
  }, `${user}_a`);
  return made;
}

const pairs = (list: { client: string; token: string }[]) =>
  list
    .map(({ client, token }) => `${token}@${client}`)
    .sort()
    .join(' ');
const issued = (user: string) =>
  mocks.appleIssued.filter(({ token }) => token.startsWith(`refresh-${user}-`));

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
        issued('rita').length === 2 &&
        pairs(issued('rita')) === pairs(revoked('rita')),
      { answer, issued: issued('rita'), revoked: revoked('rita') },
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

  async 'apple-revoke-orphans'() {
    await appSignIn('vera');
    const stuck = Array.from(
      { length: 25 },
      (_, i) => `('refresh-stuck-${i}', 'test.app.id', 'nobody', ${i})`,
    );
    await server.sql(
      `INSERT INTO apple_tokens (token, client_id, subject, created) VALUES ${stuck.join(', ')},
        ('refresh-late-1', 'test.app.id', 'unlinked', 1000)`,
    );
    for (let i = 0; i < 3 && !revoked('late').length; i++) await retryDaily();
    check(
      'R10a: a token whose Apple sign-in is gone is revoked, however many others keep failing',
      revoked('late').length === 1,
      revoked('late'),
    );
    check(
      'R10a: the daily job leaves the token of an Apple sign-in still in use',
      issued('vera').length === 1 && revoked('vera').length === 0,
      revoked('vera'),
    );
    await server.sql("DELETE FROM apple_tokens WHERE token LIKE 'refresh-stuck-%'");
  },

  async 'apple-revoke-unlink'() {
    const unlink = async (user: string) => {
      const jar = new Map<string, string>();
      await webSignIn('apple', user, jar);
      const alone = await removeApple(jar);
      await webSignIn('google', user, jar);
      return { alone, answer: await removeApple(jar) };
    };
    const kept = await unlink('tara'),
      older = await unlink('tess-tokenless');
    await until(() => revoked('tara').length >= 1);
    check(
      'R10a: removing Apple from SIGN-IN METHODS revokes its token; refused as the last way in, it does not',
      kept.alone.status === 409 &&
        kept.answer.status === 200 &&
        kept.answer.json.removeFromApple === false &&
        pairs(revoked('tara')) === pairs(issued('tara')),
      { kept, revoked: revoked('tara') },
    );
    check(
      'R10a: removing Apple with no token kept says it is left to the person',
      older.answer.status === 200 && older.answer.json.removeFromApple === true,
      older,
    );
  },

  async 'apple-revoke-by-hand'() {
    const uma = await olderAppleAccount('uma');
    await fetch(`${mocks.url}/google/next?user=uma`);
    await openApp(uma, '?account=manage');
    await openAccount(uma.page);
    await press(uma.page, 'methods');
    await Promise.all([
      uma.page.waitForURL(/account=/, { timeout: 20000 }),
      press(uma.page, 'addGoogle', 0),
    ]);
    await openApp(uma, '?account=manage');
    await openAccount(uma.page);
    await press(uma.page, 'methods');
    await press(uma.page, 'remove1');
    await settled(uma.page);
    const unlinked = await pp(uma.page);
    await uma.page.screenshot({ path: `${OUT}/apple-unlink-by-hand.png` });
    check(
      'R10a: with no token kept, removing Apple says how to remove BlokDust at Apple',
      unlinked.rows.join(',') === 'Google' &&
        unlinked.message.startsWith('Apple removed. ') &&
        unlinked.message.includes('choose Sign in with Apple'),
      unlinked,
    );
    await uma.ctx.close();

    const wes = await olderAppleAccount('wes');
    await openApp(wes, '?account=manage');
    await openAccount(wes.page);
    await press(wes.page, 'deleteAccount');
    await press(wes.page, 'deleteOk');
    await settled(wes.page);
    const after = await pp(wes.page);
    await wes.page.screenshot({ path: `${OUT}/apple-by-hand.png` });
    check(
      'R10a: with no token kept, the account goes and the page says how to remove BlokDust at Apple',
      after.account === null &&
        after.message.startsWith('Account deleted. ') &&
        after.message.includes('choose Sign in with Apple'),
      after,
    );
    await wes.ctx.close();
  },
};
