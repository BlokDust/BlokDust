// The Wavetable source block and its built-in tables (SPEC-AUDIO-WAVETABLE, AUDIO-0004).
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <vector>

#include "helpers.hpp"

using namespace bdtest;

namespace {
constexpr int kSr = 48000;
constexpr double kPi = 3.141592653589793;

/// Goertzel magnitude of `hz` over v[from, from + n).
double magnitudeAt(const std::vector<float>& v, std::size_t from, std::size_t n, double hz,
                   int sr = kSr) {
  const double w = 2.0 * kPi * hz / sr, c = 2.0 * std::cos(w);
  double s1 = 0, s2 = 0;
  for (std::size_t i = 0; i < n; ++i) {
    const double win = 0.5 - 0.5 * std::cos(2.0 * kPi * double(i) / double(n - 1));  // Hann
    const double s0 = v[from + i] * win + c * s1 - s2;
    s2 = s1;
    s1 = s0;
  }
  return std::sqrt(std::max(0.0, s1 * s1 + s2 * s2 - c * s1 * s2)) / double(n);
}
double dB(double a, double ref) {
  return 20.0 * std::log10(std::max(a, 1e-12) / ref);
}

/// One powered source at A4 (440 Hz: Note +9 from v1's base C 261.6 Hz is not exact, so a MIDI note
/// plays it).
std::vector<float> playA4(BlockType type,
                          std::initializer_list<std::pair<std::uint8_t, double>> params,
                          double seconds = 1.0) {
  auto engine = makeEngine(kSr, 1, false);
  engine->push(Command::add(1, BlockType::InputMidiController, 0, 0));
  engine->push(Command::add(2, type, 3, 0));
  for (auto [k, v] : params)
    engine->push(Command::setParam(2, k, v));
  engine->push(Command::noteOn(BlockType::InputMidiController, 69, 1.0, 480));
  return render(*engine, static_cast<std::int64_t>(seconds * kSr));
}
}  // namespace

TEST_CASE(
    "SPEC-AUDIO-WAVETABLE R3: SYNC at 0 is the Tone's saw and PULSE at 0 its square (reference "
    "oscillators)") {
  const auto saw = playA4(BlockType::SourceTone, {{P::SourceTone::waveform, 3}});
  const auto sq = playA4(BlockType::SourceTone, {{P::SourceTone::waveform, 1}});
  const auto wsaw = playA4(BlockType::SourceWavetable,
                           {{P::SourceWavetable::table, 6}, {P::SourceWavetable::position, 0}});
  const auto wsq = playA4(BlockType::SourceWavetable,
                          {{P::SourceWavetable::table, 8}, {P::SourceWavetable::position, 0}});
  const std::size_t from = kSr / 4, n = kSr / 2;
  for (int h = 1; h <= 9; ++h) {
    const double ref = magnitudeAt(saw, from, n, 440.0), got = magnitudeAt(wsaw, from, n, 440.0);
    CHECK(std::abs(dB(magnitudeAt(wsaw, from, n, 440.0 * h), got) -
                   dB(magnitudeAt(saw, from, n, 440.0 * h), ref)) < 1.0);
    if (h % 2) {
      const double r2 = magnitudeAt(sq, from, n, 440.0), g2 = magnitudeAt(wsq, from, n, 440.0);
      CHECK(std::abs(dB(magnitudeAt(wsq, from, n, 440.0 * h), g2) -
                     dB(magnitudeAt(sq, from, n, 440.0 * h), r2)) < 1.0);
    }
  }
  // Same level as the Tone (both peak-normalised): within 1.5 dB RMS.
  CHECK(std::abs(dB(rms(wsaw, from, from + n), rms(saw, from, from + n))) < 1.5);
}

TEST_CASE(
    "SPEC-AUDIO-WAVETABLE R4: inharmonic tables play the note: the bell's prime and tierce, the "
    "chime's modes") {
  const auto bell = playA4(BlockType::SourceWavetable, {{P::SourceWavetable::table, 0}});
  const std::size_t from = kSr / 4, n = kSr / 2;
  const double prime = magnitudeAt(bell, from, n, 440.0),
               tierce = magnitudeAt(bell, from, n, 440.0 * 1.2);
  const double between = magnitudeAt(bell, from, n, 440.0 * 1.1);
  CHECK(dB(prime, between) > 20.0);
  CHECK(dB(tierce, between) > 20.0);
  const auto chime = playA4(BlockType::SourceWavetable,
                            {{P::SourceWavetable::table, 1}, {P::SourceWavetable::position, 1}});
  CHECK(dB(magnitudeAt(chime, from, n, 440.0 * 2.75), magnitudeAt(chime, from, n, 440.0 * 2.0)) >
        20.0);  // not harmonic
  // Note and Fine move it as they move the Tone: +12 doubles the prime.
  const auto up = playA4(BlockType::SourceWavetable,
                         {{P::SourceWavetable::table, 0}, {P::SourceWavetable::transpose, 12}});
  CHECK(dB(magnitudeAt(up, from, n, 880.0), magnitudeAt(up, from, n, 440.0 * 1.1 * 2)) > 20.0);
}

TEST_CASE(
    "SPEC-AUDIO-WAVETABLE R5: a jump in Position glides (no click)") {
  // A jump from 0 to 1 on a held note: the largest sample step stays near the steady wave's own.
  auto steadyStep = [](const std::vector<float>& v, std::size_t from, std::size_t to) {
    double w = 0;
    for (std::size_t i = from + 1; i < to; ++i)
      w = std::max(w, double(std::abs(v[i] - v[i - 1])));
    return w;
  };
  auto engine = makeEngine(kSr, 1, false);
  engine->push(Command::add(1, BlockType::PowerPower, -3, 0));
  engine->push(Command::add(2, BlockType::SourceWavetable, 0, 0));
  engine->push(Command::setParam(2, P::SourceWavetable::table, 4));
  engine->push(Command::setParam(2, P::SourceWavetable::position, 1.0, kSr / 2));
  const auto out = render(*engine, kSr);
  const double before = steadyStep(out, kSr / 4, kSr / 2 - 64),
               during = steadyStep(out, kSr / 2 - 64, kSr / 2 + 2400),
               after = steadyStep(out, kSr / 2 + 4800, kSr);
  CHECK(during < 1.5 * std::max(before, after));
}

TEST_CASE("SPEC-AUDIO-WAVETABLE R6: output does not depend on how the host cuts the buffer") {
  auto make = [] {
    auto engine = makeEngine(kSr, 5, true);
    engine->push(Command::add(1, BlockType::PowerPower, -3, 0));
    engine->push(Command::add(2, BlockType::SourceWavetable, 0, 0));
    engine->push(Command::setParam(2, P::SourceWavetable::table, 2));
    engine->push(Command::setParam(2, P::SourceWavetable::position, 0.3));
    engine->push(Command::setParam(2, P::SourceWavetable::position, 0.9, 20000));
    engine->push(Command::add(3, BlockType::FxVibrato, 3, 0));
    return engine;
  };
  auto a = make(), b = make();
  CHECK(hashAudio(render(*a, kSr, 128)) == hashAudio(render(*b, kSr, 37)));
}
