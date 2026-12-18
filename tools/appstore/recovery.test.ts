import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Resource, api } from './api.ts';
import { plan, reference, type Draft } from './draft.ts';
import { hash, listing, type Asset } from './package.ts';
import { upload } from './upload.ts';

const bytes = Buffer.from('image');
const asset: Asset = { file: 'shot.png', kind: 'screenshot', bytes, sha256: hash(bytes) };
function fixture(): Draft {
  return {
    library: { type: 'appAssetLibraries', id: 'library', attributes: {} },
    versionString: '1.0',
    version: {
      type: 'appStoreVersionLocalizations',
      id: 'version',
      attributes: { ...listing.version },
    },
    info: { type: 'appInfoLocalizations', id: 'info', attributes: { ...listing.info } },
    media: [],
    groups: [{ kind: 'screenshot', rows: [] }],
  };
}
await test('an omitted kind still blocks on existing placements', () => {
  const draft = fixture();
  draft.groups.push({
    kind: 'preview',
    rows: [{ type: 'appAssetLibraryPlacements', id: 'preview', attributes: {} }],
  });
  assert.deepEqual(plan(draft, [asset]).blockers, ['Unmanaged preview placement']);
});
await test('an edit between approval and the metadata write stops the patch', async () => {
  const draft = fixture();
  draft.info.attributes.name = 'old';
  const mock: typeof api = (path, method) => {
    assert.equal(path, 'appInfoLocalizations/info');
    assert.equal(method ?? 'GET', 'GET');
    return Promise.resolve([{ ...draft.info, attributes: { name: 'edited elsewhere' } }]);
  };
  await assert.rejects(upload(draft, [], plan(draft, []).digest, mock), /changed/);
});
await test('retry a failed PUT on the same reservation without creating another asset', async (context) => {
  const draft = fixture();
  const row: Resource = {
    type: 'appAssetLibraryImages',
    id: 'reserved',
    attributes: {
      state: 'AWAITING_UPLOAD',
      fileSize: bytes.length,
      referenceName: reference(asset),
      uploadOperations: [
        {
          offset: 0,
          length: bytes.length,
          method: 'PUT',
          url: 'https://example.invalid/part',
          requestHeaders: [],
        },
      ],
    },
  };
  let attempts = 0;
  context.mock.method(globalThis, 'fetch', () =>
    Promise.resolve(new Response(null, { status: ++attempts === 1 ? 503 : 200 })),
  );
  const paths: string[] = [];
  const mock: typeof api = (path, method) => {
    paths.push((method ?? 'GET') + ' ' + path);
    if (path === row.type) draft.media.push(row);
    if (method === 'PATCH') row.attributes.state = 'COMPLETE';
    return Promise.resolve([row]);
  };
  const retry = () => upload(draft, [asset], plan(draft, [asset]).digest, mock);
  await assert.rejects(retry(), /503/);
  assert.equal(plan(draft, [asset]).groups[0].items[0].action, 'resume');
  await retry();
  assert.deepEqual(paths, [
    'POST appAssetLibraryImages',
    'GET appAssetLibraryImages/reserved',
    'PATCH appAssetLibraryImages/reserved',
    'GET appAssetLibraryImages/reserved',
    'POST appAssetLibraryPlacements',
  ]);
  assert.equal(attempts, 2);
});
