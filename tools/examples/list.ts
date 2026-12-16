// The examples: examples/index.json (order, kind, words) and one .blokdust patch each.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Patch } from '../../web/src/patch/loadPatch.ts';

export const DIR = resolve('examples');
export interface Example {
  slug: string;
  kind: 'tutorial' | 'example';
  summary: string;
  /** The guide page's heading, a question the answer below it settles. */
  question: string;
  answer: string;
  try: string[];
  /** What happens, in order, for the guide page; numbered only on the patch's labels. */
  about?: string[];
  /** The blocks the guide's banner picture frames (all of them without). */
  hero?: string[];
  /** How long the check plays it. */
  seconds?: number;
  /** Notes its keyboard plays during the check: [second, MIDI note, seconds held]. */
  keys?: [number, number, number][];
}
export type ExamplePatch = Patch & { meta?: { title?: string } };

export const examples = (): Example[] =>
  JSON.parse(readFileSync(resolve(DIR, 'index.json'), 'utf8')) as Example[];
export const patchPath = (slug: string) => resolve(DIR, `${slug}.blokdust`);
export const readPatch = (slug: string): ExamplePatch =>
  JSON.parse(readFileSync(patchPath(slug), 'utf8')) as ExamplePatch;
export const writePatch = (slug: string, patch: unknown) => {
  writeFileSync(patchPath(slug), JSON.stringify(patch, null, 2) + '\n');
};

/** The examples named, or all of them; an unknown name throws. */
export function chosen(names: string[]): Example[] {
  const all = examples();
  for (const name of names)
    if (!all.some((example) => example.slug === name)) throw new Error(`no example "${name}"`);
  return names.length ? all.filter((example) => names.includes(example.slug)) : all;
}

const STATE = resolve(DIR, 'published.json');
/** Gallery ids by environment and slug, and the theme each screenshot was taken in. */
export interface Published {
  ids: Record<string, Record<string, string>>;
  themes: Record<string, number>;
}
export function published(): Published {
  try {
    return JSON.parse(readFileSync(STATE, 'utf8')) as Published;
  } catch {
    return { ids: {}, themes: {} };
  }
}
export const savePublished = (state: Published) => {
  writeFileSync(STATE, JSON.stringify(state, null, 2) + '\n');
};
