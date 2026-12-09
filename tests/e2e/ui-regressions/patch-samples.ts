// ui-regressions: a patch's samples as it opens: its regions kept, its references and recipes
// only used within what the app makes itself.
import { browser, open, state, type RegressionTest } from './harness.ts';
import { encodePatch } from '../../../web/src/patch/share.ts';

export const patchSamplesTests: Record<string, RegressionTest> = {
  /** A patch's start and loop points survive its sound loading or being made, when it leaves the
   * end out (an MCP patch) or has no recipe for the wave. */
  async 'patch-region-kept-on-load'(errors) {
    const token = await encodePatch({
      format: 'blokdust.patch',
      version: 2,
      blocks: [
        {
          id: 'gen',
          type: 'source.sample-gen',
          x: 0,
          y: 0,
          params: { sound: 7, startPosition: 0.2, endPosition: 0.6, loopStart: 0.3, reverse: true },
        },
        {
          id: 'smp',
          type: 'source.sample',
          x: 6,
          y: 0,
          params: { startPosition: 0.2, loopStart: 0.1 },
        },
      ],
    });
    const page = await open(browser, [], errors);
    await page.goto(`${page.url().split('?')[0]}?c=${token}`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.waitForFunction(
      () =>
        window.__bd_probe.state.patch.blocks.every(
          (block) => typeof block.params?.endPosition === 'number' && block.params.endPosition > 0,
        ),
      null,
      { timeout: 15000 },
    );
    await page.waitForTimeout(500);
    const params = Object.fromEntries(
      (await state(page)).patch.blocks.map((block) => [block.id, block.params ?? {}]),
    );
    await page.close();
    const { gen, smp } = params;
    return [
      gen.startPosition === 0.2 &&
        gen.endPosition === 0.6 &&
        gen.loopStart === 0.3 &&
        gen.reverse === true &&
        smp.startPosition === 0.2 &&
        smp.loopStart === 0.1,
      params,
    ];
  },
  /** A patch's sample reference only ever fetches audio from Freesound's CDN, whatever preview URL
   * it carries. */
  async 'sample-preview-only-from-freesound'(errors) {
    const elsewhere: string[] = [];
    const token = await encodePatch({
      format: 'blokdust.patch',
      version: 2,
      blocks: [
        { id: 'smp', type: 'source.sample', x: 0, y: 0, params: { track: 'freesound:1' } },
        { id: 'odd', type: 'source.sample', x: 6, y: 0, params: { track: 'freesound:2' } },
      ],
      refs: {
        'freesound:1': {
          provider: 'freesound',
          id: 1,
          preview: 'https://elsewhere.example/sound.mp3',
        },
        'freesound:2': {
          provider: 'freesound',
          id: '../../patches',
          preview: 'https://elsewhere.example/other.mp3',
        },
      },
    });
    const page = await open(browser, [], errors);
    await page.route('https://elsewhere.example/**', async (route) => {
      elsewhere.push(route.request().url());
      await route.abort();
    });
    const api: string[] = [];
    page.on('request', (request) => {
      if (request.url().includes('/api/')) api.push(request.url());
    });
    await page.goto(`${page.url().split('?')[0]}?c=${token}`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.waitForTimeout(2500);
    await page.close();
    const odd = api.filter(
      (request) =>
        request.includes('/api/patches') ||
        (request.includes('/api/freesound/') && !/\/api\/freesound\/sounds\/\d+$/.test(request)),
    );
    return [elsewhere.length === 0 && odd.length === 0, { elsewhere, api }];
  },
  /** A SampleGen recipe bigger than v1 ever makes is made fresh instead of run, so a patch cannot
   * stall the page. */
  async 'samplegen-oversized-recipe-not-run'(errors) {
    const voice = {
      VoiceType: 0,
      WaveType: 0,
      Frequency: 440,
      Value: 0,
      Volume: 1,
      Polarity: 1,
      Drift: 1,
      Sequence: [],
      Slide: false,
      FDest: 440,
    };
    const token = await encodePatch({
      format: 'blokdust.patch',
      version: 2,
      blocks: [
        {
          id: 'gen',
          type: 'source.sample-gen',
          x: 0,
          y: 0,
          params: {
            seed: {
              sequenceLength: 4,
              seconds: 2,
              gain: 1,
              noise: 0,
              octaving: 0,
              glide: 0,
              waveVoices: Array.from({ length: 200 }, () => voice),
              voices: 200,
              harmonics: 0,
              amp: 0.0005,
            },
          },
        },
      ],
    });
    const page = await open(browser, [], errors);
    await page.goto(`${page.url().split('?')[0]}?c=${token}`);
    await page.waitForFunction(() => window.__bd_probe);
    await page.waitForTimeout(3000);
    const seed = (await state(page)).patch.blocks[0].params?.seed as
      { waveVoices?: unknown[] } | undefined;
    await page.close();
    const voices = seed?.waveVoices?.length ?? 0;
    return [voices > 0 && voices <= 35, { voices }];
  },
};
