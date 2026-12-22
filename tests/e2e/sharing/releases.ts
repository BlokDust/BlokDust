// The plugins' update notice asks the Worker for the latest installers (tests/e2e/sharing.ts).
import { readFileSync } from 'node:fs';
import { type SharingTests, base, check, remote } from './harness.ts';

export const releaseTests: SharingTests = {
  /** SPEC-PLUGIN-UPDATE-NOTICE R1: the release list, without file details, cacheable, readable by
   * the plugins' page. */
  async 'releases-latest'() {
    const response = await fetch(`${base}/api/releases/latest`, {
      headers: { origin: 'juce://juce.backend' },
    });
    const body = (await response.json().catch(() => null)) as Record<string, unknown> | null;
    check('releases/latest → 200', response.status === 200, response.status);
    if (remote)
      check('releases/latest names a release', /^\d+\.\d+\.\d+$/.test(String(body?.version)), body);
    else {
      const list = JSON.parse(readFileSync('web/src/releases.json', 'utf8')) as {
        version: string | null;
        published?: string;
      };
      check(
        'releases/latest is the published list',
        body?.version === list.version && body.published === list.published,
        body,
      );
    }
    check(
      'releases/latest has no file details',
      !!body && Object.keys(body).every((key) => ['version', 'published'].includes(key)),
      body && Object.keys(body),
    );
    check(
      'releases/latest is cacheable and sets no cookie',
      (response.headers.get('cache-control') ?? '').includes('public') &&
        !response.headers.has('set-cookie'),
      response.headers.get('cache-control'),
    );
    check(
      'releases/latest is readable by the plugins',
      response.headers.get('access-control-allow-origin') === 'juce://juce.backend',
      response.headers.get('access-control-allow-origin'),
    );
    const fromTheSite = await fetch(`${base}/api/releases/latest`);
    check(
      'releases/latest is cached per origin',
      [response, fromTheSite].every((answer) =>
        /\borigin\b/i.test(answer.headers.get('vary') ?? ''),
      ),
      [response, fromTheSite].map((answer) => answer.headers.get('vary')),
    );
  },
};
