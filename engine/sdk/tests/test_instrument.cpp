#include <catch2/catch_test_macros.hpp>
#include <cstring>
#include <memory>

#include "blokdust/engine.hpp"
#include "blokdust/mpe.hpp"
#include "blokdust/patch_loader.hpp"
#include "sdk_helpers.hpp"

extern "C" float bd_test_c_render(const char* json);

using namespace sdktest;

namespace {

constexpr std::uint32_t kRate = 48000;

/// The host loop the SDK replaces, written against the engine directly: one engine per patch,
/// every MIDI Input's parser synced per block, the render split at each event.
Stereo renderWithEngine(const nlohmann::json& patchJson, const std::vector<Midi>& midi,
                        std::uint32_t frames, std::uint32_t block, int polyphony) {
  using namespace blokdust;
  patch::Loaded loaded;
  std::string error;
  REQUIRE(patch::load(patchJson, loaded, error));
  EngineConfig config;
  config.sampleRate = static_cast<int>(kRate);
  config.seed = loaded.seed;
  config.polyphony = polyphony;
  auto engine = std::make_unique<Engine>(config);
  for (const Command& command : loaded.commands)
    REQUIRE(engine->push(command));
  engine->prime();
  const auto stages = patch::attachStagesById(*engine, loaded, static_cast<int>(kRate));
  MidiRouter router;
  Stereo out(frames);
  for (std::uint32_t at = 0; at < frames; at += block) {
    const std::uint32_t n = std::min(block, frames - at);
    router.sync(*engine);
    std::uint32_t done = 0;
    for (const Midi& message : midi) {
      if (message.sample < at || message.sample >= at + n)
        continue;
      const std::uint32_t offset = message.sample - at;
      if (offset > done) {
        engine->process(out.left.data() + at + done, out.right.data() + at + done, offset - done);
        done = offset;
      }
      router.message(message.bytes[0], message.bytes[1], message.bytes[2], -1,
                     [&](const Command& command) { engine->applyNow(command); });
    }
    engine->process(out.left.data() + at + done, out.right.data() + at + done, n - done);
    engine->clearEvents();
  }
  return out;
}

Stereo renderWithSdk(const nlohmann::json& patchJson, const std::vector<Midi>& midi,
                     std::uint32_t frames, std::uint32_t block, std::uint32_t maxBlock,
                     std::uint32_t polyphony) {
  bd::Instrument instrument({kRate, maxBlock, polyphony});
  REQUIRE(instrument);
  REQUIRE(instrument.load(patchJson.dump()).empty());
  Stereo out(frames);
  play(instrument, midi, out, 0, frames, block);
  return out;
}

bool identical(const Stereo& one, const Stereo& other) {
  return one.left.size() == other.left.size() &&
         std::memcmp(one.left.data(), other.left.data(), one.left.size() * sizeof(float)) == 0 &&
         std::memcmp(one.right.data(), other.right.data(), one.right.size() * sizeof(float)) == 0;
}

std::vector<Midi> fifteenFingers() {
  std::vector<Midi> midi;
  for (std::uint8_t ch = 1; ch <= 15; ++ch) {
    const auto at = static_cast<std::uint32_t>(ch) * 600;
    midi.push_back(
        {at, {static_cast<std::uint8_t>(0x90 | ch), static_cast<std::uint8_t>(48 + ch), 90}});
    midi.push_back(
        {at + 9000, {static_cast<std::uint8_t>(0xE0 | ch), 0, static_cast<std::uint8_t>(64 + ch)}});
    midi.push_back({at + 20000, {static_cast<std::uint8_t>(0xD0 | ch), 100, 0}});
    midi.push_back({at + 40000,
                    {static_cast<std::uint8_t>(0x80 | ch), static_cast<std::uint8_t>(48 + ch), 0}});
  }
  return midi;
}

}  // namespace

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R2: an SDK render of a patch and a MIDI stream is "
    "bit-identical to driving the engine directly") {
  const auto golden = fixture("mpe-midi.json");
  const auto midi = midiOf(golden);
  const auto frames = static_cast<std::uint32_t>(3.2 * kRate);
  const Stereo direct =
      renderWithEngine(golden["patch"], midi, frames, 512, blokdust::kDefaultPolyphony);
  CHECK(peak(direct.left, 0, frames) > 0.01f);
  CHECK(identical(renderWithSdk(golden["patch"], midi, frames, 512, 512, 0), direct));

  SECTION("R4: calls longer than max_block render in pieces, with the same result") {
    CHECK(identical(renderWithSdk(golden["patch"], midi, frames, 512, 96, 0), direct));
  }
}

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R3: polyphony reaches the engine; fifteen MPE fingers are "
    "bit-identical to the engine at polyphony 15") {
  auto patchJson = fixture("mpe-midi.json")["patch"];
  const auto midi = fifteenFingers();
  const std::uint32_t frames = kRate * 2;
  const Stereo direct = renderWithEngine(patchJson, midi, frames, 256, 15);
  CHECK(identical(renderWithSdk(patchJson, midi, frames, 256, 256, 15), direct));
  CHECK_FALSE(identical(renderWithSdk(patchJson, midi, frames, 256, 256, 0), direct));
}

TEST_CASE("SPEC-ARCHITECTURE-ENGINE-SDK R7: two instances in one process stay independent") {
  const auto golden = fixture("mpe-midi.json");
  const auto midiA = midiOf(golden);
  const auto midiB = fifteenFingers();
  const std::uint32_t frames = kRate * 2, block = 128;
  const Stereo soloA = renderWithSdk(golden["patch"], midiA, frames, block, block, 0);
  const Stereo soloB = renderWithSdk(golden["patch"], midiB, frames, block, block, 15);

  bd::Instrument first({kRate, block, 0}), second({kRate, block, 15});
  REQUIRE(first.load(golden["patch"].dump()).empty());
  REQUIRE(second.load(golden["patch"].dump()).empty());
  Stereo outA(frames), outB(frames);
  for (std::uint32_t at = 0; at < frames; at += block) {
    play(first, midiA, outA, at, at + block, block);
    play(second, midiB, outB, at, at + block, block);
  }
  CHECK(identical(outA, soloA));
  CHECK(identical(outB, soloB));
}

TEST_CASE("SPEC-ARCHITECTURE-ENGINE-SDK R1: the C ABI is usable from C and reports its version") {
  const std::uint32_t version = bd_version();
  CHECK(version == ((BD_EXPECTED_MAJOR << 16) | (BD_EXPECTED_MINOR << 8) | BD_EXPECTED_PATCH));
  const std::string json = fixture("midi-notes.json")["patch"].dump();
  CHECK(bd_test_c_render(json.c_str()) > 0.01f);

  const bd_instrument_config tooOld{sizeof(bd_instrument_config) - 4, kRate, 128, 0};
  CHECK(bd_instrument_create(&tooOld) == nullptr);
  const bd_instrument_config noBlock{sizeof(bd_instrument_config), kRate, 0, 0};
  CHECK(bd_instrument_create(&noBlock) == nullptr);
  CHECK(bd_instrument_create(nullptr) == nullptr);
}

TEST_CASE(
    "SPEC-ARCHITECTURE-ENGINE-SDK R5: a patch that fails to load says why and leaves the "
    "playing patch") {
  const auto golden = fixture("midi-notes.json");
  bd::Instrument instrument({kRate, 256, 0});
  REQUIRE(instrument.load(golden["patch"].dump()).empty());
  CHECK(instrument.load("{ not json") == "patch is not JSON");
  CHECK_FALSE(instrument.load(R"({"version": 2})").empty());
  std::array<char, 8> small{};
  CHECK(bd_instrument_load(instrument.get(), "[]", 2, small.data(), small.size()) ==
        BD_ERROR_PATCH);
  CHECK(std::strlen(small.data()) == small.size() - 1);

  Stereo out(kRate);
  play(instrument, {{0, {0x90, 60, 100}}}, out, 0, kRate, 256);
  CHECK(peak(out.left, kRate / 2, kRate) > 0.01f);
}
