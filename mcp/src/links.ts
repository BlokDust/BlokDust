import { encodePatchToken } from '../../shared/patchToken.ts';

/** The public site; the Worker passes its own origin instead. */
export const DEFAULT_SITE = 'https://blokdust.funputs.com';

/** SPEC-PATCH-FORMAT-V2 R5b: the whole patch in the link, nothing stored. */
export const shareLink = async (site: string, patch: unknown) =>
  `${site}/?c=${await encodePatchToken(patch)}`;

export const embedLink = async (site: string, patch: unknown) =>
  `${site}/embed/${await encodePatchToken(patch)}`;
