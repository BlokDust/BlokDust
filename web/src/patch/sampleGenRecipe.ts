// A SampleGen's saved recipe (its `seed` param), as far as v1's generator ever makes one: anything
// bigger would cost the page more than any made sound does.
const MAX_VOICES = 35;
const MAX_STEPS = 128;
const SECONDS = 2;

const RECIPE_NUMBERS = ['gain', 'noise', 'amp', 'glide', 'octaving', 'voices', 'harmonics'];
const VOICE_NUMBERS = [
  'VoiceType',
  'WaveType',
  'Frequency',
  'Value',
  'Volume',
  'Polarity',
  'Drift',
  'FDest',
];

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

export function usableRecipe(seed: unknown): boolean {
  if (!isRecord(seed) || !Array.isArray(seed.waveVoices)) return false;
  const steps = seed.sequenceLength;
  return (
    seed.seconds === SECONDS &&
    RECIPE_NUMBERS.every((key) => Number.isFinite(seed[key])) &&
    Number.isInteger(steps) &&
    (steps as number) > 0 &&
    (steps as number) <= MAX_STEPS &&
    seed.waveVoices.length > 0 &&
    seed.waveVoices.length <= MAX_VOICES &&
    seed.waveVoices.every(
      (voice) =>
        isRecord(voice) &&
        VOICE_NUMBERS.every((key) => Number.isFinite(voice[key])) &&
        Array.isArray(voice.Sequence) &&
        voice.Sequence.length <= MAX_STEPS &&
        voice.Sequence.every(Number.isFinite),
    )
  );
}
