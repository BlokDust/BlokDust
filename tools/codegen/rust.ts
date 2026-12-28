// The block catalogue as Rust, for the engine crate.
import { automation, type ManifestParam } from './params.ts';

export interface BlockManifest {
  id: string;
  kind: string;
  connection?: { catchment?: number };
  geometry: { outline: [number, number][] };
  params: ManifestParam[];
  draft: boolean;
}

const PRELUDE = `
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridPoint {
    pub x: f32,
    pub y: f32,
}

/// How a normalised host value (0–1) maps onto a param: ui = min + v·(max − min) on the slider, then
/// param = transform(ui). \`None\`: not automatable.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiTransform {
    None,
    Identity,
    /// k − ui
    SubtractFrom,
    /// ui − k
    Minus,
    /// ui ÷ k
    Divide,
}

/// \`numeric\` is false for defaults that are strings or objects, stored as 0. \`log\`: an LFO moves the
/// param in octaves.
#[derive(Clone, Copy, Debug)]
pub struct ParamInfo {
    pub key: &'static str,
    pub default: f64,
    pub numeric: bool,
    pub transform: UiTransform,
    pub ui_min: f64,
    pub ui_max: f64,
    pub k: f64,
    pub log: bool,
}

/// \`catchment\` and \`outline\` (relative to the block) are in grid units.
#[derive(Clone, Copy, Debug)]
pub struct BlockInfo {
    pub block_type: BlockType,
    pub id: &'static str,
    pub kind: BlockKind,
    pub catchment: f32,
    pub outline: &'static [GridPoint],
    pub params: &'static [ParamInfo],
    pub draft: bool,
}

impl BlockType {
    pub fn from_index(index: i64) -> Option<Self> {
        Self::ALL.get(usize::try_from(index).ok()?).copied()
    }

    #[inline(always)]
    pub fn info(self) -> &'static BlockInfo {
        &BLOCKS[self as usize]
    }

    pub fn find(id: &str) -> Option<Self> {
        BLOCKS.iter().find(|block| block.id == id).map(|block| block.block_type)
    }
}
`;

const decimal = (value: number) => {
  if (!Number.isFinite(value)) throw new Error(`non-finite number ${value}`);
  const text = String(value);
  return /[.e]/.test(text) ? text : `${text}.0`;
};
const constant = (key: string) =>
  key
    .replace(/([a-z])([A-Z])/g, '$1_$2')
    .replace(/\W/g, '_')
    .toUpperCase();
const moduleName = (id: string) => id.replace(/[.-]/g, '_');

function rustParam(param: ManifestParam): string {
  const numeric = typeof param.default === 'number' || typeof param.default === 'boolean';
  const ui = automation(param);
  return (
    `ParamInfo { key: "${param.key}", default: ${decimal(numeric ? Number(param.default) : 0)}, numeric: ${numeric}, ` +
    `transform: UiTransform::${ui.transform}, ui_min: ${decimal(ui.min)}, ui_max: ${decimal(ui.max)}, ` +
    `k: ${decimal(ui.k)}, log: ${param.curve === 'log'} }`
  );
}

function rustBlock(block: BlockManifest, variant: string, kind: string): string[] {
  const outline = block.geometry.outline.map(
    ([x, y]) => `GridPoint { x: ${decimal(x)}, y: ${decimal(y)} }`,
  );
  return [
    '    BlockInfo {',
    `        block_type: BlockType::${variant},`,
    `        id: "${block.id}",`,
    `        kind: BlockKind::${kind},`,
    `        catchment: ${decimal(block.connection?.catchment ?? 0)},`,
    `        outline: &[${outline.join(', ')}],`,
    '        params: &[',
    ...block.params.map((param) => `            ${rustParam(param)},`),
    '        ],',
    `        draft: ${block.draft},`,
    '    },',
  ];
}

export function genRust(
  manifests: BlockManifest[],
  header: string,
  kinds: Record<string, string>,
  variantOf: (id: string) => string,
): string {
  const variants = manifests.map((block) => variantOf(block.id));
  return [
    `// ${header}`,
    '',
    `pub const BLOCK_TYPE_COUNT: usize = ${manifests.length};`,
    `pub const MAX_PARAMS: usize = ${Math.max(...manifests.map((block) => block.params.length))};`,
    '',
    '#[repr(u16)]',
    '#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]',
    'pub enum BlockType {',
    ...variants.map((variant) => `    ${variant},`),
    '}',
    '',
    'impl BlockType {',
    '    pub const ALL: [Self; BLOCK_TYPE_COUNT] = [',
    ...variants.map((variant) => `        Self::${variant},`),
    '    ];',
    '}',
    '',
    '#[repr(u8)]',
    '#[derive(Clone, Copy, Debug, PartialEq, Eq)]',
    'pub enum BlockKind {',
    ...Object.values(kinds).map((kind) => `    ${kind},`),
    '}',
    PRELUDE,
    '/// Param indices by block.',
    'pub mod param {',
    ...manifests.flatMap((block) => [
      `    pub mod ${moduleName(block.id)} {`,
      ...block.params.map(
        (param, index) => `        pub const ${constant(param.key)}: usize = ${index};`,
      ),
      '    }',
    ]),
    '}',
    '',
    'pub static BLOCKS: [BlockInfo; BLOCK_TYPE_COUNT] = [',
    ...manifests.flatMap((block, index) => rustBlock(block, variants[index], kinds[block.kind])),
    '];',
    '',
  ].join('\n');
}
