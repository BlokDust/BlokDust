// SPEC-CONNECTIONS-PROXIMITY
#include <catch2/catch_test_macros.hpp>

#include "helpers.hpp"

using namespace bdtest;

TEST_CASE("R1 S1: Tone (0,0) and Filter (4,-2) connect (fixture proximity-chain)") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::FxFilter, 4, -2));
  settle(*engine);
  CHECK(engine->connected(1, 2));
  CHECK(engine->connected(2, 1));
}

TEST_CASE("R1 S2: Noise (-10,5) and Reverb (-6,8) connect at exactly 5 grid units") {
  auto engine = makeEngine();
  engine->push(Command::add(3, BlockType::SourceNoise, -10, 5));
  engine->push(Command::add(4, BlockType::FxReverb, -6, 8));
  settle(*engine);
  CHECK(engine->connected(3, 4));
}

TEST_CASE("R1: catchment boundary is inclusive (<= 6 grid units)") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::FxFilter, 6, 0));
  engine->push(Command::add(3, BlockType::SourceTone, 0, 20));
  engine->push(Command::add(4, BlockType::FxFilter, 6.01, 20));
  settle(*engine);
  CHECK(engine->connected(1, 2));
  CHECK_FALSE(engine->connected(3, 4));
}

TEST_CASE("R2 S3: power sources only connect to power effects, logic and keyboards") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::PowerEmitter, 0, 0));
  engine->push(Command::add(2, BlockType::FxReverb, 2, 0));
  engine->push(Command::add(3, BlockType::PowerPower, -2, 0));
  engine->push(Command::add(4, BlockType::PowerToggle, 0, 2));
  engine->push(Command::add(5, BlockType::InputComputerKeyboard, 0, -2));
  engine->push(Command::add(6, BlockType::PowerLaser, 1, 1));
  settle(*engine);
  CHECK_FALSE(engine->connected(1, 2));  // emitter ↛ audio effect
  CHECK(engine->connected(1, 3));        // emitter → power
  CHECK(engine->connected(1, 4));        // emitter → toggle (logic)
  CHECK(engine->connected(1, 5));        // emitter → keyboard (owner review 2, beyond v1)
  CHECK_FALSE(engine->connected(1, 6));  // two sources never connect
  CHECK(engine->connected(6, 3));        // laser → power
}

TEST_CASE(
    "R3: audio sources connect to every effect-side kind; like never connects to like; Void "
    "connects to nothing") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::PowerPower, 2, 0));
  engine->push(Command::add(3, BlockType::InputMidiController, -2, 0));
  engine->push(Command::add(4, BlockType::FxEnvelope, 0, 2));
  engine->push(Command::add(5, BlockType::SourceNoise, 0, -2));
  engine->push(Command::add(6, BlockType::FxReverb, 3, 3));
  engine->push(Command::add(7, BlockType::PowerVoid, 1, 0));
  settle(*engine);
  CHECK(engine->connected(1, 2));
  CHECK(engine->connected(1, 3));
  CHECK(engine->connected(1, 4));
  CHECK_FALSE(engine->connected(1, 5));  // source-source
  CHECK_FALSE(engine->connected(2, 6));  // effect-effect
  for (BlockId other = 1; other <= 6; ++other)
    CHECK_FALSE(engine->connected(7, other));
}

TEST_CASE(
    "R5 S4: moving a block across the catchment boundary connects/disconnects it, logged at the "
    "tick boundary") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::FxFilter, 4, -2));
  engine->push(Command::move(2, 6.1, 0, /*atSample*/ 4800));
  engine->push(Command::move(2, 5, 0, /*atSample*/ 9600));
  render(*engine, 12000);
  const auto dis = eventsOf(*engine, Event::Type::Disconnect);
  const auto con = eventsOf(*engine, Event::Type::Connect);
  REQUIRE(dis.size() == 1);
  REQUIRE(con.size() == 2);
  CHECK(dis[0].sample == 4800);  // 4800 is a tick boundary at 48 kHz (200 samples/tick)
  CHECK(con[1].sample == 9600);
  CHECK(engine->connected(1, 2));
}

TEST_CASE("removing a block removes its connections and logs disconnects") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::FxFilter, 2, 0));
  engine->push(Command::add(3, BlockType::FxReverb, -2, 0));
  engine->push(Command::remove(1, 400));
  render(*engine, 800);
  CHECK(engine->block(1) == nullptr);
  CHECK(eventsOf(*engine, Event::Type::Disconnect).size() == 2);
}
