// A minimal consumer of the BlokDust engine SDK: plays a chord on a patch and writes a WAV.
// Usage: blokdust_sdk_example <patch.blokdust> [out.wav]
#include <blokdust.hpp>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

namespace {

constexpr std::uint32_t kSampleRate = 48000;
constexpr std::uint32_t kBlock = 256;

bool writeWav(const std::string& path, const std::vector<float>& left,
              const std::vector<float>& right) {
  std::ofstream out(path, std::ios::binary);
  const auto put = [&out](std::uint32_t value, int bytes) {
    for (int i = 0; i < bytes; ++i)
      out.put(static_cast<char>((value >> (8 * i)) & 0xFF));
  };
  const auto frames = static_cast<std::uint32_t>(left.size());
  out << "RIFF";
  put(36 + frames * 4, 4);
  out << "WAVEfmt ";
  put(16, 4);
  put(1, 2);
  put(2, 2);
  put(kSampleRate, 4);
  put(kSampleRate * 4, 4);
  put(4, 2);
  put(16, 2);
  out << "data";
  put(frames * 4, 4);
  for (std::uint32_t i = 0; i < frames; ++i)
    for (const float sample : {left[i], right[i]}) {
      const auto pcm =
          static_cast<std::int16_t>(std::lround(std::fmax(-1.0, std::fmin(1.0, sample)) * 32767.0));
      put(static_cast<std::uint16_t>(pcm), 2);
    }
  out.close();
  return !out.fail();
}

}  // namespace

int run(int argc, char** argv) {
  if (argc < 2) {
    std::fprintf(stderr, "usage: %s <patch.blokdust> [out.wav]\n", argv[0]);
    return 2;
  }
  std::ifstream file(argv[1], std::ios::binary);
  const std::string json{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};

  bd::Instrument instrument({kSampleRate, kBlock, 0});
  if (!instrument)
    return 1;
  if (const std::string error = instrument.load(json); !error.empty()) {
    std::fprintf(stderr, "%s\n", error.c_str());
    return 1;
  }

  const std::uint32_t frames = 3 * kSampleRate;
  std::vector<float> left(frames), right(frames);
  const std::array<std::uint8_t, 3> chord{60, 64, 67};
  for (std::uint32_t at = 0; at < frames; at += kBlock) {
    std::vector<bd_midi_event> events;
    for (const std::uint8_t key : chord) {
      if (at == 0)
        events.push_back({0, {0x90, key, 100}, 3});
      if (at == 2 * kSampleRate)
        events.push_back({0, {0x80, key, 0}, 3});
    }
    instrument.process(events.data(), static_cast<std::uint32_t>(events.size()), &left[at],
                       &right[at], std::min(kBlock, frames - at));
  }

  float peak = 0.0f;
  for (std::uint32_t i = 0; i < frames; ++i)
    peak = std::fmax(peak, std::fabs(left[i]));
  const std::uint32_t version = bd::version();
  std::printf("{\"version\":\"%u.%u.%u\",\"peak\":%.4f}\n", version >> 16, (version >> 8) & 0xFF,
              version & 0xFF, static_cast<double>(peak));
  if (argc > 2 && !writeWav(argv[2], left, right)) {
    std::fprintf(stderr, "could not write %s\n", argv[2]);
    return 1;
  }
  return peak > 0.0f ? 0 : 1;
}

int main(int argc, char** argv) {
  try {
    return run(argc, argv);
  } catch (const std::exception& error) {
    std::fprintf(stderr, "%s\n", error.what());
    return 1;
  }
}
