// SPEC-AUDIO-V1-PARITY R7: sample sources keep a file's stereo; mono files sound as before.
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <vector>

#include "helpers.hpp"

using namespace bdtest;

namespace {
constexpr std::size_t kFrames = 48000 * 2;

std::vector<float> sine(double hz) {
  std::vector<float> wave(kFrames);
  for (std::size_t i = 0; i < wave.size(); ++i)
    wave[i] = static_cast<float>(0.5 * std::sin(2 * 3.141592653589793 * hz * double(i) / 48000.0));
  return wave;
}

Stereo play(BlockType type, const float* left, const float* right) {
  auto engine = makeEngine(48000, 1, false);
  engine->push(Command::add(1, type, 0, 0));
  if (type != BlockType::SourceGranular)
    engine->push(Command::setParam(1, P::SourceSample::loop, 1));
  settle(*engine);
  REQUIRE(engine->attachSample(
      1, SampleBuffer{left, right, static_cast<std::uint32_t>(kFrames), 48000.0}));
  engine->push(Command::add(2, BlockType::PowerPower, -3, 0));
  return renderStereo(*engine, 48000);
}

constexpr BlockType kSamplers[] = {BlockType::SourceSample, BlockType::SourceRecorder,
                                   BlockType::SourceSampleGen, BlockType::SourceGranular};
}  // namespace

TEST_CASE("SPEC-AUDIO-V1-PARITY R7: a file's left and right play on their own sides") {
  const auto left = sine(440), silent = std::vector<float>(kFrames, 0.0f);
  for (const auto type : kSamplers) {
    CAPTURE(static_cast<int>(type));
    const auto out = play(type, left.data(), silent.data());
    CHECK(rms(out.l, 9600) > 0.005);
    CHECK(rms(out.r, 9600) == 0.0);
    const auto swapped = play(type, silent.data(), left.data());
    CHECK(swapped.l == out.r);
    CHECK(swapped.r == out.l);
  }
}

TEST_CASE(
    "SPEC-AUDIO-V1-PARITY R7: a mono file, or identical channels, plays the same on both "
    "sides") {
  const auto mono = sine(330), copy = sine(330);
  for (const auto type : kSamplers) {
    CAPTURE(static_cast<int>(type));
    const auto one = play(type, mono.data(), nullptr);
    CHECK(rms(one.l, 9600) > 0.005);
    CHECK(one.l == one.r);
    const auto two = play(type, mono.data(), copy.data());
    CHECK(two.l == one.l);
    CHECK(two.r == one.r);
  }
}

TEST_CASE("SPEC-AUDIO-V1-PARITY R7: a stereo file's sides sit at a mono file's level") {
  const auto low = sine(440), high = sine(660);
  for (const auto type : kSamplers) {
    CAPTURE(static_cast<int>(type));
    const auto stereo = play(type, low.data(), high.data());
    const auto monoA = play(type, low.data(), nullptr), monoB = play(type, high.data(), nullptr);
    CHECK(stereo.l == monoA.l);
    CHECK(stereo.r == monoB.r);
  }
}
