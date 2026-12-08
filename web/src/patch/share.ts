// Sharing without a server: the patch in the link (shared/patchToken.ts).
// Autosave keeps the working patch in localStorage (DATA-0005).
import { decodePatchToken, encodePatchToken } from '../../../shared/patchToken.ts';
import type { Patch } from './loadPatch.ts';

const AUTOSAVE_KEY = 'blokdust2.autosave';
const SESSION_KEY = 'blokdust2.session';

const isPatch = (value: unknown): value is Patch =>
  typeof value === 'object' &&
  value !== null &&
  (value as { format?: unknown }).format === 'blokdust.patch';

export const encodePatch = (patch: Patch): Promise<string> => encodePatchToken(patch);

export async function decodePatch(token: string): Promise<Patch | null> {
  const parsed = await decodePatchToken(token);
  return isPatch(parsed) ? parsed : null;
}

/** The share URL v1's Share panel shows: this page + `?c=<token>` (+ `&t=Title` added by the
 * panel). */
export async function shareUrlFor(patch: Patch): Promise<string> {
  return `${location.protocol}//${location.host}${location.pathname}?c=${await encodePatch(patch)}`;
}

export function saveLocal(patch: Patch): void {
  try {
    localStorage.setItem(AUTOSAVE_KEY, JSON.stringify(patch));
  } catch {
    /* private mode / quota: autosave is best effort */
  }
}
export function loadLocal(): Patch | null {
  try {
    const item = localStorage.getItem(AUTOSAVE_KEY);
    const parsed: unknown = item ? JSON.parse(item) : null;
    return isPatch(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

/** Which saved composition the autosave belongs to, and whether it has unsaved edits:
 * reopening its `?c=<id>` link then restores the edits instead of the saved version. */
export interface Session {
  id: string | null;
  dirty: boolean;
}
export function loadSession(): Session {
  try {
    const session = JSON.parse(localStorage.getItem(SESSION_KEY) ?? 'null') as {
      id?: unknown;
      dirty?: unknown;
    } | null;
    return session && typeof session === 'object'
      ? { id: typeof session.id === 'string' ? session.id : null, dirty: !!session.dirty }
      : { id: null, dirty: false };
  } catch {
    return { id: null, dirty: false };
  }
}
export function saveSession(session: Session): void {
  try {
    localStorage.setItem(SESSION_KEY, JSON.stringify(session));
  } catch {
    /* best effort */
  }
}
