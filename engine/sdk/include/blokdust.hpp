// BlokDust engine SDK: header-only C++ ownership over blokdust.h.
// SPDX-License-Identifier: AGPL-3.0-or-later
#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <utility>

#include "blokdust.h"

namespace bd {

inline std::uint32_t version() noexcept {
  return bd_version();
}

class Instrument {
 public:
  struct Config {
    std::uint32_t sampleRate = 48000;
    std::uint32_t maxBlock = 512;
    std::uint32_t polyphony = 0;
  };

  Instrument() noexcept = default;
  explicit Instrument(const Config& config) noexcept {
    const bd_instrument_config c{sizeof(bd_instrument_config), config.sampleRate, config.maxBlock,
                                 config.polyphony};
    handle_ = bd_instrument_create(&c);
  }
  Instrument(const Instrument&) = delete;
  Instrument& operator=(const Instrument&) = delete;
  Instrument(Instrument&& other) noexcept : handle_(std::exchange(other.handle_, nullptr)) {}
  Instrument& operator=(Instrument&& other) noexcept {
    if (this != &other) {
      bd_instrument_destroy(handle_);
      handle_ = std::exchange(other.handle_, nullptr);
    }
    return *this;
  }
  ~Instrument() { bd_instrument_destroy(handle_); }

  explicit operator bool() const noexcept { return handle_ != nullptr; }
  bd_instrument* get() const noexcept { return handle_; }

  /// Off the audio thread. Returns the reason the patch did not load, or an empty string; on
  /// success `dropped` gets what this version left out of the patch, one per line.
  std::string load(std::string_view json, std::string* dropped = nullptr) {
    std::array<char, 1024> error{};
    if (bd_instrument_load(handle_, json.data(), json.size(), error.data(), error.size()) ==
        BD_OK) {
      if (dropped != nullptr)
        *dropped = error.data();
      return {};
    }
    return error[0] != '\0' ? std::string(error.data()) : std::string("not loaded");
  }

  void process(const bd_midi_event* events, std::uint32_t count, float* left, float* right,
               std::uint32_t frames) noexcept BD_NONBLOCKING {
    bd_instrument_process(handle_, events, count, left, right, frames);
  }

  void allNotesOff() noexcept BD_NONBLOCKING { bd_instrument_all_notes_off(handle_); }

 private:
  bd_instrument* handle_ = nullptr;
};

}  // namespace bd
