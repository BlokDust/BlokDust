import { test } from 'node:test';
import assert from 'node:assert/strict';
import { type Resource, type api } from './api.ts';
import { group, plan, reference, type Draft } from './draft.ts';
import { checkListing, hash, listing, parseManifest, type Asset } from './package.ts';
import { transfer } from './reservation.ts';
import { upload } from './upload.ts';

function asset(file: string, kind: Asset['kind'] = 'screenshot'): Asset {
  const bytes = Buffer.from(file);
  return { file, kind, bytes, sha256: hash(bytes) };
}
const first = asset('a.png'),
  second = asset('b.png');
function resource(type: string, id = type): Resource {
  return { type, id, attributes: {} };
}
function draft(): Draft {
  return {
    versionString: '1.0',
    library: resource('appAssetLibraries'),
    info: resource('appInfoLocalizations'),
    version: resource('appStoreVersionLocalizations'),
    media: [],
    groups: [{ kind: 'screenshot', rows: [] }],
  };
}

await test('validate listing and reject path traversal, wrong app, duplicate assets and unlisted fields', () => {
  checkListing();
  const entry = { kind: first.kind, file: first.file, sha256: first.sha256 };
  const phone = asset('phone.png', 'iphoneLargeScreenshot');
  const phoneEntry = { kind: phone.kind, file: phone.file, sha256: phone.sha256 };
  const pack = {
    schemaVersion: 1,
    locale: 'en-US',
    bundleId: 'com.funputs.blokdust',
    assets: [entry, phoneEntry],
  };
  assert.deepEqual(parseManifest(pack), [entry, phoneEntry]);
  for (const change of [
    { assets: [{ ...entry, file: '../a.png' }, phoneEntry] },
    { bundleId: 'other' },
    { assets: [entry, entry, phoneEntry] },
    { assets: [entry] },
    { assets: [phoneEntry] },
    { listing },
    { assets: [] },
  ]) {
    assert.throws(() => parseManifest({ ...pack, ...change }));
  }
});
await test('refuse stale approval, unmanaged placements and incomplete byte ranges', async () => {
  const target = draft();
  const digest = plan(target, [first]).digest;
  target.info.attributes.name = 'edited';
  const deny = () => assert.fail('unexpected write');
  await assert.rejects(upload(target, [first], digest, deny), /Review/);
  target.groups[0].rows.push(resource('appAssetLibraryPlacements'));
  await assert.rejects(upload(target, [first], plan(target, [first]).digest, deny), /Review/);
  await assert.rejects(transfer(first.bytes, []), /Incomplete/);
});
await test('reserve, send exact chunks, commit, place, order and update only draft text', async (context) => {
  const target = draft();
  const assets = [first, second];
  const bytes: Buffer[] = [];
  context.mock.method(globalThis, 'fetch', (url: string, init: RequestInit) => {
    assert.equal(url, 'https://example.invalid/part');
    assert.equal(init.method, 'PUT');
    assert.ok(init.body instanceof Uint8Array);
    bytes.push(Buffer.from(init.body));
    return Promise.resolve(new Response());
  });
  const paths: string[] = [];
  const mock: typeof api = (path, method, data) => {
    method ??= 'GET';
    paths.push(method + ' ' + path);
    const row = resource(path, String(paths.length));
    if (path === 'appAssetLibraryImages')
      row.attributes.uploadOperations = [
        { offset: 2, length: 3 },
        { offset: 0, length: 2 },
      ].map((range) => ({
        ...range,
        method: 'PUT',
        url: 'https://example.invalid/part',
        requestHeaders: [],
      }));
    if (method === 'GET') row.attributes.state = 'COMPLETE';
    if (path === 'appAssetLibraryPlacementOrderingRequests')
      assert.deepEqual(
        (
          data as { relationships: { orderedPlacements: { data: { id: string }[] } } }
        ).relationships.orderedPlacements.data.map((x) => x.id),
        ['4', '8'],
      );
    return Promise.resolve([row]);
  };
  await upload(target, assets, plan(target, assets).digest, mock);
  assert.equal(Buffer.concat(bytes).toString(), 'a.pngb.png');
  assert.deepEqual(paths.slice(-5), [
    'POST appAssetLibraryPlacementOrderingRequests',
    'GET appInfoLocalizations/appInfoLocalizations',
    'PATCH appInfoLocalizations/appInfoLocalizations',
    'GET appStoreVersionLocalizations/appStoreVersionLocalizations',
    'PATCH appStoreVersionLocalizations/appStoreVersionLocalizations',
  ]);
});
await test('a matching draft needs no remote mutations', async () => {
  const target = draft();
  target.info.attributes = { ...listing.info };
  target.version.attributes = { ...listing.version };
  const media = resource('appAssetLibraryImages');
  media.attributes = {
    state: 'COMPLETE',
    fileSize: first.bytes.length,
    referenceName: reference(first),
  };
  target.media.push(media);
  target.groups[0].rows.push({
    ...resource('appAssetLibraryPlacements'),
    relationships: { image: { data: { id: media.id } } },
  });
  await upload(target, [first], plan(target, [first]).digest, () =>
    assert.fail('unexpected write'),
  );
});
await test('iPhone screenshots go to the iPhone profiles, iPad media to the iPad profile', () => {
  assert.equal(group('screenshot'), 'IPAD_13_PROFILE');
  assert.equal(group('preview'), 'IPAD_13_PROFILE');
  assert.equal(group('iphoneLargeScreenshot'), 'IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE');
  assert.equal(group('iphoneMediumScreenshot'), 'IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE');
  assert.equal(group('header'), 'DEFAULT_PROFILE');
});
