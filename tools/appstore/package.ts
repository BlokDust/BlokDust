import { checkImage, checkVideo } from './media.ts';
import { createHash } from 'node:crypto';
import {
  lstatSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  renameSync,
  mkdtempSync,
  rmSync,
} from 'node:fs';
import { join } from 'node:path';
import { Ajv } from 'ajv';

import schema from './manifest.schema.json' with { type: 'json' };
import listing from './en-US.json' with { type: 'json' };

export { listing };
export const bundleId = schema.properties.bundleId.const;
export const locale = schema.properties.locale.const;
const limits = {
  screenshot: 10,
  iphoneLargeScreenshot: 10,
  iphoneMediumScreenshot: 10,
  preview: 3,
  search: 1,
  header: 1,
};
export type Kind = keyof typeof limits;
interface Entry {
  kind: Kind;
  file: string;
  sha256: string;
}
export type Asset = Entry & { bytes: Buffer };
const validate = new Ajv().compile<{ assets: Entry[] }>(schema);
const root = '.cache/appstore';
export const hash = (bytes: Buffer | string) => createHash('sha256').update(bytes).digest('hex');

function read(folder: string, file: string, max: number) {
  const path = join(folder, file);
  const stat = lstatSync(path);
  if (!stat.isFile() || stat.size > max) throw Error('Invalid file: ' + file);
  return readFileSync(path);
}
export function checkListing() {
  const lengths = {
    name: 30,
    subtitle: 30,
    privacyPolicyUrl: 255,
    promotionalText: 170,
    description: 4000,
    keywords: 100,
    supportUrl: 255,
    marketingUrl: 255,
  };
  for (const [field, value] of Object.entries({ ...listing.info, ...listing.version })) {
    const length = field === 'keywords' ? Buffer.byteLength(value) : Array.from(value).length;
    if (
      !length ||
      length > lengths[field as keyof typeof lengths] ||
      (field.endsWith('Url') && new URL(value).protocol !== 'https:')
    )
      throw Error('Invalid listing field ' + field);
  }
}
export function parseManifest(input: unknown) {
  if (!validate(input)) throw Error('Invalid manifest ' + JSON.stringify(validate.errors));
  const files = new Set(input.assets.map((a) => a.file.toLowerCase()));
  if (
    files.size !== input.assets.length ||
    new Set(input.assets.map((a) => a.kind + a.sha256)).size !== files.size
  )
    throw Error('Duplicate media');
  const counts = { ...limits };
  for (const { kind } of input.assets) if (--counts[kind] < 0) throw Error('Too many ' + kind);
  for (const kind of ['screenshot', 'iphoneLargeScreenshot'] as const)
    if (counts[kind] === limits[kind]) throw Error('Missing ' + kind);
  return input.assets;
}
export function loadPackage(source?: string, checkOnly = false) {
  checkListing();
  const current = source ? undefined : read(root, 'current', 64).toString();
  if (current !== undefined && !/^[a-f0-9]{64}$/.test(current))
    throw Error('Invalid package pointer');
  const folder = source ?? join(root, String(current));
  const manifest = read(folder, 'manifest.json', 65536);
  const digest = hash(manifest);
  if (current && current !== digest) throw Error('Package changed');
  const assets = parseManifest(JSON.parse(manifest.toString())).map((entry) => {
    const { file, kind, sha256 } = entry;
    const bytes = read(folder, file, kind === 'preview' ? 500000000 : 30000000);
    if (hash(bytes) !== sha256) throw Error('Checksum mismatch: ' + file);
    if (
      !(kind === 'preview'
        ? file.endsWith('.mp4') && checkVideo(bytes)
        : file.endsWith('.png') && checkImage(kind, bytes))
    )
      throw Error('Invalid media: ' + file);
    return { ...entry, bytes };
  });
  if (source && !checkOnly) {
    const target = join(root, digest);
    mkdirSync(target, { recursive: true });
    const temp = mkdtempSync(join(root, 'import-'));
    try {
      for (const asset of assets) writeFileSync(join(temp, asset.file), asset.bytes);
      writeFileSync(join(temp, 'manifest.json'), manifest);
      for (const file of [...assets.map((asset) => asset.file), 'manifest.json']) {
        renameSync(join(temp, file), join(target, file));
      }
      writeFileSync(join(temp, 'current'), digest);
      renameSync(join(temp, 'current'), join(root, 'current'));
    } finally {
      rmSync(temp, { recursive: true });
    }
  }
  return { assets, digest };
}
