function silentWav(seconds: number, sampleRate = 8000): Blob {
  const samples = Math.round(seconds * sampleRate);
  const view = new DataView(new ArrayBuffer(44 + samples * 2));
  const text = (offset: number, value: string) => {
    for (let i = 0; i < value.length; i++) view.setUint8(offset + i, value.charCodeAt(i));
  };
  text(0, 'RIFF');
  view.setUint32(4, 36 + samples * 2, true);
  text(8, 'WAVEfmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, 'data');
  view.setUint32(40, samples * 2, true);
  return new Blob([view.buffer], { type: 'audio/wav' });
}

export function holdPlaybackSessionWhenFramed(ctx: AudioContext): () => void {
  if (!navigator.audioSession || window.self === window.top) return () => {};
  const silence = new Audio(URL.createObjectURL(silentWav(0.5)));
  silence.loop = true;
  silence.setAttribute('playsinline', '');
  silence.disableRemotePlayback = true;
  const follow = () => {
    if (!document.hidden && ctx.state !== 'closed') void silence.play().catch(() => {});
    else silence.pause();
  };
  follow();
  ctx.addEventListener('statechange', follow);
  document.addEventListener('visibilitychange', follow);
  return () => {
    ctx.removeEventListener('statechange', follow);
    document.removeEventListener('visibilitychange', follow);
    silence.pause();
    URL.revokeObjectURL(silence.src);
  };
}
