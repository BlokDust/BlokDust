#include <catch2/catch_test_macros.hpp>
#include <filesystem>
#include <vector>

#include "blokdust/mpe.hpp"
#include "held_midi.hpp"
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

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R6: replaying what is held brings a fresh MPE parser to "
    "the same state, at every point of every recorded stream") {
  int streams = 0;
  for (const auto& file : std::filesystem::directory_iterator(BD_MPE_FIXTURES)) {
    if (file.path().extension() != ".json")
      continue;
    ++streams;
    std::ifstream in(file.path());
    const auto stream = nlohmann::json::parse(in);
    const auto& messages = stream["messages"];
    const bool mpe = stream["settings"].value("mpe", false);
    for (std::size_t split = 0; split <= messages.size(); ++split) {
      INFO(file.path().filename().string() << " split at " << split);
      blokdust::MpeParser played(7), replayed(7);
      played.setSettings({mpe, 48.0, 2.0});
      replayed.setSettings({mpe, 48.0, 2.0});
      blokdust::sdk::HeldMidi held;
      std::vector<blokdust::Command> want, got;
      const auto ignore = [](const blokdust::Command&) {
      };
      for (std::size_t i = 0; i < messages.size(); ++i) {
        const auto& message = messages[i];
        const auto status = message[1].get<std::uint8_t>(), d1 = message[2].get<std::uint8_t>(),
                   d2 = message[3].get<std::uint8_t>();
        if (i < split) {
          played.message(status, d1, d2, 0, ignore);
          held.message(status, d1, d2);
          continue;
        }
        if (i == split)
          held.replay([&](std::uint8_t replayStatus, std::uint8_t replay1, std::uint8_t replay2) {
            replayed.message(replayStatus, replay1, replay2, 0, ignore);
          });
        played.message(status, d1, d2, 0,
                       [&](const blokdust::Command& command) { want.push_back(command); });
        replayed.message(status, d1, d2, 0,
                         [&](const blokdust::Command& command) { got.push_back(command); });
      }
      REQUIRE(want.size() == got.size());
      for (std::size_t i = 0; i < want.size(); ++i) {
        CHECK(want[i].type == got[i].type);
        CHECK(want[i].param == got[i].param);
        CHECK(want[i].x == got[i].x);
        CHECK(want[i].y == got[i].y);
        CHECK(want[i].value == got[i].value);
      }
    }
  }
  CHECK(streams >= 3);
}
