// UI-0016: what a note effect's panel lights up from.
#include <catch2/catch_test_macros.hpp>

#include "helpers.hpp"

using namespace bdtest;

TEST_CASE("Random Note's monitor counts each note it picks by one") {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::FxRandomNote, 3, 0));
  Engine::Monitor monitor{};
  for (const float notes : {1.0F, 2.0F, 3.0F}) {
    engine->push(Command::press(1, true));
    render(*engine, 480);
    engine->push(Command::press(1, false));
    render(*engine, 4800);
    REQUIRE(engine->monitors(&monitor, 1) == 1);
    CHECK(monitor.v[1] == notes);
  }
}
