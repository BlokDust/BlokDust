import { api, only, type Resource } from './api.ts';
import { bundleId, locale, hash, listing, type Asset, type Kind } from './package.ts';
export const placements = {
  screenshot: 'APP_SCREENSHOT',
  iphoneLargeScreenshot: 'APP_SCREENSHOT',
  iphoneMediumScreenshot: 'APP_SCREENSHOT',
  preview: 'APP_PREVIEW',
  header: 'PRODUCT_PAGE_HEADER_ASSET',
  search: 'APP_STORE_SEARCH_RESULTS_ASSET',
};
const profiles = {
  screenshot: 'IPAD_13_PROFILE',
  preview: 'IPAD_13_PROFILE',
  iphoneLargeScreenshot: 'IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE',
  iphoneMediumScreenshot: 'IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE',
  header: 'DEFAULT_PROFILE',
  search: 'DEFAULT_PROFILE',
};
export function group(kind: Kind) {
  return profiles[kind];
}
export function reference(asset: Asset) {
  return asset.kind + '-' + asset.sha256;
}
async function localization(parent: Resource, type: string) {
  return only(
    (await api(parent.type + '/' + parent.id + '/' + type)).filter(
      (x) => x.attributes.locale === locale,
    ),
  );
}
export async function readDraft() {
  const app = only(await api('apps?filter[bundleId]=' + bundleId));
  const base = 'apps/' + app.id + '/';
  const [versions, infos, libraries] = await Promise.all([
    api(
      base + 'appStoreVersions?filter[platform]=IOS&filter[appStoreState]=PREPARE_FOR_SUBMISSION',
    ),
    api(base + 'appInfos'),
    api(base + 'assetLibrary'),
  ]);
  const draft = only(versions);
  const info = only(infos.filter((x) => x.attributes.state === 'PREPARE_FOR_SUBMISSION'));
  const library = only(libraries);
  const [infoText, version, images, videos] = await Promise.all([
    localization(info, 'appInfoLocalizations'),
    localization(draft, 'appStoreVersionLocalizations'),
    api('appAssetLibraries/' + library.id + '/images?limit=200'),
    api('appAssetLibraries/' + library.id + '/videos?limit=200'),
  ]);
  const groups = await Promise.all(
    (Object.keys(placements) as Kind[]).map(async (kind) => {
      const rows = await api(
        'appStoreVersionLocalizations/' +
          version.id +
          '/placements?filter[placementType]=' +
          placements[kind] +
          '&filter[placementGroup]=' +
          group(kind) +
          '&sort=placementGroupPosition&include=image,video',
      );
      return { kind, rows };
    }),
  );
  return {
    versionString: draft.attributes.versionString,
    info: infoText,
    version,
    library,
    media: [...images, ...videos],
    groups,
  };
}
export type Draft = Awaited<ReturnType<typeof readDraft>>;
export function changes(target: Resource, desired: Record<string, string>) {
  return Object.entries(desired).flatMap(([field, to]) => {
    const from = target.attributes[field] ?? null;
    return from === to ? [] : [{ field, from, to }];
  });
}
export function mediaId(row: Resource) {
  return row.relationships?.image?.data?.id ?? row.relationships?.video?.data?.id;
}
export function plan(draft: Draft, assets: Asset[]) {
  const blockers: string[] = [];
  const groups = draft.groups.map(({ kind, rows }) => {
    const wanted = assets.filter((a) => a.kind === kind);
    const items = wanted.map((asset) => {
      const matches = draft.media.filter(
        (candidate) =>
          candidate.attributes.referenceName === reference(asset) &&
          candidate.attributes.state !== 'ARCHIVED',
      );
      const media = matches.at(0);
      const state = media?.attributes.state;
      if (
        matches.length > 1 ||
        (media &&
          (![
            'AWAITING_UPLOAD',
            'COMPLETE',
            'PREPARE_FOR_SUBMISSION',
            'APPROVED',
            'ACCEPTED',
          ].includes(state ?? '') ||
            Number(media.attributes.fileSize) !== asset.bytes.length))
      )
        blockers.push(asset.file + ' library state ' + state);
      const placement = media && rows.find((row) => mediaId(row) === media.id);
      if (placement?.attributes.state === 'FAILED') blockers.push(asset.file + ' placement failed');
      return {
        file: asset.file,
        sha256: asset.sha256,
        media: media?.id,
        placement: placement?.id,
        action:
          state === 'AWAITING_UPLOAD' ? 'resume' : placement ? 'keep' : media ? 'place' : 'upload',
      };
    });
    const existing = rows.map((row) => ({ id: row.id, state: row.attributes.state }));
    if (rows.some((row) => !items.some((item) => item.placement === row.id)))
      blockers.push('Unmanaged ' + kind + ' placement');
    return { kind, existing, items };
  });
  const result = {
    bundleId,
    locale,
    version: draft.versionString,
    info: changes(draft.info, listing.info),
    copy: changes(draft.version, listing.version),
    groups,
    blockers,
  };
  const digest = hash(
    JSON.stringify([draft.library.id, draft.info.id, draft.version.id, listing, result]),
  );
  return { ...result, digest };
}
