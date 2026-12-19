import { execFileSync } from 'node:child_process';
import { PNG } from 'pngjs';
import type { Kind } from './package.ts';
export function checkVideo(bytes: Buffer) {
  const output = execFileSync(
    'ffprobe',
    [
      '-v',
      'error',
      '-protocol_whitelist',
      'pipe',
      '-f',
      'mov',
      '-i',
      'pipe:0',
      '-count_packets',
      '-show_entries',
      'stream=codec_name,width,height,avg_frame_rate:format=duration',
      '-of',
      'json',
    ],
    { input: bytes, timeout: 15000 },
  );
  const info = JSON.parse(output.toString()) as {
    format: { duration: string };
    streams: { codec_name: string; width: number; height: number; avg_frame_rate: string }[];
  };
  const video = info.streams.find((stream) => stream.codec_name === 'h264');
  const [numerator, denominator] = video?.avg_frame_rate.split('/').map(Number) ?? [];
  const seconds = Number(info.format.duration);
  return (
    video?.width === 1600 &&
    video.height === 1200 &&
    numerator / denominator >= 23 &&
    numerator / denominator <= 30 &&
    seconds >= 15 &&
    seconds <= 30 &&
    info.streams.some((stream) => stream.codec_name === 'aac')
  );
}

export function checkImage(kind: Exclude<Kind, 'preview'>, bytes: Buffer) {
  const sizes = {
    screenshot: ['2752x2064', '2732x2048'],
    iphoneLargeScreenshot: ['1320x2868', '2868x1320', '1290x2796', '2796x1290'],
    iphoneMediumScreenshot: ['1206x2622', '2622x1206', '1179x2556', '2556x1179'],
    header: ['3840x1646', '5244x2950'],
    search: ['3840x2560', '5244x2950'],
  };
  const size = bytes.readUInt32BE(16) + 'x' + bytes.readUInt32BE(20);
  if (!sizes[kind].includes(size) || bytes[25] !== 2) return false;
  const png = PNG.sync.read(bytes);
  return png.width + 'x' + png.height === size && !png.alpha;
}
