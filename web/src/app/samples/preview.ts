// The sample search's preview: the start of a Freesound sound, streamed into the engine as it
// downloads.
import { onFreesoundCdn } from '../../patch/sampleRefs.ts';
import type { FreesoundSound } from '../../patch/samples.ts';
import { juce } from '../boot/page.ts';
import { engine } from '../model/engineLink.ts';

const MAX_SECONDS = 10;
const MAX_BYTES = (MAX_SECONDS + 0.5) * 40_000;
const FIRST_DECODE_BYTES = 16 * 1024;
const MORE_DECODE_BYTES = 48 * 1024;
const UNSETTLED_FRAMES = 4096;

let lastTicket = 0;
let download: AbortController | null = null;

export function previewSound(sound: FreesoundSound): number {
  stopPreview();
  const ticket = ++lastTicket;
  if (juce) {
    juce.emitEvent('bd_preview', { url: sound.preview, ticket });
    return ticket;
  }
  if (!engine) return 0;
  const controller = new AbortController();
  download = controller;
  void stream(sound.preview, ticket, controller.signal);
  return ticket;
}

export function stopPreview(): void {
  download?.abort();
  download = null;
  if (juce) juce.emitEvent('bd_previewStop', {});
  else engine?.previewStop();
}

async function decodeStart(chunks: Uint8Array[], bytes: number): Promise<AudioBuffer | null> {
  const all = new Uint8Array(bytes);
  let at = 0;
  for (const chunk of chunks) {
    all.set(chunk, at);
    at += chunk.length;
  }
  try {
    return await new OfflineAudioContext(1, 1, 48000).decodeAudioData(all.buffer);
  } catch {
    return null;
  }
}

async function stream(url: string, ticket: number, signal: AbortSignal): Promise<void> {
  const node = engine;
  if (!node) return;
  try {
    if (!onFreesoundCdn(url)) throw new Error('preview not from Freesound');
    const response = await fetch(url, {
      redirect: 'error',
      headers: { range: `bytes=0-${MAX_BYTES - 1}` },
      signal,
    });
    if (!response.ok || !response.body) throw new Error(`preview ${response.status}`);
    const reader = response.body.getReader();
    const chunks: Uint8Array[] = [];
    let bytes = 0,
      decodeAt = FIRST_DECODE_BYTES,
      capacity = 0,
      sent = 0;
    for (;;) {
      const { done: ended, value } = await reader.read();
      if (value) {
        const kept = value.subarray(0, MAX_BYTES - bytes);
        chunks.push(kept);
        bytes += kept.length;
      }
      const done = ended || bytes >= MAX_BYTES;
      if (done) void reader.cancel().catch(() => {});
      if (!done && bytes < decodeAt) continue;
      decodeAt = bytes + MORE_DECODE_BYTES;
      const audio = await decodeStart(chunks, bytes);
      if (signal.aborted) return;
      if (!audio) {
        if (done) throw new Error('preview not decodable');
        continue;
      }
      if (!capacity) {
        capacity = Math.floor(MAX_SECONDS * audio.sampleRate);
        node.previewStart(ticket, capacity, audio.sampleRate, audio.numberOfChannels > 1);
      }
      const upTo = Math.min(capacity, done ? audio.length : audio.length - UNSETTLED_FRAMES);
      const complete = done || upTo >= capacity;
      if (upTo > sent || complete) {
        const end = Math.max(sent, upTo);
        node.previewData(
          sent,
          audio.getChannelData(0).slice(sent, end),
          audio.numberOfChannels > 1 ? audio.getChannelData(1).slice(sent, end) : undefined,
          complete,
        );
        sent = end;
      }
      if (complete) {
        void reader.cancel().catch(() => {});
        return;
      }
    }
  } catch {
    if (!signal.aborted) node.previewStop(ticket);
  }
}
