import { setTimeout as wait } from 'node:timers/promises';
import type { api as request } from './api.ts';
import { only, type Resource, type Operation } from './api.ts';
import { group, reference, type Draft } from './draft.ts';
import { type Asset } from './package.ts';

function link({ type, id }: Resource) {
  return { data: { type, id } };
}
export async function transfer(bytes: Buffer, operations: Operation[]) {
  let offset = 0;
  for (const op of operations.toSorted((a, b) => a.offset - b.offset)) {
    if (
      op.method !== 'PUT' ||
      new URL(op.url).protocol !== 'https:' ||
      op.offset !== offset ||
      !Number.isSafeInteger(op.length) ||
      op.length <= 0 ||
      offset + op.length > bytes.length
    )
      throw Error('Invalid upload operation');
    const response = await fetch(op.url, {
      method: 'PUT',
      redirect: 'error',
      signal: AbortSignal.timeout(120000),
      headers: Object.fromEntries(op.requestHeaders.map((header) => [header.name, header.value])),
      body: new Uint8Array(bytes.subarray(offset, offset + op.length)),
    });
    if (!response.ok) throw Error('Media transfer failed: ' + response.status);
    offset += op.length;
  }
  if (offset !== bytes.length) throw Error('Incomplete upload operations');
}
export async function reserve(draft: Draft, asset: Asset, api: typeof request, pending?: Resource) {
  const type = asset.kind === 'preview' ? 'appAssetLibraryVideos' : 'appAssetLibraryImages';
  const category =
    group(asset.kind) === 'DEFAULT_PROFILE' ? 'CREATIVE_ASSETS' : 'APP_SCREENSHOTS_AND_PREVIEWS';
  const attributes = {
    category,
    fileName: asset.file,
    fileSize: asset.bytes.length,
    referenceName: reference(asset),
  };
  const resource = pending
    ? only(await api(type + '/' + pending.id))
    : only(
        await api(type, 'POST', {
          type,
          attributes,
          relationships: { assetLibrary: link(draft.library) },
        }),
      );
  if (
    pending &&
    (resource.id !== pending.id ||
      resource.type !== type ||
      resource.attributes.state !== 'AWAITING_UPLOAD' ||
      resource.attributes.referenceName !== attributes.referenceName ||
      resource.attributes.fileSize !== attributes.fileSize)
  )
    throw Error('Reservation changed. Review a fresh diff.');
  await transfer(asset.bytes, resource.attributes.uploadOperations ?? []);
  const path = type + '/' + resource.id;
  await api(path, 'PATCH', { type, id: resource.id, attributes: { uploaded: true } });
  for (let i = 0; i < 60; i++) {
    const row = only(await api(path));
    const state = row.attributes.state;
    if (['COMPLETE', 'PREPARE_FOR_SUBMISSION', 'APPROVED', 'ACCEPTED'].includes(state ?? ''))
      return row;
    if (state === 'FAILED') break;
    await wait(3000);
  }
  throw Error('Check processing status for ' + asset.file + ' before retrying');
}
