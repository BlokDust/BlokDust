// Param ranges from manifests: v1's slider mapping, inverted into the units patches store.

export interface ManifestParam {
  key: string;
  default?: unknown;
  unit?: string | null;
  range?: [number, number];
  bounds?: [number, number];
  curve?: 'linear' | 'log' | 'exp';
  description?: string;
  internal?: boolean;
  v1?: {
    ui?: { type?: string; label?: string; props?: Record<string, unknown> } | null;
    uiValueExpr?: string | null;
  };
}

export interface Automation {
  transform: 'None' | 'Identity' | 'SubtractFrom' | 'Minus' | 'Divide';
  min: number;
  max: number;
  k: number;
}

/** Explicit `range` (real units) wins; otherwise v1's slider expression, inverted. */
export function automation(param: ManifestParam): Automation {
  const none: Automation = { transform: 'None', min: 0, max: 0, k: 0 };
  if (param.range) return { transform: 'Identity', min: param.range[0], max: param.range[1], k: 0 };
  const props = param.v1?.ui?.props;
  if (
    param.v1?.ui?.type !== 'slider' ||
    typeof props?.min !== 'number' ||
    typeof props.max !== 'number'
  )
    return none;
  const expression = (param.v1.uiValueExpr ?? '').replace(/\s+/g, '');
  const key = param.key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const number = '(-?\\d+(?:\\.\\d+)?)';
  const base = { min: props.min, max: props.max };
  if (expression === `this.Params.${param.key}`) return { transform: 'Identity', ...base, k: 0 };
  const subtract =
    new RegExp(`^${number}-this\\.Params\\.${key}$`).exec(expression) ??
    new RegExp(`^Math\\.round\\(${number}-this\\.Params\\.${key}\\)$`).exec(expression);
  if (subtract) return { transform: 'SubtractFrom', ...base, k: Number(subtract[1]) };
  const minus = new RegExp(`^this\\.Params\\.${key}\\+${number}$`).exec(expression);
  if (minus) return { transform: 'Minus', ...base, k: Number(minus[1]) };
  const divide = new RegExp(`^this\\.Params\\.${key}\\*${number}$`).exec(expression);
  if (divide) return { transform: 'Divide', ...base, k: Number(divide[1]) };
  return none;
}

/** The slider's range in the units patches store. */
export function realRange(param: ManifestParam): [number, number] | null {
  const ui = automation(param);
  const ends: Record<Automation['transform'], ((value: number) => number) | null> = {
    None: null,
    Identity: (value) => value,
    SubtractFrom: (value) => ui.k - value,
    Minus: (value) => value - ui.k,
    Divide: (value) => value / ui.k,
  };
  const end = ends[ui.transform];
  if (!end) return null;
  const [low, high] = [end(ui.min), end(ui.max)];
  return [Math.min(low, high), Math.max(low, high)];
}
