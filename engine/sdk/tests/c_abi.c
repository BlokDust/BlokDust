#include <math.h>
#include <string.h>

#include "blokdust.h"

/* Plays one note through the C ABI for a second; returns the peak level. */
float bd_test_c_render(const char* json) {
  enum { kFrames = 48000, kBlock = 480 };
  static float left[kBlock], right[kBlock];
  const bd_instrument_config config = {sizeof(bd_instrument_config), 48000, kBlock, 0};
  bd_instrument* instrument = bd_instrument_create(&config);
  float peak = 0.0f;
  if (!instrument)
    return -1.0f;
  if (bd_instrument_load(instrument, json, strlen(json), NULL, 0) == BD_OK) {
    const bd_midi_event note = {0, {0x90, 60, 100}, 3};
    for (int at = 0; at < kFrames; at += kBlock) {
      bd_instrument_process(instrument, at == 0 ? &note : NULL, at == 0 ? 1 : 0, left, right,
                            kBlock);
      for (int i = 0; i < kBlock; ++i)
        peak = fmaxf(peak, fabsf(left[i]));
    }
  }
  bd_instrument_destroy(instrument);
  return peak;
}
