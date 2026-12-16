import { getCollection, type CollectionEntry } from 'astro:content';
import art from './original-art.json';
import { frontmatter as siteCopy } from './content/site.md';
import exampleIndex from '../../examples/index.json';
import publishedExamples from '../../examples/published.json';
import { encodePatchToken } from '../../shared/patchToken.ts';

export const categories = ['source', 'effect', 'power', 'interaction'] as const;
type Category = (typeof categories)[number];

const manifests = Object.values(
  import.meta.glob<{ id: string; category: Category }>('../../blocks/*/*.block.json', {
    eager: true,
    import: 'default',
  }),
);
const blocks = (await getCollection('blocks')).sort((a, b) =>
  a.data.title.localeCompare(b.data.title, 'en'),
);
const guide = await getCollection('guide');
const coverage = new Map(blocks.map((block) => [block.data.blockId, block.data.category]));

if (
  coverage.size !== blocks.length ||
  coverage.size !== manifests.length ||
  manifests.some((manifest) => coverage.get(manifest.id) !== manifest.category)
) {
  throw new Error('Every block manifest must have exactly one glossary article in its category.');
}

type Article = CollectionEntry<'blocks'> | CollectionEntry<'guide'>;
const blockPath = (id: string) => `/blocks/${id}/`;
const categoryPath = (category: Category) => `/blocks/categories/${category}/`;
const articlePath = (entry: Article) =>
  entry.collection === 'blocks' ? blockPath(entry.id) : `/${entry.data.route}/`;
const articles: Article[] = [...blocks, ...guide];
const articlesByPath = new Map(articles.map((entry) => [articlePath(entry), entry]));
if (articlesByPath.size !== articles.length) throw new Error('Duplicate glossary route.');

const routes = [...articlesByPath.keys()].map((path) => path.slice(1, -1));
export { blocks, guide, routes, siteCopy, blockPath, categoryPath };

const linksByPath = new Map(
  articles.map((entry) => [
    articlePath(entry),
    new Set(
      Array.from(
        (entry.body ?? '').matchAll(/\]\((\/[a-z0-9/-]+\/)(?:[#?][^\s)]*)?\)/g),
        ([, path]) => path,
      ).filter((path) => path !== undefined),
    ),
  ]),
);

export const categoryLinks = (category: Category) =>
  blocks
    .filter((block) => block.data.category === category)
    .map((block) => ({ href: blockPath(block.id), title: block.data.title }));

export function relatedFor(entry: Article, group?: Category) {
  const chosen = entry.data.related;
  if (chosen) return chosen.map((href) => ({ href, title: titleFor(href) }));
  const ownPath = articlePath(entry);
  const members = group ? categoryLinks(group) : [];
  const outgoing = linksByPath.get(ownPath) ?? [];
  const incoming = [...linksByPath].filter(([, links]) => links.has(ownPath)).map(([path]) => path);
  const nearby = entry.collection === 'blocks' ? [categoryPath(entry.data.category)] : [];
  const general = ['/guide/get-started/', '/guide/keyboard-shortcuts/', '/blocks/'];
  const otherPaths = new Set([...outgoing, ...nearby, ...incoming, ...general]);
  otherPaths.delete(ownPath);
  const more = [...otherPaths].flatMap((href) => {
    const other = articlesByPath.get(href);
    return other ? [{ href, title: other.data.title }] : [];
  });
  return [
    ...members,
    ...more.slice(0, 5).filter((link) => !members.some((member) => member.href === link.href)),
  ];
}

export const categoryTitle = (category: Category) => {
  const entry = guide.find((entry) => entry.data.route === `blocks/categories/${category}`);
  if (!entry) throw new Error(`Missing guide article for ${category}`);
  return entry.data.title;
};

interface Artwork {
  src: string;
  width: number;
  height: number;
}
const originalArt: Record<string, { banner: Artwork; tile?: Artwork }> = art;
export function guideArt(legacySource?: string) {
  const name = legacySource?.split('/').pop();
  return name ? originalArt[name] : undefined;
}

interface ExampleEntry {
  slug: string;
  kind: 'tutorial' | 'example';
}
interface ExamplePatch {
  blocks: { type: string }[];
}
const examplePatches = import.meta.glob<string>('../../examples/*.blokdust', {
  query: '?raw',
  import: 'default',
  eager: true,
});
const exampleThemes: Record<string, number> = publishedExamples.themes;
const exampleList: ExampleEntry[] = exampleIndex as ExampleEntry[];
const exampleCopy = new Map((await getCollection('examples')).map((entry) => [entry.id, entry]));
const blocksById = new Map(blocks.map((block) => [block.data.blockId, block]));

export const examples = await Promise.all(
  exampleList.map(async (entry) => {
    const text = examplePatches[`../../examples/${entry.slug}.blokdust`];
    const copy = exampleCopy.get(entry.slug);
    if (!text || !copy) throw new Error(`Missing example patch or copy: ${entry.slug}`);
    const patch = JSON.parse(text) as ExamplePatch;
    const used = [...new Set(patch.blocks.map((block) => block.type))].flatMap((type) => {
      const block = blocksById.get(type);
      return block ? [block] : [];
    });
    const token = await encodePatchToken(patch);
    const theme = exampleThemes[entry.slug] ?? 0;
    return {
      ...entry,
      ...copy.data,
      copy,
      path: `/examples/${entry.slug}/`,
      blockIds: new Set(used.map((block) => block.data.blockId)),
      image: { src: `/guide-media/examples/${entry.slug}.jpg`, width: 1800, height: 450 },
      tile: { src: `/guide-media/examples/${entry.slug}-tile.jpg`, width: 600, height: 600 },
      embedHref: `/embed/${token}?theme=${theme}`,
    };
  }),
);
if (exampleCopy.size !== examples.length) throw new Error('Example copy without a patch.');
const examplesByPath = new Map(examples.map((example) => [example.path, example]));
export function titleFor(href: string) {
  const title = articlesByPath.get(href)?.data.title ?? examplesByPath.get(href)?.title;
  if (!title) throw new Error(`Related link to no page: ${href}`);
  return title;
}
export const exampleGroups = [...new Set(examples.map((example) => example.group))].map(
  (title) => ({ title, examples: examples.filter((example) => example.group === title) }),
);
const articleTitles = new Set(articles.map((entry) => entry.data.title));
const clash = examples.find((example) => articleTitles.has(example.title));
if (clash) throw new Error(`Example title matches a guide article: ${clash.title}`);
export type Example = (typeof examples)[number];
export const exampleRoutes = examples.map((example) => example.path.slice(1, -1));

const MAX_BLOCK_EXAMPLES = 8;
export const examplesForBlock = (blockId: string) =>
  examples
    .filter((example) => example.blockIds.has(blockId))
    .sort((a, b) => a.blockIds.size - b.blockIds.size)
    .slice(0, MAX_BLOCK_EXAMPLES)
    .map((example) => ({ href: example.path, title: example.title }));
