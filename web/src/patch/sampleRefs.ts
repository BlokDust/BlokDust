// Sample references a patch carries, checked where they enter (DATA-0005).

export interface FreesoundSound {
  id: number;
  name: string;
  username: string;
  license: 'CC0' | 'CC-BY' | 'CC-BY-NC';
  licenseUrl: string;
  duration: number;
  preview: string;
  url: string;
}
export interface FreesoundRef extends FreesoundSound {
  provider: 'freesound';
}
export interface FileRef {
  provider: 'file';
  name: string;
  bytes: number;
  durationSec: number;
  hash: string;
}
export type SampleRef = FreesoundRef | FileRef;

/** A patch's sample reference, or null when it lacks what the app reads from one. */
export function readRef(value: unknown): SampleRef | null {
  if (typeof value !== 'object' || value === null) return null;
  const ref = value as Record<string, unknown>;
  const text = (key: string) => typeof ref[key] === 'string';
  if (ref.provider === 'freesound')
    return Number.isSafeInteger(ref.id) &&
      (ref.id as number) > 0 &&
      text('name') &&
      text('username')
      ? (value as FreesoundRef)
      : null;
  return ref.provider === 'file' && text('name') ? (value as FileRef) : null;
}

const FREESOUND_CDN = 'https://cdn.freesound.org';

/** Audio is only ever fetched from Freesound's CDN, whatever a patch says its preview is. */
export const onFreesoundCdn = (url: unknown): url is string =>
  typeof url === 'string' && url.startsWith(`${FREESOUND_CDN}/`);
