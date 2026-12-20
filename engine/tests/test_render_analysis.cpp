// bd render's listening descriptors (engine/tools/render/analysis.hpp).
#include <catch2/catch_approx.hpp>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>
#include <vector>

#include "analysis.hpp"

using namespace blokdust;

namespace {
std::vector<float> sine(double hz, double amplitude, int frames, int sr = 48000) {
  std::vector<float> out(static_cast<std::size_t>(frames));
  for (int i = 0; i < frames; ++i)
    out[static_cast<std::size_t>(i)] =
        static_cast<float>(amplitude * std::sin(2.0 * std::numbers::pi * hz * i / sr));
  return out;
}
}  // namespace

TEST_CASE("Loudness: a full-scale 997 Hz sine in one channel reads -3.01 LUFS (BS.1770-4)") {
  const auto left = sine(997, 1.0, 48000 * 3);
  const std::vector<float> right(left.size(), 0.0f);
  const auto lufs = analysis::integratedLufs(left, right, 48000);
  CHECK(lufs.has_value());
  CHECK(lufs.value_or(0.0) == Catch::Approx(-3.01).margin(0.02));
  CHECK_FALSE(analysis::integratedLufs(right, right, 48000));
}

TEST_CASE("Loudness: blocks under -70 LUFS stay gated out when the relative gate is lower") {
  const double quiet = std::pow(10.0, (-65.0 + 3.01) / 20.0),
               quieter = std::pow(10.0, (-72.0 + 3.01) / 20.0);
  auto left = sine(997, quiet, 48000 * 2);
  const auto tail = sine(997, quieter, 48000 * 2);
  left.insert(left.end(), tail.begin(), tail.end());
  const std::vector<float> right(left.size(), 0.0f);
  CHECK(analysis::integratedLufs(left, right, 48000).value_or(0.0) ==
        Catch::Approx(-65.0).margin(0.3));
}

TEST_CASE("Silence: only quiet stretches longer than the minimum are reported") {
  std::vector<float> x(48000, 0.0f);
  for (std::size_t i = 12000; i < 24000; ++i)
    x[i] = 0.5f;
  x[30000] = 0.5f;
  const auto spans = analysis::silentSpans(x, x, 480, 4800, 0.001);
  REQUIRE(spans.size() == 3);
  CHECK(spans[0].start == 0);
  CHECK(spans[0].end == 12000);
  CHECK(spans[1].start == 24000);
  CHECK(spans[1].end == 29760);
  CHECK(spans[2].start == 30240);
  CHECK(spans[2].end == 48000);
}

TEST_CASE("Brightness: a higher sine has a higher spectral centroid near its frequency") {
  const auto low = sine(500, 0.5, 4096), high = sine(4000, 0.5, 4096);
  const auto lowWindows = analysis::windows(low, low, 48000, 2048, 1024),
             highWindows = analysis::windows(high, high, 48000, 2048, 1024);
  REQUIRE(lowWindows.size() == 3);
  CHECK(lowWindows[0].centroid == Catch::Approx(500).epsilon(0.1));
  CHECK(highWindows[0].centroid == Catch::Approx(4000).epsilon(0.1));
  CHECK(lowWindows[0].rms == Catch::Approx(0.5 / std::sqrt(2.0)).epsilon(0.01));
}

TEST_CASE("Correlation: none for constant or too-short series") {
  CHECK(analysis::correlation({1, 2, 3, 4}, {2, 4, 6, 8}).value_or(0.0) == Catch::Approx(1.0));
  CHECK(analysis::correlation({1, 2, 3, 4}, {8, 6, 4, 2}).value_or(0.0) == Catch::Approx(-1.0));
  CHECK_FALSE(analysis::correlation({1, 1, 1}, {1, 2, 3}));
  CHECK_FALSE(analysis::correlation({1, 2}, {1, 2}));
}
