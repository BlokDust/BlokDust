#pragma once

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

#include "blokdust.hpp"

namespace sdktest {

struct Midi {
  std::uint32_t sample;
  std::array<std::uint8_t, 3> bytes;
};

struct Stereo {
  std::vector<float> left, right;
  explicit Stereo(std::uint32_t frames) : left(frames), right(frames) {}
};

inline nlohmann::json fixture(const std::string& name) {
  std::ifstream file(std::string(BD_GOLDEN_DIR) + "/" + name);
  return nlohmann::json::parse(file);
}

/// A golden fixture's raw host MIDI, in time order (events at one sample keep their order).
inline std::vector<Midi> midiOf(const nlohmann::json& golden) {
  std::vector<Midi> out;
  for (const auto& [input, stream] : golden["midi"].items())
    for (const auto& message : stream)
      out.push_back({message[0].get<std::uint32_t>(),
                     {message[1].get<std::uint8_t>(), message[2].get<std::uint8_t>(),
                      message[3].get<std::uint8_t>()}});
  std::stable_sort(out.begin(), out.end(),
                   [](const Midi& left, const Midi& right) { return left.sample < right.sample; });
  return out;
}

/// Renders frames [from, to) of `midi` through an instrument in calls of `block` frames.
inline void play(bd::Instrument& instrument, const std::vector<Midi>& midi, Stereo& out,
                 std::uint32_t from, std::uint32_t to, std::uint32_t block) {
  std::vector<bd_midi_event> events;
  for (std::uint32_t at = from; at < to; at += block) {
    const std::uint32_t frames = std::min(block, to - at);
    events.clear();
    for (const Midi& message : midi)
      if (message.sample >= at && message.sample < at + frames)
        events.push_back(
            {message.sample - at, {message.bytes[0], message.bytes[1], message.bytes[2]}, 3});
    instrument.process(events.data(), static_cast<std::uint32_t>(events.size()),
                       out.left.data() + at, out.right.data() + at, frames);
  }
}

inline float peak(const std::vector<float>& x, std::uint32_t from, std::uint32_t to) {
  float loudest = 0.0f;
  for (std::uint32_t i = from; i < to; ++i)
    loudest = std::max(loudest, std::abs(x[i]));
  return loudest;
}

inline float largestStep(const std::vector<float>& x, std::uint32_t from, std::uint32_t to) {
  float step = 0.0f;
  for (std::uint32_t i = std::max<std::uint32_t>(from, 1); i < to; ++i)
    step = std::max(step, std::abs(x[i] - x[i - 1]));
  return step;
}

inline double rms(const std::vector<float>& x, std::uint32_t from, std::uint32_t to) {
  double sum = 0.0;
  for (std::uint32_t i = from; i < to; ++i)
    sum += static_cast<double>(x[i]) * static_cast<double>(x[i]);
  return std::sqrt(sum / static_cast<double>(to - from));
}

}  // namespace sdktest
