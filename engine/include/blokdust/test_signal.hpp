#pragma once
// Deterministic test input for golden fixtures with "input" (Audio In / FX plugin): the CLI, the
// plugin host test and the WASM build all feed exactly the same samples.
#include <cstdint>

#include "blokdust/native.h"

namespace blokdust::testsignal {

inline float sine(std::int64_t sample, int sampleRate, double frequency, double gain) noexcept {
  return bde_test_sine(sample, sampleRate, frequency, gain);
}

}  // namespace blokdust::testsignal
