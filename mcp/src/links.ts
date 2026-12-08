import type { Patch } from '../../web/src/patch/loadPatch.ts';
import { encodePatch } from '../../web/src/patch/share.ts';

/** The public site; the Worker passes its own origin instead. */
export const DEFAULT_SITE = 'https://blokdust.funputs.com';

/** SPEC-PATCH-FORMAT-V2 R5b: the whole patch in the link, nothing stored. */
export const shareLink = async (site: string, patch: Patch) =>
  `${site}/?c=${await encodePatch(patch)}`;

export const embedLink = async (site: string, patch: Patch) =>
  `${site}/embed/${await encodePatch(patch)}`;
