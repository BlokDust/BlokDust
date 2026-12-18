import { test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { api } from './api.ts';

function useTestKey(context: TestContext) {
  const dir = mkdtempSync(join(tmpdir(), 'pagination-'));
  const key = join(dir, 'test.p8');
  writeFileSync(
    key,
    generateKeyPairSync('ec', { namedCurve: 'prime256v1' }).privateKey.export({
      type: 'pkcs8',
      format: 'pem',
    }),
  );
  const settings = {
    BLOKDUST_ASC_KEY_ID: 'test',
    BLOKDUST_ASC_ISSUER_ID: 'test',
    BLOKDUST_ASC_KEY_PATH: key,
  };
  for (const [name, value] of Object.entries(settings)) {
    const old = process.env[name];
    context.after(() => {
      if (old === undefined) Reflect.deleteProperty(process.env, name);
      else process.env[name] = old;
    });
    process.env[name] = value;
  }
  context.after(() => {
    rmSync(dir, { recursive: true, force: true });
  });
}
function claims(init: RequestInit) {
  const jwt = new Headers(init.headers).get('authorization') ?? '';
  return JSON.parse(Buffer.from(jwt.split('.')[1], 'base64url').toString()) as {
    scope?: string[];
  };
}

await test('sign each page independently and reject foreign, unrelated or cyclic links', async (context) => {
  useTestKey(context);
  const route = 'appAssetLibraries/library/images';
  const url = 'https://api.appstoreconnect.apple.com/v1/' + route;
  let next = url + '?cursor=second';
  const calls: string[] = [];
  context.mock.method(globalThis, 'fetch', (input: string, init: RequestInit) => {
    assert.deepEqual(claims(init).scope, ['GET ' + input.slice(new URL(input).origin.length)]);
    calls.push(input);
    return Promise.resolve(
      Response.json({
        data: [{ id: String(calls.length) }],
        links: { next: input === url ? next : null },
      }),
    );
  });
  assert.deepEqual(
    (await api(route)).map((row) => row.id),
    ['1', '2'],
  );
  assert.deepEqual(calls, [url, next]);
  for (const bad of ['https://example.invalid/v1/' + route, url + '/different', url]) {
    next = bad;
    await assert.rejects(api(route), /pagination/);
  }
  assert.equal(calls.length, 5);
});

await test('sign writes without a scope, which App Store Connect accepts only for GET', async (context) => {
  useTestKey(context);
  const methods: string[] = [];
  context.mock.method(globalThis, 'fetch', (_input: string, init: RequestInit) => {
    assert.equal(claims(init).scope, undefined);
    methods.push(String(init.method));
    return Promise.resolve(Response.json({ data: { id: 'image' } }));
  });
  await api('appAssetLibraryImages', 'POST', { type: 'appAssetLibraryImages' });
  await api('appAssetLibraryImages/image', 'PATCH', { type: 'appAssetLibraryImages' });
  assert.deepEqual(methods, ['POST', 'PATCH']);
});
