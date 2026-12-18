import { setTimeout as wait } from 'node:timers/promises';
import { api as request, only, type Resource, type Operation } from './api.ts';
import { group, placements, reference, plan, type Draft } from './draft.ts';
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
async function reserve(draft: Draft, asset: Asset, api: typeof request) {
  const type = asset.kind === 'preview' ? 'appAssetLibraryVideos' : 'appAssetLibraryImages';
  const category =
    group(asset.kind) === 'DEFAULT_PROFILE' ? 'CREATIVE_ASSETS' : 'APP_SCREENSHOTS_AND_PREVIEWS';
  const attributes = {
    category,
    fileName: asset.file,
    fileSize: asset.bytes.length,
    referenceName: reference(asset),
  };
  const resource = only(
    await api(type, 'POST', {
      type,
      attributes,
      relationships: { assetLibrary: link(draft.library) },
    }),
  );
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
export async function upload(
  draft: Draft,
  assets: Asset[],
  confirm: string,
  api: typeof request = request,
) {
  const review = plan(draft, assets);
  if (review.digest !== confirm || review.blockers.length)
    throw Error('Review the current diff and resolve blockers before upload');
  const appStoreVersionLocalization = link(draft.version);
  for (const { kind, existing, items } of review.groups) {
    const ordered: { type: string; id: string }[] = [];
    for (const item of items) {
      const type = 'appAssetLibraryPlacements';
      if (item.placement) {
        ordered.push({ type, id: item.placement });
        continue;
      }
      const asset = assets.find((a) => a.file === item.file);
      if (!asset) throw Error('Missing media');
      const media =
        draft.media.find((candidate) => candidate.id === item.media) ??
        (await reserve(draft, asset, api));
      const relationships = {
        appStoreVersionLocalization,
        [kind === 'preview' ? 'video' : 'image']: link(media),
      };
      const attributes = { placementType: placements[kind], placementGroup: group(kind) };
      const row = only(await api(type, 'POST', { type, attributes, relationships }));
      ordered.push({ type, id: row.id });
    }
    if (ordered.length > 1 && ordered.some((row, i) => row.id !== existing[i]?.id)) {
      const type = 'appAssetLibraryPlacementOrderingRequests';
      await api(type, 'POST', {
        type,
        attributes: { placementGroup: group(kind) },
        relationships: { appStoreVersionLocalization, orderedPlacements: { data: ordered } },
      });
    }
  }
  for (const [target, fields] of [
    [draft.info, review.info],
    [draft.version, review.copy],
  ] as const) {
    if (!fields.length) continue;
    const attributes = Object.fromEntries(fields.map((field) => [field.field, field.to]));
    await api(target.type + '/' + target.id, 'PATCH', { ...link(target).data, attributes });
  }
}
