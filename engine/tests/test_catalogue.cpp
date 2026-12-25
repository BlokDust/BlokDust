// Generated catalogue (DATA-0002) is wired into the engine correctly.
#include <catch2/catch_test_macros.hpp>

#include "blokdust/generated/blocks.gen.hpp"
#include "blokdust/world.hpp"

using namespace blokdust;

TEST_CASE("catalogue has every v1 block with kinds and catchments from manifests") {
  STATIC_REQUIRE(
      gen::kBlockTypeCount >=
      33);  // 32 v1 blocks + source.audio-in (PLUGIN-0002) + the post-2.0 blocks (SCOPE-0005)
  int fromV1 = 0;
  for (const auto& b : gen::kBlocks)
    fromV1 += !b.v1Type.empty();
  CHECK(fromV1 == 32);
  CHECK(gen::info(BlockType::SourceTone).kind == BlockKind::AudioSource);
  CHECK(gen::info(BlockType::SourceTone).v1Type == "ToneSource");
  CHECK(gen::info(BlockType::FxFilter).kind == BlockKind::PostEffect);
  CHECK(gen::info(BlockType::FxFilter).catchment == 6.0f);
  CHECK(gen::info(BlockType::FxEnvelope).kind == BlockKind::PreEffect);
  CHECK(gen::info(BlockType::PowerEmitter).kind == BlockKind::PowerSource);
  CHECK(gen::info(BlockType::PowerEmitter).outlineCount == 6);
  CHECK(gen::info(BlockType::PowerVoid).kind == BlockKind::Void);
  CHECK(gen::info(BlockType::PowerToggle).kind == BlockKind::Logic);
  CHECK(gen::info(BlockType::InputComputerKeyboard).kind == BlockKind::Controller);
  BlockType t{};
  REQUIRE(gen::findBlockType("power.void", t));
  CHECK(t == BlockType::PowerVoid);
  CHECK_FALSE(gen::findBlockType("nope", t));
}
