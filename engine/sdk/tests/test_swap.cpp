#include <catch2/catch_test_macros.hpp>
#include <vector>

#include "sdk_helpers.hpp"

using namespace sdktest;

namespace {

constexpr std::uint32_t kRate = 48000, kBlock = 128;
constexpr std::uint32_t kFade = kRate / 100;

std::string tonePatch(int waveform, bool reverb) {
  nlohmann::json patch = {{"format", "blokdust.patch"},
                          {"version", 2},
                          {"seed", 1},
                          {"blocks",
                           {{{"id", "midi"},
                             {"type", "input.midi-controller"},
                             {"x", 0},
                             {"y", 0},
                             {"params", {{"isPolyphonic", true}, {"mpe", true}}}},
                            {{"id", "tone"},
                             {"type", "source.tone"},
                             {"x", 3},
                             {"y", 0},
                             {"params", {{"waveform", waveform}}}}}}};
  if (reverb)
    patch["blocks"].push_back({{"id", "reverb"}, {"type", "fx.reverb"}, {"x", 6}, {"y", 0}});
  return patch.dump();
}

struct SwapRun {
  Stereo out{kRate * 5};
  std::uint32_t swapAt = kRate / 2;
};

/// Holds a chord on patch A, loads patch B half a second in, lets go at `releaseAt`.
SwapRun swapWhileHolding(std::uint32_t releaseAt) {
  SwapRun run;
  bd::Instrument instrument({kRate, kBlock, 0});
  REQUIRE(instrument.load(tonePatch(0, false)).empty());
  std::vector<Midi> midi;
  for (std::uint8_t ch = 1; ch <= 3; ++ch) {
    const auto key = static_cast<std::uint8_t>(55 + 4 * ch);
    midi.push_back({0, {static_cast<std::uint8_t>(0x90 | ch), key, 100}});
    midi.push_back({releaseAt, {static_cast<std::uint8_t>(0x80 | ch), key, 0}});
  }
  play(instrument, midi, run.out, 0, run.swapAt, kBlock);
  REQUIRE(instrument.load(tonePatch(2, false)).empty());
  play(instrument, midi, run.out, run.swapAt, static_cast<std::uint32_t>(run.out.left.size()),
       kBlock);
  return run;
}

}  // namespace

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R5/R6: a patch loaded with notes held crossfades without "
    "a click and the held notes play on in it") {
  const SwapRun run = swapWhileHolding(kRate * 2);
  const auto& left = run.out.left;
  const std::uint32_t swap = run.swapAt;
  const float before = largestStep(left, kRate / 4, swap);
  const float after = largestStep(left, swap + kFade + 1, kRate * 2);
  const float during = largestStep(left, swap - 64, swap + kFade + 64);
  INFO("before " << before << " after " << after << " during " << during);
  CHECK(during <= std::max(before, after) + 0.01f);
  CHECK(rms(left, swap + kFade, kRate * 2) > 0.02);
  CHECK(peak(left, kRate * 4, kRate * 5) < 1e-4f);
}

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R6: notes let go during the crossfade are released in "
    "both patches") {
  const SwapRun run = swapWhileHolding(kRate / 2 + 10);
  CHECK(peak(run.out.left, kRate * 3, kRate * 5) < 1e-4f);
}

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R5: of two loads before the audio thread runs, the later "
    "plays") {
  const std::vector<Midi> chord{{0, {0x91, 60, 100}}, {0, {0x92, 67, 100}}};
  bd::Instrument once({kRate, kBlock, 0}), twice({kRate, kBlock, 0});
  REQUIRE(once.load(tonePatch(3, true)).empty());
  REQUIRE(twice.load(tonePatch(0, false)).empty());
  REQUIRE(twice.load(tonePatch(3, true)).empty());
  Stereo first(kRate), second(kRate);
  play(once, chord, first, 0, kRate, kBlock);
  play(twice, chord, second, 0, kRate, kBlock);
  CHECK(first.left == second.left);
  CHECK(first.right == second.right);
}

TEST_CASE("SPEC-ARCHITECTURE-ENGINE-SDK R8: all notes off releases every held note") {
  bd::Instrument instrument({kRate, kBlock, 0});
  REQUIRE(instrument.load(tonePatch(3, false)).empty());
  Stereo out(kRate * 4);
  play(instrument, {{0, {0x91, 60, 100}}, {0, {0x92, 64, 100}}}, out, 0, kRate, kBlock);
  CHECK(peak(out.left, kRate / 2, kRate) > 0.01f);
  instrument.allNotesOff();
  play(instrument, {}, out, kRate, kRate * 4, kBlock);
  CHECK(peak(out.left, kRate * 3, kRate * 4) < 1e-4f);
}

TEST_CASE("SPEC-ARCHITECTURE-ENGINE-SDK R5: a load made during a crossfade plays") {
  bd::Instrument instrument({kRate, kBlock, 0});
  REQUIRE(instrument.load(tonePatch(0, false)).empty());
  const std::vector<Midi> chord{{0, {0x91, 60, 100}}, {0, {0x92, 67, 100}}};
  Stereo out(kRate * 2);
  play(instrument, chord, out, 0, kRate / 2, kBlock);
  REQUIRE(instrument.load(tonePatch(2, false)).empty());
  play(instrument, {}, out, kRate / 2, kRate / 2 + kBlock, kBlock);
  const nlohmann::json silent = {
      {"format", "blokdust.patch"},
      {"version", 2},
      {"blocks", {{{"id", "midi"}, {"type", "input.midi-controller"}, {"x", 0}, {"y", 0}}}}};
  REQUIRE(instrument.load(silent.dump()).empty());
  play(instrument, {}, out, kRate / 2 + kBlock, kRate * 2, kBlock);
  CHECK(peak(out.left, kRate, kRate * 2) < 1e-6f);
}

TEST_CASE("SPEC-ARCHITECTURE-ENGINE-SDK R5: a successful load lists what it dropped") {
  bd::Instrument instrument({kRate, kBlock, 0});
  nlohmann::json patch = nlohmann::json::parse(tonePatch(0, false));
  std::string dropped = "not set";
  REQUIRE(instrument.load(patch.dump(), &dropped).empty());
  CHECK(dropped.empty());
  patch["blocks"][1]["params"]["fromTheFuture"] = 1;
  REQUIRE(instrument.load(patch.dump(), &dropped).empty());
  CHECK(dropped.find("fromTheFuture") != std::string::npos);
}
