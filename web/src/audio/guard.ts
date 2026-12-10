// The safety limit on someone else's patch: a slow compressor then a peak limiter.

export interface Guard {
  input: AudioNode;
  output: AudioNode;
  nodes: AudioNode[];
}

const LOUD_MAKEUP_GAIN_DB = 3.35;
const LIMIT_MAKEUP_GAIN_DB = 1.71;

function cancelMakeupGain(ctx: BaseAudioContext, makeupGainDb: number): GainNode {
  const gain = ctx.createGain();
  gain.gain.value = 10 ** (-makeupGainDb / 20);
  return gain;
}

export function buildGuard(ctx: BaseAudioContext): Guard {
  const loud = ctx.createDynamicsCompressor();
  loud.threshold.value = -10;
  loud.knee.value = 6;
  loud.ratio.value = 4;
  loud.attack.value = 0.25;
  loud.release.value = 1; // Web Audio allows 0–1 s
  const limit = ctx.createDynamicsCompressor();
  limit.threshold.value = -3;
  limit.knee.value = 0;
  limit.ratio.value = 20;
  limit.attack.value = 0.001;
  limit.release.value = 0.1;
  const loudLevel = cancelMakeupGain(ctx, LOUD_MAKEUP_GAIN_DB);
  const limitLevel = cancelMakeupGain(ctx, LIMIT_MAKEUP_GAIN_DB);
  loud.connect(loudLevel).connect(limit).connect(limitLevel);
  return { input: loud, output: limitLevel, nodes: [loud, loudLevel, limit, limitLevel] };
}
