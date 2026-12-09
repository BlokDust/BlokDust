// SPEC-SHARING-MCP R2: params missing a description; --apply edits manifests as text.
import { readFileSync, writeFileSync } from 'node:fs';

import { realRange, type ManifestParam } from './params.ts';

interface Manifest {
  id: string;
  _file: string;
  v1?: { source?: string };
  params: ManifestParam[];
}
type Entry = string | Record<string, unknown>;

function missing(manifests: Manifest[], all: boolean) {
  return manifests.flatMap((manifest) =>
    manifest.params
      .filter((param) => all || (!param.internal && !param.description?.trim()))
      .map((param) => {
        const { wavearray: _wave, ...props } = param.v1?.ui?.props ?? {};
        return {
          block: manifest.id,
          key: param.key,
          label: param.v1?.ui?.label ?? null,
          default: param.default ?? null,
          unit: param.unit ?? null,
          range: realRange(param),
          ui: param.v1?.ui?.type ?? null,
          uiProps: Object.keys(props).length ? props : null,
          uiValueExpr: param.v1?.uiValueExpr ?? null,
          v1Source: manifest.v1?.source ?? null,
          description: param.description ?? null,
        };
      }),
  );
}

/** Insert or replace one field of one param, as text, after the param's `"key"` line. */
function setField(text: string, key: string, field: string, value: unknown): string {
  const keyLine = new RegExp(
    `^([ \\t]*)"key": ${JSON.stringify(key).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')},?[ \\t]*$`,
    'm',
  );
  const match = keyLine.exec(text);
  if (!match) throw new Error(`param ${key}: no "key" line of its own`);
  const after = match.index + match[0].length;
  const objectEnd = text.indexOf(`\n${match[1].slice(2)}}`, after);
  const existing = new RegExp(`\\n${match[1]}"${field}": [^\\n]*?(,?)\\n`).exec(
    text.slice(after, objectEnd + 1),
  );
  const line = `${match[1]}"${field}": ${JSON.stringify(value)}`;
  if (existing) {
    const start = after + existing.index;
    return `${text.slice(0, start)}\n${line}${existing[1]}\n${text.slice(start + existing[0].length)}`;
  }
  const keyText = match[0].endsWith(',') ? match[0] : `${match[0]},`;
  return `${text.slice(0, match.index)}${keyText}\n${line}${match[0].endsWith(',') ? ',' : ''}${text.slice(after)}`;
}

function apply(manifests: Manifest[], file: string): number {
  const entries = JSON.parse(readFileSync(file, 'utf8')) as Record<string, Record<string, Entry>>;
  let changed = 0;
  let failed = 0;
  for (const [blockId, params] of Object.entries(entries)) {
    const manifest = manifests.find((candidate) => candidate.id === blockId);
    if (!manifest) {
      console.error(`unknown block ${blockId}`);
      failed++;
      continue;
    }
    let text = readFileSync(manifest._file, 'utf8');
    for (const [key, entry] of Object.entries(params)) {
      const fields = typeof entry === 'string' ? { description: entry } : entry;
      try {
        let next = text;
        for (const [field, value] of Object.entries(fields))
          next = setField(next, key, field, value);
        const param = (JSON.parse(next) as Manifest).params.find(
          (candidate) => candidate.key === key,
        );
        for (const [field, value] of Object.entries(fields))
          if (JSON.stringify(param?.[field as keyof ManifestParam]) !== JSON.stringify(value))
            throw new Error(`${field} did not land`);
        text = next;
        changed++;
      } catch (error) {
        console.error(`${blockId}.${key}: ${(error as Error).message}`);
        failed++;
      }
    }
    writeFileSync(manifest._file, text);
  }
  console.log(JSON.stringify({ changed, failed }));
  return failed ? 1 : 0;
}

export function describe(manifests: Manifest[], args: string[]): number {
  const applyAt = args.indexOf('--apply');
  if (applyAt >= 0) return apply(manifests, args[applyAt + 1]);
  const only = args.includes('--block') ? args[args.indexOf('--block') + 1] : null;
  const rows = missing(
    manifests.filter((manifest) => !only || manifest.id === only),
    args.includes('--all'),
  );
  console.log(JSON.stringify({ missing: rows.length, params: rows }, null, 2));
  return 0;
}
