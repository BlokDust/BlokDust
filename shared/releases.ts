// The published desktop installers: where they live, and the newest one the Worker serves to the
// plugins.

export const DOWNLOADS_BASE = 'https://downloads.funputs.com';
export type InstallerOs = 'macos' | 'windows';

const VERSION = /^\d+\.\d+\.\d+$/;

export function installerFile(os: InstallerOs, version: string): string {
  return `BlokDust-${version}-${os === 'macos' ? 'Mac.pkg' : 'Windows.zip'}`;
}

export function releaseFolder(version: string): string {
  return `releases/blokdust/${version}`;
}

/** The installer's download link; null unless `version` is x.y.z. */
export function installerUrl(os: InstallerOs, version: string): string | null {
  return VERSION.test(version)
    ? `${DOWNLOADS_BASE}/${releaseFolder(version)}/${installerFile(os, version)}`
    : null;
}

export interface LatestRelease {
  version: string | null;
  published?: string;
}

const parts = (version: string): number[] | null =>
  VERSION.test(version) ? version.split('.').map(Number) : null;

/** Negative when `a` is older than `b`, positive when newer, 0 when equal or either isn't x.y.z. */
export function compareVersions(a: string, b: string): number {
  const x = parts(a);
  const y = parts(b);
  if (!x || !y) return 0;
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

/** The newer version to offer someone running `current`, or null. */
export function newerVersion(current: string, latest: LatestRelease): string | null {
  return latest.version && compareVersions(current, latest.version) < 0 ? latest.version : null;
}

/** What the Worker answers: only the version and its date, from the release list. */
export function latestRelease(list: { version: string | null; published?: string }): LatestRelease {
  return { version: list.version, published: list.published };
}
