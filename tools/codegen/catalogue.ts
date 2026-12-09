// SPEC-SHARING-MCP R2: what a model needs to place and set blocks.
import { automation, realRange, type ManifestParam } from './params.ts';

export interface CatalogueManifest {
  id: string;
  name: string;
  category: string;
  kind: string;
  description: string;
  mcp?: boolean;
  connection?: { catchment?: number } | null;
  params: ManifestParam[];
}

function catalogueParam(param: ManifestParam) {
  const range = param.bounds ?? realRange(param);
  const props = param.v1?.ui?.props;
  const integer =
    param.unit === 'enum' ||
    (props?.quantised === true && automation(param).transform !== 'Divide' && !param.range);
  return {
    key: param.key,
    label: param.v1?.ui?.label ?? null,
    description: param.description ?? '',
    unit: param.unit ?? null,
    default: param.default ?? null,
    ...(range ? { min: range[0], max: range[1] } : {}),
    ...(range && integer ? { integer: true } : {}),
    ...(param.curve === 'log' || props?.logarithmic === true ? { log: true } : {}),
  };
}

export function genCatalogueTs(manifests: CatalogueManifest[], header: string): string {
  const data = manifests
    .filter((manifest) => manifest.mcp !== false)
    .map((manifest) => ({
      id: manifest.id,
      name: manifest.name,
      category: manifest.category,
      kind: manifest.kind,
      description: manifest.description,
      catchment: manifest.connection?.catchment ?? 0,
      internalKeys: manifest.params.filter((param) => param.internal).map((param) => param.key),
      params: manifest.params.filter((param) => !param.internal).map(catalogueParam),
    }));
  return (
    `// ${header}\n` +
    `/* eslint-disable */\n\n` +
    `export interface CatalogueParam { key: string; label: string | null; description: string; unit: string | null; default: unknown; min?: number; max?: number; integer?: true; log?: true }\n` +
    `export interface CatalogueBlock { id: string; name: string; category: string; kind: string; description: string; catchment: number; /** Params the app sets itself; patches may hold them. */ internalKeys: string[]; params: CatalogueParam[] }\n\n` +
    `export const CATALOGUE: readonly CatalogueBlock[] = ${JSON.stringify(data, null, 2)};\n`
  );
}
