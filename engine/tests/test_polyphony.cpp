// SPEC-SIMULATION-POWER-AND-PARTICLES R10d: the voices a polyphonic controller gives a source
// follow the host's polyphony (EngineConfig::polyphony).
#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <memory>
#include <utility>
#include <vector>

#include "helpers.hpp"

using namespace bdtest;
constexpr auto kMidi = BlockType::InputMidiController;

namespace {
std::unique_ptr<Engine> makeWithPolyphony(int polyphony) {
  EngineConfig cfg;
  cfg.masterCompressor = false;
  cfg.polyphony = polyphony;
  return std::make_unique<Engine>(cfg);
}

void addMpeTone(Engine& engine) {
  engine.push(Command::add(1, kMidi, -3, 0));
  engine.push(Command::setParam(1, P::InputMidiController::isPolyphonic, 1));
  engine.push(Command::setParam(1, P::InputMidiController::glide, 0));
  engine.push(Command::setParam(1, P::InputMidiController::mpe, 1));
  engine.push(Command::add(2, BlockType::SourceTone, 0, 0));
}

/// Held notes on keys 50 upwards, one per MPE member channel (1–15) in turn.
void holdMpeNotes(Engine& engine, int notes) {
  for (int n = 0; n < notes; ++n)
    engine.push(Command::noteOn(kMidi, static_cast<std::uint8_t>(50 + n), 1.0, -1, 1 + n % 15));
}

std::vector<int> soundingKeys(const Engine& engine) {
  std::vector<int> keys;
  for (const auto& voice : engine.block(2)->voices)
    if (voice.active && voice.env.active())
      keys.push_back(voice.key);
  std::sort(keys.begin(), keys.end());
  return keys;
}

std::vector<int> keyRange(int from, int to) {
  std::vector<int> keys;
  for (int k = from; k <= to; ++k)
    keys.push_back(k);
  return keys;
}
}  // namespace

TEST_CASE("R10d: with polyphony 15, 15 held MPE notes all sound") {
  auto engine = makeWithPolyphony(15);
  addMpeTone(*engine);
  holdMpeNotes(*engine, 15);
  const auto out = render(*engine, 4800);
  CHECK(soundingKeys(*engine) == keyRange(50, 64));
  CHECK(eventsOf(*engine, Event::Type::GateOn, 2).size() == 15);
  CHECK(rms(out, 2400) > 0.01);
}

TEST_CASE(
    "R10d: with polyphony 15 a source has 16 voices; a 17th held note steals the oldest without "
    "retriggering") {
  auto engine = makeWithPolyphony(15);
  addMpeTone(*engine);
  holdMpeNotes(*engine, 16);
  render(*engine, 4800);
  CHECK(soundingKeys(*engine) == keyRange(50, 65));
  engine->push(Command::noteOn(kMidi, 66, 1.0, -1, 2));
  render(*engine, 4800);
  CHECK(soundingKeys(*engine) == keyRange(51, 66));
  CHECK(eventsOf(*engine, Event::Type::GateOn, 2).size() == 16);
}

TEST_CASE("R10d: the default polyphony is v1's: 15 held MPE notes leave the newest 9 sounding") {
  auto engine = makeEngine(48000, 1, false);
  addMpeTone(*engine);
  holdMpeNotes(*engine, 15);
  render(*engine, 4800);
  CHECK(soundingKeys(*engine) == keyRange(56, 64));
  CHECK(eventsOf(*engine, Event::Type::GateOn, 2).size() == 9);
}

TEST_CASE("R10d: each steal takes the oldest note, so the newest notes keep sounding") {
  auto engine = makeWithPolyphony(1);
  addMpeTone(*engine);
  holdMpeNotes(*engine, 4);
  render(*engine, 4800);
  CHECK(soundingKeys(*engine) == keyRange(52, 53));
}

TEST_CASE("R10d: polyphony is clamped to 1–15") {
  for (const auto& [asked, sounding] :
       {std::pair{1, 2}, std::pair{0, 2}, std::pair{-4, 2}, std::pair{40, 16}}) {
    auto engine = makeWithPolyphony(asked);
    addMpeTone(*engine);
    holdMpeNotes(*engine, 16);
    render(*engine, 4800);
    CHECK(soundingKeys(*engine).size() == static_cast<std::size_t>(sounding));
  }
}

TEST_CASE("R10d: a Stage's inner world takes its outer world's polyphony") {
  auto outer = makeWithPolyphony(15);
  outer->push(Command::add(1, BlockType::SourceStage, 0, 0));
  outer->push(Command::add(2, BlockType::PowerPower, 3, 0));
  outer->prime();
  EngineConfig cfg;
  cfg.child = true;
  cfg.parent = outer.get();
  auto inner = std::make_unique<Engine>(cfg);
  addMpeTone(*inner);
  holdMpeNotes(*inner, 15);
  REQUIRE(outer->attachStage(1, inner.get()));
  render(*outer, 4800);
  CHECK(soundingKeys(*inner) == keyRange(50, 64));
}

TEST_CASE("R10d: a Stage's inner world with another polyphony is not attached") {
  auto outer = makeWithPolyphony(15);
  outer->push(Command::add(1, BlockType::SourceStage, 0, 0));
  outer->prime();
  EngineConfig cfg;
  cfg.child = true;
  auto inner = std::make_unique<Engine>(cfg);
  CHECK_FALSE(outer->attachStage(1, inner.get()));
  cfg.polyphony = 15;
  auto matching = std::make_unique<Engine>(cfg);
  CHECK(outer->attachStage(1, matching.get()));
}
