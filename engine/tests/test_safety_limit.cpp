#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <cmath>

#include "helpers.hpp"

using namespace bdtest;

namespace {
std::vector<float> tone(bool limited, double masterGain) {
  auto engine = makeEngine();
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::PowerPower, -3, 0));
  engine->push(Command::setMaster(masterGain));
  engine->push(Command::safetyLimit(limited));
  return render(*engine, 96000);
}
double peakOf(const std::vector<float>& samples, std::size_t from) {
  double peak = 0;
  for (std::size_t i = from; i < samples.size(); ++i)
    peak = std::max(peak, std::abs(double(samples[i])));
  return peak;
}
}  // namespace

TEST_CASE(
    "SPEC-SHARING-GALLERY R17: a patch at the default volume sounds the same with the limit") {
  const auto plain = tone(false, kMasterGain), limited = tone(true, kMasterGain);
  CHECK(rms(plain, 48000) > 0.01);
  CHECK(std::abs(20.0 * std::log10(rms(limited, 48000) / rms(plain, 48000))) < 0.1);
}

TEST_CASE("SPEC-SHARING-GALLERY R17: a loud patch is turned down, and back up without the limit") {
  const double minus3Db = std::pow(10.0, -3.0 / 20.0);
  const auto plain = tone(false, 4.0), limited = tone(true, 4.0);
  CHECK(peakOf(plain, 48000) > minus3Db);
  CHECK(peakOf(limited, 48000) < minus3Db);
  const auto off = [] {
    auto engine = makeEngine();
    engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
    engine->push(Command::add(2, BlockType::PowerPower, -3, 0));
    engine->push(Command::setMaster(4.0));
    engine->push(Command::safetyLimit(true));
    render(*engine, 48000);
    engine->push(Command::safetyLimit(false));
    return render(*engine, 48000);
  }();
  CHECK(peakOf(off, 24000) > minus3Db);
}
