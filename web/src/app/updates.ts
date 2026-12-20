// The desktop plugins' update notice: the newest installers, asked of the plugins' server when the
// editor opens and again on a focus return once a day has passed. The App Store updates iOS.
import {
  installerUrl,
  newerVersion,
  type InstallerOs,
  type LatestRelease,
} from '../../../shared/releases.ts';
import { apiUrl } from '../patch/site.ts';
import { onFocusReturn } from './focus.ts';

export interface Update {
  version: string;
  /** This computer's installer for that version. */
  url: string;
}

const RECHECK_MS = 24 * 60 * 60 * 1000;

let update: Update | null = null;
let checkedAt = -Infinity;
let started = false;
const listeners: (() => void)[] = [];

export const currentUpdate = (): Update | null => update;
export const onUpdateChange = (listener: () => void): void => {
  listeners.push(listener);
};

function installerOs(): InstallerOs | null {
  const agent = navigator.userAgent;
  return agent.includes('Windows') ? 'windows' : /Macintosh|Mac OS X/.test(agent) ? 'macos' : null;
}

async function check(current: string, os: InstallerOs): Promise<void> {
  checkedAt = performance.now();
  try {
    const response = await fetch(apiUrl('releases/latest'), { credentials: 'omit' });
    if (!response.ok) return;
    const version = newerVersion(current, (await response.json()) as LatestRelease);
    const url = version && installerUrl(os, version);
    const next = version && url ? { version, url } : null;
    if (next?.url === update?.url) return;
    update = next;
    for (const listener of listeners) listener();
  } catch {
    // Offline: the next focus return after a day tries again.
  }
}

/** Start checking for `current`, the running build's version (once per page). */
export function watchForUpdates(current: string): void {
  const os = installerOs();
  if (started || !os) return;
  started = true;
  void check(current, os);
  onFocusReturn(() => {
    if (performance.now() - checkedAt >= RECHECK_MS) void check(current, os);
  });
}
