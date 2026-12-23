#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <vector>

#include "blokdust/preview.hpp"
#include "helpers.hpp"

using namespace bdtest;

namespace {
constexpr double kRate = 48000.0;
constexpr std::uint32_t kFade = 240;

std::vector<float> ramp(std::size_t frames) {
  std::vector<float> wave(frames);
  for (std::size_t i = 0; i < frames; ++i)
    wave[i] = 0.5f * static_cast<float>(std::sin(static_cast<double>(i) * 0.01));
  return wave;
}

/// A source whose host publishes its last frames between the reader's two loads.
struct PublishingSource {
  struct Shared {
    std::uint32_t frames = 100;
    bool complete = false;
    void publishRest() {
      frames = 200;
      complete = true;
    }
  };
  template <class T>
  struct Field {
    Shared& shared;
    T Shared::* value;
    T load(std::memory_order) const {
      const T seen = shared.*value;
      shared.publishRest();
      return seen;
    }
  };
  Shared shared;
  Field<std::uint32_t> ready{shared, &Shared::frames};
  Field<bool> complete{shared, &Shared::complete};
};

struct Out {
  std::vector<float> l, r;
};

Out mix(Preview& preview, std::uint32_t frames, double gain = 1.0, double outputRate = kRate,
        std::uint32_t block = 128) {
  Out out{std::vector<float>(frames), std::vector<float>(frames)};
  for (std::uint32_t done = 0; done < frames; done += block) {
    const auto n = std::min(block, frames - done);
    preview.mix(out.l.data() + done, out.r.data() + done, n, outputRate, gain);
  }
  return out;
}

bool silent(const std::vector<float>& samples, std::size_t from = 0) {
  return std::all_of(samples.begin() + static_cast<std::ptrdiff_t>(from), samples.end(),
                     [](float x) { return x == 0.0f; });
}
}  // namespace

TEST_CASE("SPEC-SHARING-BACKEND R15a: an idle preview adds nothing") {
  Preview preview;
  CHECK(preview.state() == Preview::State::Idle);
  const auto out = mix(preview, 1024);
  CHECK(silent(out.l));
  CHECK(silent(out.r));
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a preview waits for its first frames, then plays them") {
  const auto audio = ramp(48000);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  Preview preview;
  preview.play(&source);
  CHECK(preview.state() == Preview::State::Waiting);
  CHECK(silent(mix(preview, 512).l));
  CHECK(preview.state() == Preview::State::Waiting);

  source.ready.store(24000);
  const auto out = mix(preview, 4800, 0.25);
  CHECK(preview.state() == Preview::State::Playing);
  for (std::uint32_t i = kFade; i < 4800; ++i) {
    REQUIRE(out.l[i] == static_cast<float>(audio[i] * 0.25));
    REQUIRE(out.r[i] == out.l[i]);
  }
  CHECK(std::abs(preview.seconds() - 0.1) < 1e-9);
}

TEST_CASE(
    "SPEC-SHARING-BACKEND R15a: a preview that runs out of frames waits, then fades back in") {
  const auto audio = ramp(48000);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  source.ready.store(4800);
  Preview preview;
  preview.play(&source);
  const auto first = mix(preview, 9600);
  CHECK(preview.state() == Preview::State::Waiting);
  CHECK(silent(first.l, 4800 + kFade + 2));
  CHECK(std::abs(first.l[4800]) < std::abs(first.l[4798]) + 1e-3f);

  source.ready.store(48000);
  const auto resumed = mix(preview, 2400);
  CHECK(preview.state() == Preview::State::Playing);
  CHECK(std::abs(resumed.l[0]) < 0.01f);
  CHECK(resumed.l[1000] == audio[4799 + 1000]);
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a complete preview ends at its last frame") {
  const auto audio = ramp(4800);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  source.ready.store(4800);
  source.complete.store(true);
  Preview preview;
  preview.play(&source);
  const auto out = mix(preview, 9600);
  CHECK(preview.state() == Preview::State::Idle);
  CHECK(out.l[4799] == audio[4799]);
  CHECK(silent(out.l, 4800 + kFade + 2));
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a preview stops after ten seconds") {
  const auto audio = ramp(48000 * 12);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  source.ready.store(static_cast<std::uint32_t>(audio.size()));
  Preview preview;
  preview.play(&source);
  const auto out = mix(preview, 48000 * 11);
  CHECK(preview.state() == Preview::State::Idle);
  CHECK(out.l[479999] != 0.0f);
  CHECK(silent(out.l, 480000 + kFade + 2));
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: stopping fades out without reading the source again") {
  auto audio = std::vector<float>(48000, 0.5f);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  source.ready.store(48000);
  Preview preview;
  preview.play(&source);
  const auto before = mix(preview, 1200);
  preview.play(nullptr);
  std::fill(audio.begin(), audio.end(), 1e9f);
  const auto after = mix(preview, 1200);
  CHECK(preview.state() == Preview::State::Idle);
  CHECK(std::abs(after.l[0] - before.l[1199]) < 0.01f);
  CHECK(after.l[kFade / 2] < before.l[1199]);
  CHECK(silent(after.l, kFade + 2));
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a new preview replaces the one playing") {
  const auto one = std::vector<float>(48000, 0.5f), two = std::vector<float>(48000, -0.25f);
  PreviewSource first{one.data(), nullptr, 48000, kRate}, second{two.data(), nullptr, 48000, kRate};
  first.ready.store(48000);
  second.ready.store(48000);
  Preview preview;
  preview.play(&first);
  mix(preview, 1200);
  preview.play(&second);
  const auto out = mix(preview, 1200);
  CHECK(out.l[1000] == -0.25f);
  CHECK(std::abs(preview.seconds() - 0.025) < 1e-9);
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a stereo preview keeps its channels") {
  const auto left = std::vector<float>(4800, 0.5f), right = std::vector<float>(4800, -0.5f);
  PreviewSource source{left.data(), right.data(), 4800, kRate};
  source.ready.store(4800);
  Preview preview;
  preview.play(&source);
  const auto out = mix(preview, 2400);
  CHECK(out.l[1000] == 0.5f);
  CHECK(out.r[1000] == -0.5f);
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a preview at another rate plays for its own length") {
  const auto audio = std::vector<float>(44100, 0.5f);
  PreviewSource source{audio.data(), nullptr, 44100, 44100.0};
  source.ready.store(44100);
  source.complete.store(true);
  Preview preview;
  preview.play(&source);
  const auto out = mix(preview, 48600);
  CHECK(out.l[47990] == 0.5f);
  CHECK(silent(out.l, 48000 + kFade + 2));
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a preview adds to what is already in the output") {
  const auto audio = std::vector<float>(4800, 0.5f);
  PreviewSource source{audio.data(), nullptr, 4800, kRate};
  source.ready.store(4800);
  Preview preview;
  preview.play(&source);
  std::vector<float> left(2400, 0.125f), right(2400, 0.125f);
  preview.mix(left.data(), right.data(), 2400, kRate, 1.0);
  CHECK(left[1000] == 0.625f);
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: the master volume an engine plays at is readable") {
  auto engine = makeEngine();
  engine->push(Command::setMaster(0.5));
  render(*engine, 128);
  CHECK(engine->masterGain() == 0.5);
}

TEST_CASE("SPEC-SHARING-BACKEND R15a: a stop and a new preview before any output still fade out") {
  auto audio = std::vector<float>(48000, 0.5f);
  PreviewSource source{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  source.ready.store(48000);
  PreviewSource next{audio.data(), nullptr, static_cast<std::uint32_t>(audio.size()), kRate};
  Preview preview;
  preview.play(&source);
  mix(preview, 1200);
  preview.play(nullptr);
  preview.play(&next);
  const auto after = mix(preview, 128);
  CHECK(std::abs(after.l[0] - 0.5f) < 0.01f);
}

TEST_CASE(
    "SPEC-SHARING-BACKEND R15a: a preview finishing between two reads keeps its last frames") {
  PublishingSource source;
  const auto arrived = previewArrived(source);
  CHECK((!arrived.complete || arrived.frames == 200));
}
