// Prose for models; numbers come from the manifests and the engine.
import { CATALOGUE, type CatalogueBlock } from './generated/catalogue.gen.ts';
import { connectingTypes } from './engine.ts';

export const GUIDE_EXAMPLE = {
  format: 'blokdust.patch',
  version: 2,
  seed: 1,
  blocks: [
    { id: 'power', type: 'power.power', x: 1, y: -8 },
    {
      id: 'emitter',
      type: 'power.emitter',
      x: 1,
      y: -5,
      params: { sync: false, rate: 240, speed: 2, angle: 81, range: 106 },
    },
    { id: 'pulse', type: 'power.pulse', x: 2, y: 1, params: { pulseLength: 2 } },
    { id: 'pad', type: 'source.tone', x: 2, y: 4, params: { waveform: 0 } },
    { id: 'notes', type: 'fx.random-note', x: 5, y: 4, params: { low: 48, high: 67 } },
    {
      id: 'env',
      type: 'fx.envelope',
      x: 2,
      y: 7,
      params: { attack: 1.5, decay: 0.5, sustain: 0.8, release: 4 },
    },
    { id: 'filter', type: 'fx.filter', x: -1, y: 4, params: { type: 1, frequency: 700 } },
    {
      id: 'lfo',
      type: 'fx.lfo',
      x: -5,
      y: 6,
      params: { target: 'filter:frequency', rate: 0.08, depth: 0.5 },
    },
    { id: 'reverb', type: 'fx.reverb', x: -1, y: 1, params: { roomSize: 0.9, mix: 0.6 } },
  ],
  connectionOrder: [
    ['power', 'emitter'],
    ['pulse', 'pad'],
    ['pad', 'notes'],
    ['pad', 'env'],
    ['pad', 'filter'],
    ['lfo', 'filter'],
    ['pad', 'reverb'],
  ] as [string, string][],
  meta: { title: 'Dreamy pad' },
};

const KIND_ORDER = [
  'audio-source',
  'pre-effect',
  'post-effect',
  'modulator',
  'power-source',
  'power-effect',
  'logic',
  'controller',
  'listener',
  'gate',
  'path',
  'void',
];

const namesOf = (blocks: readonly CatalogueBlock[]) => blocks.map((block) => block.name).join(', ');

function kindsTable(): string {
  return [
    '| kind | blocks | catchment (cells) |',
    '|---|---|---|',
    ...KIND_ORDER.map((kind) => {
      const blocks = CATALOGUE.filter((block) => block.kind === kind);
      const reaches = [...new Set(blocks.map((block) => block.catchment))].join(' or ');
      return `| ${kind} | ${namesOf(blocks)} | ${reaches} |`;
    }),
  ].join('\n');
}

function connectsTable(module: WebAssembly.Module): string {
  const table = connectingTypes(module);
  const connects = (a: string, b: string) => table.has([a, b].sort().join(' '));
  const rows = KIND_ORDER.map((kind) => {
    const blocks = CATALOGUE.filter((block) => block.kind === kind);
    const partners = KIND_ORDER.flatMap((other) => {
      const others = CATALOGUE.filter((block) => block.kind === other);
      const pairs = blocks.flatMap((block) => others.map((partner) => [block, partner] as const));
      const linked = pairs.filter(
        ([block, partner]) => block !== partner && connects(block.id, partner.id),
      );
      if (!linked.length) return [];
      if (linked.length === pairs.filter(([block, partner]) => block !== partner).length)
        return [other];
      return [`${other} (only ${namesOf([...new Set(linked.map(([, partner]) => partner))])})`];
    });
    return `| ${kind} | ${partners.join(', ') || 'nothing'} |`;
  });
  return ['| kind | connects to |', '|---|---|', ...rows].join('\n');
}

export function guideMarkdown(module: WebAssembly.Module): string {
  return `# Making BlokDust patches

BlokDust is a music playground: blocks on a grid make sound, shape it and play it. **Blocks connect only by being
close to each other**; there are no cables. A patch is the JSON that holds the blocks.

## The grid

- Positions \`x\`, \`y\` are whole grid cells. \`x\` grows to the right, \`y\` grows **down** (negative \`y\` is up).
- A block is about 4 cells across. Keep blocks **at least 3 cells apart** so they don't overlap.
- Some distances in params (an Emitter's or Laser's \`range\`, an Emitter's \`speed\`) are in v1 units: 15 per cell.

## Connections

Two blocks connect when the distance between their positions is **at most the catchment** of the block that reaches
out (boundary included). Only some kinds connect to each other; **effects never connect to effects**, so a chain is
made by putting each effect within reach of the source, not by lining effects up.

${kindsTable()}

Which kinds connect (from the engine itself):

${connectsTable(module)}

To keep two blocks apart, put them further apart than the catchment. \`validate_patch\` reports what actually
connected and how far apart every pair is.

## Power: what makes a block sound

A sound source is silent until it gets power (Audio In is the exception: it is always on, so nothing gates it):

- **Power** within reach powers it continuously (a drone).
- **Toggle** powers it while on; each particle or beam that hits the Toggle flips it.
- **Pulse** powers it for \`pulseLength\` seconds each time a particle or beam hits the Pulse.
- **Emitter** fires particles at its \`angle\` (degrees: 0 right, -90 up, 90 down, -180 left). A particle that hits a
  source plays a short note. An Emitter itself needs power: a Power, Toggle or Pulse within reach.
- **Laser** casts a beam that plays every source it crosses; \`rotate\` turns it like a sequencer arm.
- A **keyboard** (Computer Keyboard, MIDI Input, Touchpad) within reach lets the listener play the source.
- Counter and Chance turn on and off with hits, for rhythms and randomness.

Use \`layout_patch\`'s \`hits\` to aim an Emitter or Laser at a block.

## Chains and effect order

All sources and effects that are connected together form a chain. Every source in a chain goes through every effect
in the chain, **in series, in the order they connected**. \`connectionOrder\` lists connected pairs oldest first and
sets that order: list a source's effects in the order the sound should pass through them. Pre-effects (Envelope,
Chord, Arpeggiator, Random Note, Scuzz, Vibrato) change how a source plays; post-effects process its sound.

An Envelope only shapes notes that a Pulse, Emitter, Laser or keyboard starts and stops. A source held on by Power, a
Toggle, Counter or Chance plays with the default envelope, so fades need one of those triggers.

## LFO targets

An LFO moves one param of a block within its reach, back and forth. Set its \`target\` to \`"<block id>:<param key>"\`,
for example \`"filter:frequency"\`, and put it within reach of that block. Slow \`rate\` values make slow sweeps.

## Samples

Sample, Granular and Convolver play recorded sounds. Leave \`track\` out to use the block's built-in sound. Patches
never contain audio.

## Tempo

\`tempo\` (BPM) sets the speed of synced blocks (Emitters, LFOs, delays and others with \`sync: true\`).

## Patch format

\`\`\`json
{ "format": "blokdust.patch", "version": 2, "seed": 1,
  "blocks": [ { "id": "<your id>", "type": "<block id>", "x": 0, "y": 0, "params": { } } ],
  "connectionOrder": [ ["<id>", "<id>"] ],
  "labels": [ { "id": "l1", "text": "<words>", "x": 0, "y": 4 } ], "meta": { "title": "<name>" } }
\`\`\`

- \`type\` is a block id from \`find_blocks\` or \`blokdust://blocks\`; \`id\` is any name unique in the patch.
- \`params\` are optional: leave a param out for its default. Values are in the units each param's description says.
- \`labels\` are words on the stage, to say what a patch does or what to try. Each is drawn in capitals from a
  small dot at \`x\`, \`y\` (grid cells; halves allowed), running right about 0.4 cells per character; \`\\n\`
  starts a new line below. The engine ignores them. Give each idea one label, clear of blocks, with its dot nearer the
  block it is about than any other: people read a label as being about the block by its dot (\`layout_patch\`
  places them for you). Write as you would explain it to a friend ("the Gate lets the
  hats through while it has power"), not as rules; number labels ("1. ", "2. ") when they should be read in order.

## Workflow

1. \`find_blocks\` (filter by text, kind or param) to choose blocks and read their params.
2. \`layout_patch\` with the blocks, the pairs that should connect and any \`hits\`; or place blocks yourself.
3. \`validate_patch\` until there are no errors; fix warnings (silent sources, overlaps) unless they are intended.
4. \`show_patch\` to play it in the chat and give the user its link.

## Example

A slow, dreamy pad. Power runs an Emitter that fires a slow particle at a Pulse every 4 s; each hit powers a sine Tone
for 2 s, and Random Note picks a new note each time. The Envelope swells every note in and lets it ring out across the
next one; a low-pass Filter, swept by a slow LFO, and a big Reverb shape the sound.

\`\`\`json
${JSON.stringify(GUIDE_EXAMPLE, null, 1)}
\`\`\`
`;
}

export function catalogueMarkdown(): string {
  return [
    '# BlokDust blocks',
    '',
    'Read `blokdust://blocks/<id>` or call `find_blocks` for params.',
    '',
    '| id | name | kind | catchment | description |',
    '|---|---|---|---|---|',
    ...CATALOGUE.map(
      (block) =>
        `| ${block.id} | ${block.name} | ${block.kind} | ${block.catchment} | ${block.description} |`,
    ),
  ].join('\n');
}

const cell = (value: unknown) => (value === undefined ? '' : JSON.stringify(value));

export function blockMarkdown(block: CatalogueBlock): string {
  return [
    `# ${block.name} (\`${block.id}\`)`,
    '',
    block.description,
    '',
    `Kind: ${block.kind}. Catchment: ${block.catchment} cells${block.catchment ? '' : ' (it does not reach out)'}.`,
    '',
    '| param | default | min | max | unit | description |',
    '|---|---|---|---|---|---|',
    ...block.params.map(
      (param) =>
        `| ${param.key} | ${cell(param.default)} | ${cell(param.min)} | ${cell(param.max)} | ${param.unit ?? ''} | ${param.description} |`,
    ),
  ].join('\n');
}
