#include <algorithm>
#include <cstring>
#include <new>
#include <string>

#include "blokdust.h"
#include "instrument.hpp"

// NOLINTBEGIN(readability-identifier-naming): C ABI names
extern "C" {

uint32_t bd_version(void) {
  return (static_cast<std::uint32_t>(BD_VERSION_MAJOR) << 16) |
         (static_cast<std::uint32_t>(BD_VERSION_MINOR) << 8) |
         static_cast<std::uint32_t>(BD_VERSION_PATCH);
}

bd_instrument* bd_instrument_create(const bd_instrument_config* config) {
  if (config == nullptr || config->struct_size < sizeof(bd_instrument_config) ||
      config->sample_rate == 0 || config->sample_rate > 384000 || config->max_block == 0)
    return nullptr;
  const int polyphony =
      config->polyphony == 0
          ? blokdust::kDefaultPolyphony
          : static_cast<int>(std::min<std::uint32_t>(config->polyphony, blokdust::kMaxPolyphony));
  try {
    return new bd_instrument{blokdust::sdk::Instrument(static_cast<int>(config->sample_rate),
                                                       config->max_block, polyphony)};
  } catch (...) {
    return nullptr;
  }
}

bd_status bd_instrument_load(bd_instrument* instrument, const char* json, size_t json_size,
                             char* error, size_t error_size) {
  std::string reason;
  bd_status status = BD_ERROR_ARGUMENT;
  if (instrument == nullptr || json == nullptr)
    reason = "no instrument or no patch";
  else
    status = instrument->instrument.load(json, json_size, reason);
  if (error != nullptr && error_size > 0) {
    const std::size_t length = std::min(reason.size(), error_size - 1);
    std::memcpy(error, reason.data(), length);
    error[length] = '\0';
  }
  return status;
}

void bd_instrument_process(bd_instrument* instrument, const bd_midi_event* events,
                           uint32_t event_count, float* left, float* right,
                           uint32_t frames) BD_NONBLOCKING {
  if (instrument == nullptr || left == nullptr || right == nullptr)
    return;
  instrument->instrument.process(events, events == nullptr ? 0 : event_count, left, right, frames);
}

void bd_instrument_all_notes_off(bd_instrument* instrument) BD_NONBLOCKING {
  if (instrument != nullptr)
    instrument->instrument.requestAllNotesOff();
}

void bd_instrument_destroy(bd_instrument* instrument) {
  delete instrument;
}
}
// NOLINTEND(readability-identifier-naming)
