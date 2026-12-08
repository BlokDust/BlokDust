import { CATALOGUE, type CatalogueBlock } from './generated/catalogue.gen.ts';

export type { CatalogueBlock, CatalogueParam } from './generated/catalogue.gen.ts';

export interface BlockFilter {
  text?: string;
  kind?: string;
  category?: string;
  param?: string;
  ids?: string[];
  detail?: 'summary' | 'full';
}

export interface BlockSummary {
  id: string;
  name: string;
  category: string;
  kind: string;
  description: string;
  catchment: number;
  paramKeys: string[];
}

export interface FoundBlocks {
  blocks: (BlockSummary | CatalogueBlock)[];
  unknownIds: string[];
}

export const blockById = (id: string): CatalogueBlock | undefined =>
  CATALOGUE.find((block) => block.id === id);

const contains = (haystack: (string | null)[], needle: string) =>
  haystack.some((value) => value?.toLowerCase().includes(needle.toLowerCase()));

const summary = (block: CatalogueBlock): BlockSummary => ({
  id: block.id,
  name: block.name,
  category: block.category,
  kind: block.kind,
  description: block.description,
  catchment: block.catchment,
  paramKeys: block.params.map((param) => param.key),
});

/** SPEC-SHARING-MCP R4: every filter given must match; `ids` keeps the caller's order. */
export function findBlocks(filter: BlockFilter): FoundBlocks {
  const pool = filter.ids
    ? filter.ids.map(blockById).filter((block) => block !== undefined)
    : [...CATALOGUE];
  const matches = pool.filter(
    (block) =>
      (!filter.kind || block.kind === filter.kind) &&
      (!filter.category || block.category === filter.category) &&
      (!filter.text ||
        contains([block.id, block.name, block.description, block.kind], filter.text)) &&
      (!filter.param ||
        block.params.some((param) =>
          contains([param.key, param.label, param.description], filter.param ?? ''),
        )),
  );
  return {
    blocks: filter.detail === 'full' ? matches : matches.map(summary),
    unknownIds: (filter.ids ?? []).filter((id) => !blockById(id)),
  };
}
