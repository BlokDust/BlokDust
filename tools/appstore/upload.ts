import { reserve } from './reservation.ts';
import { api as request, only, type Resource } from './api.ts';
import { group, placements, plan, type Draft } from './draft.ts';
import { type Asset } from './package.ts';

function link({ type, id }: Resource) {
  return { data: { type, id } };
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
      const asset = assets.find((a) => a.file === item.file);
      if (!asset) throw Error('Missing media');
      const existingMedia = draft.media.find((candidate) => candidate.id === item.media);
      const media =
        existingMedia && item.action !== 'resume'
          ? existingMedia
          : await reserve(draft, asset, api, existingMedia);
      if (item.placement) {
        ordered.push({ type, id: item.placement });
        continue;
      }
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
    const path = target.type + '/' + target.id;
    const live = only(await api(path));
    if (fields.some((field) => (live.attributes[field.field] ?? null) !== field.from))
      throw Error('Listing changed. Review a fresh diff before updating ' + target.type);
    const attributes = Object.fromEntries(fields.map((field) => [field.field, field.to]));
    await api(path, 'PATCH', { ...link(target).data, attributes });
  }
}
